//! Cash-account CRUD validation: every field's rules live here; the store
//! enforces the unique constraints (label, one broker per currency, one
//! default per currency) that surface as 409s.

use sqlx::SqlitePool;

use crate::calc::FieldError;
use crate::models::{
    CashAccount, CashAccountPatch, CashRole, Currency, NewCashAccount, NewCashMove,
};
use crate::service::{ServiceError, cash_movement};
use crate::store::{StoreError, cash_accounts, now_timestamp};

/// Whether the account is its currency's default 存入活期 target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DefaultReceipt {
    Regular,
    Default,
}

impl From<bool> for DefaultReceipt {
    /// `true` maps to `Default` — the `is_default_receipt` flag.
    fn from(default: bool) -> Self {
        if default {
            Self::Default
        } else {
            Self::Regular
        }
    }
}

fn validate(
    label: &str,
    currency: Currency,
    role: CashRole,
    amount: f64,
    is_default_receipt: DefaultReceipt,
) -> Result<String, ServiceError> {
    let mut errors = Vec::new();
    let label = label.trim();
    if label.is_empty() {
        errors.push(FieldError::new("label", "label is required"));
    }
    if !amount.is_finite() {
        errors.push(FieldError::new("amount", "amount must be a finite number"));
    } else if amount < 0.0 && role != CashRole::Card {
        errors.push(FieldError::new(
            "amount",
            "amount must be a non-negative number",
        ));
    }
    if role != CashRole::Broker && currency != Currency::Hkd {
        errors.push(FieldError::new(
            "currency",
            "bank and card accounts must be HKD",
        ));
    }
    if is_default_receipt == DefaultReceipt::Default
        && currency == Currency::Hkd
        && role != CashRole::Bank
    {
        errors.push(FieldError::new(
            "is_default_receipt",
            "the HKD default receipt account must be a bank account",
        ));
    }
    if errors.is_empty() {
        Ok(label.to_string())
    } else {
        Err(ServiceError::Validation(errors))
    }
}

pub async fn create(pool: &SqlitePool, body: &NewCashAccount) -> Result<CashAccount, ServiceError> {
    let amount = body.amount.unwrap_or(0.0);
    let label = validate(
        &body.label,
        body.currency,
        body.role,
        amount,
        body.is_default_receipt.unwrap_or(false).into(),
    )?;
    let sort_order = cash_accounts::next_sort_order(pool).await?;
    let id = cash_accounts::insert(
        pool,
        &cash_accounts::CashAccountFields {
            label: &label,
            currency: body.currency,
            role: body.role,
            amount,
            is_default_receipt: body.is_default_receipt.unwrap_or(false),
            sort_order,
        },
    )
    .await?;
    Ok(cash_accounts::load_one(pool, id).await?)
}

/// `Err(NotFound)` while `id` names no account.
pub async fn update(
    pool: &SqlitePool,
    id: i64,
    patch: &CashAccountPatch,
) -> Result<CashAccount, ServiceError> {
    let existing = cash_accounts::load_one(pool, id).await?;
    let currency = patch.currency.unwrap_or(existing.currency);
    let role = patch.role.unwrap_or(existing.role);
    let amount = patch.amount.unwrap_or(existing.amount);
    let is_default_receipt = patch
        .is_default_receipt
        .unwrap_or(existing.is_default_receipt);
    let label = validate(
        patch.label.as_deref().unwrap_or(&existing.label),
        currency,
        role,
        amount,
        is_default_receipt.into(),
    )?;
    cash_accounts::update(
        pool,
        id,
        &cash_accounts::CashAccountFields {
            label: &label,
            currency,
            role,
            amount,
            is_default_receipt,
            sort_order: existing.sort_order,
        },
    )
    .await?;
    Ok(cash_accounts::load_one(pool, id).await?)
}

/// `Err(NotFound)` for a missing id; `Err(Conflict)` for a broker account.
pub async fn remove(pool: &SqlitePool, id: i64) -> Result<(), ServiceError> {
    cash_accounts::delete(pool, id).await?;
    Ok(())
}

/// 活期調撥: move `amount` from an HKD bank account to an HKD bank or card
/// account in one transaction and return both, source first — a move to a
/// card pays the debt down. Records nothing — the 活期 total is unchanged,
/// and the undo is a move the other way.
pub async fn cash_move(
    pool: &SqlitePool,
    body: &NewCashMove,
) -> Result<Vec<CashAccount>, ServiceError> {
    let mut errors = Vec::new();
    if !body.amount.is_finite() || body.amount <= 0.0 {
        errors.push(FieldError::new(
            "amount",
            "amount must be a number greater than 0",
        ));
    }
    if body.from_account_id == body.to_account_id {
        errors.push(FieldError::new(
            "to_account_id",
            "destination must differ from the source",
        ));
    }
    if !errors.is_empty() {
        return Err(ServiceError::Validation(errors));
    }
    let now = now_timestamp();
    let mut tx = pool.begin().await.map_err(StoreError::from)?;
    let to = cash_accounts::load_one(&mut *tx, body.to_account_id).await?;
    cash_movement::require_hkd_bank_or_card(&to, "to_account_id")?;
    let from = cash_movement::debit_bank(
        &mut tx,
        body.from_account_id,
        body.amount,
        "from_account_id",
        "amount",
        &now,
    )
    .await?;
    cash_accounts::add_amount(&mut tx, to.id, body.amount, &now).await?;
    let accounts = vec![
        cash_accounts::load_one(&mut *tx, from.id).await?,
        cash_accounts::load_one(&mut *tx, to.id).await?,
    ];
    tx.commit().await.map_err(StoreError::from)?;
    Ok(accounts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc::approx_eq;
    use crate::db::connect_memory;
    use crate::test_support::*;

    fn mv(from: i64, to: i64, amount: f64) -> NewCashMove {
        NewCashMove {
            from_account_id: from,
            to_account_id: to,
            amount,
        }
    }

    /// The field names of a `Validation` error; panics on any other error.
    fn fields(err: ServiceError) -> Vec<String> {
        match err {
            ServiceError::Validation(errors) => errors.into_iter().map(|e| e.field).collect(),
            other => panic!("expected Validation, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn move_hs_to_sc_shifts_the_amount_and_keeps_the_sum() {
        let pool = connect_memory().await.unwrap();
        let hs = seed_bank(&pool, "HS", 30000.0, IsDefault::No).await;
        let sc = seed_bank(&pool, "渣打", 1549.01, IsDefault::No).await;

        let accounts = cash_move(&pool, &mv(hs, sc, 10000.0)).await.unwrap();

        let ids: Vec<i64> = accounts.iter().map(|a| a.id).collect();
        assert_eq!(ids, [hs, sc]);
        assert_eq!(accounts[0].amount, 20000.0);
        assert!(approx_eq(accounts[1].amount, 11549.01));
        assert_eq!(account_amount(&pool, hs).await, 20000.0);
        assert!(approx_eq(account_amount(&pool, sc).await, 11549.01));
    }

    #[tokio::test]
    async fn moving_back_restores_both_accounts() {
        let pool = connect_memory().await.unwrap();
        let hs = seed_bank(&pool, "HS", 30000.0, IsDefault::No).await;
        let sc = seed_bank(&pool, "渣打", 1549.01, IsDefault::No).await;

        cash_move(&pool, &mv(hs, sc, 10000.0)).await.unwrap();
        cash_move(&pool, &mv(sc, hs, 10000.0)).await.unwrap();

        // Stored REAL is never rounded, so 1549.01 + 10000 − 10000 may
        // differ in the last bit.
        assert!(approx_eq(account_amount(&pool, hs).await, 30000.0));
        assert!(approx_eq(account_amount(&pool, sc).await, 1549.01));
    }

    #[tokio::test]
    async fn overdraft_is_rejected_on_amount_and_changes_nothing() {
        let pool = connect_memory().await.unwrap();
        let hs = seed_bank(&pool, "HS", 5000.0, IsDefault::No).await;
        let sc = seed_bank(&pool, "渣打", 100.0, IsDefault::No).await;

        let err = cash_move(&pool, &mv(hs, sc, 8000.0)).await.unwrap_err();

        assert_eq!(fields(err), ["amount"]);
        assert_eq!(account_amount(&pool, hs).await, 5000.0);
        assert_eq!(account_amount(&pool, sc).await, 100.0);
    }

    #[tokio::test]
    async fn broker_destination_is_rejected_and_the_source_is_unchanged() {
        let pool = connect_memory().await.unwrap();
        let hs = seed_bank(&pool, "HS", 5000.0, IsDefault::No).await;
        let broker = broker_id(&pool, Currency::Hkd).await;
        let broker_before = account_amount(&pool, broker).await;

        let err = cash_move(&pool, &mv(hs, broker, 1000.0)).await.unwrap_err();

        assert_eq!(fields(err), ["to_account_id"]);
        assert_eq!(account_amount(&pool, hs).await, 5000.0);
        assert_eq!(account_amount(&pool, broker).await, broker_before);
    }

    #[tokio::test]
    async fn broker_source_is_rejected_on_from_account_id() {
        let pool = connect_memory().await.unwrap();
        let hs = seed_bank(&pool, "HS", 5000.0, IsDefault::No).await;
        let broker = broker_id(&pool, Currency::Hkd).await;

        let err = cash_move(&pool, &mv(broker, hs, 1000.0)).await.unwrap_err();

        assert_eq!(fields(err), ["from_account_id"]);
        assert_eq!(account_amount(&pool, hs).await, 5000.0);
    }

    #[tokio::test]
    async fn same_account_is_rejected_on_to_account_id() {
        let pool = connect_memory().await.unwrap();
        let hs = seed_bank(&pool, "HS", 5000.0, IsDefault::No).await;

        let err = cash_move(&pool, &mv(hs, hs, 1000.0)).await.unwrap_err();

        assert_eq!(fields(err), ["to_account_id"]);
        assert_eq!(account_amount(&pool, hs).await, 5000.0);
    }

    #[tokio::test]
    async fn zero_negative_and_nan_amounts_are_rejected_on_amount() {
        let pool = connect_memory().await.unwrap();
        let hs = seed_bank(&pool, "HS", 5000.0, IsDefault::No).await;
        let sc = seed_bank(&pool, "渣打", 100.0, IsDefault::No).await;

        for amount in [0.0, -1.0, f64::NAN] {
            let err = cash_move(&pool, &mv(hs, sc, amount)).await.unwrap_err();
            assert_eq!(fields(err), ["amount"], "amount = {amount}");
        }
        assert_eq!(account_amount(&pool, hs).await, 5000.0);
        assert_eq!(account_amount(&pool, sc).await, 100.0);
    }

    #[tokio::test]
    async fn unknown_destination_is_not_found_and_the_source_is_unchanged() {
        let pool = connect_memory().await.unwrap();
        let hs = seed_bank(&pool, "HS", 5000.0, IsDefault::No).await;

        let err = cash_move(&pool, &mv(hs, 9999, 1000.0)).await.unwrap_err();

        assert!(
            matches!(err, ServiceError::Store(StoreError::NotFound(_))),
            "got {err:?}"
        );
        assert_eq!(account_amount(&pool, hs).await, 5000.0);
    }

    /// A card may hold a negative amount on create and patch; bank and broker
    /// user-entered amounts stay non-negative.
    #[tokio::test]
    async fn negative_amount_is_accepted_for_a_card_only() {
        let pool = connect_memory().await.unwrap();
        let card_id = seed_card(&pool, "信用卡", -12000.0).await;
        assert_eq!(account_amount(&pool, card_id).await, -12000.0);

        update(
            &pool,
            card_id,
            &CashAccountPatch {
                amount: Some(-11500.0),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(account_amount(&pool, card_id).await, -11500.0);

        let err = create(
            &pool,
            &NewCashAccount {
                label: "渣打".to_string(),
                currency: Currency::Hkd,
                role: CashRole::Bank,
                amount: Some(-5.0),
                is_default_receipt: None,
            },
        )
        .await
        .expect_err("negative bank");
        assert_eq!(fields(err), ["amount"]);
        assert!(
            cash_accounts::load_all(&pool)
                .await
                .unwrap()
                .iter()
                .all(|a| a.label != "渣打")
        );

        let broker = broker_id(&pool, Currency::Hkd).await;
        let broker_before = account_amount(&pool, broker).await;
        let err = update(
            &pool,
            broker,
            &CashAccountPatch {
                amount: Some(-1.0),
                ..Default::default()
            },
        )
        .await
        .expect_err("negative broker");
        assert_eq!(fields(err), ["amount"]);
        assert_eq!(account_amount(&pool, broker).await, broker_before);
    }

    /// Bank and card accounts are HKD-only — a USD card is refused like a USD
    /// bank.
    #[tokio::test]
    async fn a_usd_card_is_rejected_on_currency() {
        let pool = connect_memory().await.unwrap();

        let err = create(
            &pool,
            &NewCashAccount {
                label: "card".to_string(),
                currency: Currency::Usd,
                role: CashRole::Card,
                amount: Some(-100.0),
                is_default_receipt: None,
            },
        )
        .await
        .expect_err("USD card");

        assert_eq!(fields(err), ["currency"]);
        assert!(
            cash_accounts::load_all(&pool)
                .await
                .unwrap()
                .iter()
                .all(|a| a.label != "card")
        );
    }

    /// `is_default_receipt` on an HKD non-bank account is refused — a card on
    /// create and patch, and the IBKR HKD broker on patch; nothing changes.
    #[tokio::test]
    async fn a_card_can_never_be_the_default_receipt() {
        let pool = connect_memory().await.unwrap();

        let err = create(
            &pool,
            &NewCashAccount {
                label: "信用卡".to_string(),
                currency: Currency::Hkd,
                role: CashRole::Card,
                amount: Some(-12000.0),
                is_default_receipt: Some(true),
            },
        )
        .await
        .expect_err("default card");
        assert_eq!(fields(err), ["is_default_receipt"]);
        assert!(
            cash_accounts::load_all(&pool)
                .await
                .unwrap()
                .iter()
                .all(|a| a.role != CashRole::Card)
        );

        let card_id = seed_card(&pool, "信用卡", -12000.0).await;
        let err = update(
            &pool,
            card_id,
            &CashAccountPatch {
                is_default_receipt: Some(true),
                ..Default::default()
            },
        )
        .await
        .expect_err("patch default card");
        assert_eq!(fields(err), ["is_default_receipt"]);
        let after = cash_accounts::load_one(&pool, card_id).await.unwrap();
        assert!(!after.is_default_receipt);
        assert_eq!(after.amount, -12000.0);
    }

    /// The IBKR HKD broker can never be the HKD default receipt account; the
    /// USD broker stays flaggable (it is the USD default from the migration).
    #[tokio::test]
    async fn an_hkd_broker_can_never_be_the_default_receipt() {
        let pool = connect_memory().await.unwrap();
        let broker = broker_id(&pool, Currency::Hkd).await;
        let before = cash_accounts::load_one(&pool, broker).await.unwrap();

        let err = update(
            &pool,
            broker,
            &CashAccountPatch {
                is_default_receipt: Some(true),
                ..Default::default()
            },
        )
        .await
        .expect_err("patch default broker");
        assert_eq!(fields(err), ["is_default_receipt"]);
        let after = cash_accounts::load_one(&pool, broker).await.unwrap();
        assert!(!after.is_default_receipt);
        assert_eq!(after.amount, before.amount);

        let usd_broker = cash_accounts::broker(&pool, Currency::Usd)
            .await
            .unwrap()
            .expect("migrated IBKR USD row")
            .id;
        update(
            &pool,
            usd_broker,
            &CashAccountPatch {
                is_default_receipt: Some(true),
                ..Default::default()
            },
        )
        .await
        .expect("USD broker may stay the USD default");
    }

    /// A move to a card pays the debt down: source and destination shift by
    /// the amount, the 活期 sum is unchanged.
    #[tokio::test]
    async fn a_move_to_a_card_pays_the_debt_down() {
        let pool = connect_memory().await.unwrap();
        let hs = seed_bank(&pool, "HS", 30000.0, IsDefault::No).await;
        let card_id = seed_card(&pool, "信用卡", -12000.0).await;
        let sum_before = cash_accounts::demand_sum(&pool).await.unwrap();

        let accounts = cash_move(&pool, &mv(hs, card_id, 12000.0)).await.unwrap();

        let ids: Vec<i64> = accounts.iter().map(|a| a.id).collect();
        assert_eq!(ids, [hs, card_id]);
        assert_eq!(accounts[0].amount, 18000.0);
        assert_eq!(accounts[1].amount, 0.0);
        assert_eq!(cash_accounts::demand_sum(&pool).await.unwrap(), sum_before);
    }

    /// A card is never a move source — the request fails on `from_account_id`
    /// and no balance changes.
    #[tokio::test]
    async fn a_card_source_is_rejected_on_from_account_id() {
        let pool = connect_memory().await.unwrap();
        let hs = seed_bank(&pool, "HS", 5000.0, IsDefault::No).await;
        let card_id = seed_card(&pool, "信用卡", -12000.0).await;

        let err = cash_move(&pool, &mv(card_id, hs, 1000.0))
            .await
            .unwrap_err();

        assert_eq!(fields(err), ["from_account_id"]);
        assert_eq!(account_amount(&pool, hs).await, 5000.0);
        assert_eq!(account_amount(&pool, card_id).await, -12000.0);
    }

    /// Candidates are `month_items` rows too, so one count covers both.
    #[tokio::test]
    async fn a_move_writes_no_month_item() {
        let pool = connect_memory().await.unwrap();
        let hs = seed_bank(&pool, "HS", 30000.0, IsDefault::No).await;
        let sc = seed_bank(&pool, "渣打", 1549.01, IsDefault::No).await;
        let now = now_timestamp();
        sqlx::query(
            "INSERT INTO month_stats (month, created_at, updated_at) \
             VALUES (date('now', 'localtime', 'start of month'), ?, ?)",
        )
        .bind(&now)
        .bind(&now)
        .execute(&pool)
        .await
        .unwrap();
        let count = || async {
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM month_items")
                .fetch_one(&pool)
                .await
                .unwrap()
        };
        let before = count().await;

        cash_move(&pool, &mv(hs, sc, 10000.0)).await.unwrap();

        assert_eq!(count().await, before);
    }
}
