//! The write side of 收訖 for every credited receivable — 定期 principal,
//! 債券 principal, 票面息, 派息. Inside the caller's transaction, after its
//! guarded row write won: `receive` banks the amount, stamps the credit on
//! the row, and records the month-item Candidate; `clear` reverses the
//! stamped credit, retires the item, then clears the stamp; `settle` is the
//! PATCH (`received_amount` before, after) pair and owns the
//! no-in-place-amount-edit rule. Domain services own only their merge,
//! validation, and guarded write.

use crate::calc::FieldError;
use crate::models::Currency;
use crate::service::months::candidates::{self, WriteCandidateKey};
use crate::service::{ServiceError, cash_movement};
use crate::store::{Credit, StoreError, bonds, deposits, dividends};

/// A credited receivable. `DepStart` and `Ibkr` move cash but are not
/// receipts, so they are unrepresentable here.
#[derive(Debug, Clone, Copy)]
pub enum ReceiptKey {
    DepEnd(i64),
    BondEnd(i64),
    Coupon(i64),
    Div(i64),
}

impl From<ReceiptKey> for WriteCandidateKey {
    fn from(key: ReceiptKey) -> Self {
        match key {
            ReceiptKey::DepEnd(id) => WriteCandidateKey::DepEnd(id),
            ReceiptKey::BondEnd(id) => WriteCandidateKey::BondEnd(id),
            ReceiptKey::Coupon(id) => WriteCandidateKey::Coupon(id),
            ReceiptKey::Div(id) => WriteCandidateKey::Div(id),
        }
    }
}

impl ReceiptKey {
    /// The UI label of the received amount, named in the amount-edit error.
    fn amount_label(self) -> &'static str {
        match self {
            ReceiptKey::DepEnd(_) | ReceiptKey::Coupon(_) => "實收利息",
            ReceiptKey::BondEnd(_) => "存入金額",
            ReceiptKey::Div(_) => "實收派息",
        }
    }
}

/// Where a receipt banks: the credit currency, whether it banks at all, and
/// the chosen account (`None` → the currency's default), per
/// [`cash_movement::credit`].
#[derive(Debug, Clone, Copy)]
pub struct BankInTarget {
    pub currency: Currency,
    pub bank_in: cash_movement::BankIn,
    pub account_id: Option<i64>,
}

/// Write (or clear) the row's recorded credit for `key`.
async fn stamp(
    conn: &mut sqlx::SqliteConnection,
    key: ReceiptKey,
    credit: Option<Credit>,
) -> Result<(), StoreError> {
    match key {
        ReceiptKey::DepEnd(id) => deposits::set_credit(conn, id, credit).await,
        ReceiptKey::BondEnd(id) => bonds::set_bond_credit(conn, id, credit).await,
        ReceiptKey::Coupon(id) => bonds::set_coupon_credit(conn, id, credit).await,
        ReceiptKey::Div(id) => dividends::set_credit(conn, id, credit).await,
    }
}

/// 收訖 `amount`: credit the target account, stamp the credit on the row,
/// then record the Candidate from the now-received row (a bond-end item
/// carries the stamped amount). Call after the guarded write marked the row
/// received.
pub async fn receive(
    conn: &mut sqlx::SqliteConnection,
    key: ReceiptKey,
    amount: f64,
    target: &BankInTarget,
    now: &str,
) -> Result<(), ServiceError> {
    let credit = cash_movement::credit(
        &mut *conn,
        target.currency,
        amount,
        target.bank_in,
        target.account_id,
        now,
    )
    .await?;
    stamp(&mut *conn, key, credit).await?;
    candidates::record(conn, key.into()).await?;
    Ok(())
}

/// Undo a 收訖: reverse the stamped credit (a deleted account is skipped),
/// retire the item and its dismissals, then clear the stamp — the reversal
/// reads the stamp, so the order is fixed here.
pub async fn clear(
    conn: &mut sqlx::SqliteConnection,
    key: ReceiptKey,
    now: &str,
) -> Result<(), StoreError> {
    candidates::unrecord(&mut *conn, key.into(), now).await?;
    stamp(conn, key, None).await
}

/// The PATCH transition on `received_amount`: NULL → set is [`receive`],
/// set → NULL is [`clear`]. A received amount can't be edited in place — the
/// credit and item would keep describing the old amount — so a changed
/// amount is `Err(Validation)` (the caller's rollback undoes its row write);
/// a bit-identical resubmission is a no-op.
#[expect(
    clippy::float_cmp,
    reason = "validation rejects non-finite input; an exact resubmission is a no-op"
)]
pub async fn settle(
    conn: &mut sqlx::SqliteConnection,
    key: ReceiptKey,
    before: Option<f64>,
    after: Option<f64>,
    target: &BankInTarget,
    now: &str,
) -> Result<(), ServiceError> {
    match (before, after) {
        (None, Some(amount)) => receive(conn, key, amount, target, now).await,
        (Some(_), None) => Ok(clear(conn, key, now).await?),
        (Some(before), Some(after)) if before != after => {
            Err(ServiceError::Validation(vec![FieldError::new(
                "received_amount",
                format!(
                    "clear {} before correcting a received amount",
                    key.amount_label()
                ),
            )]))
        }
        (None, None) | (Some(_), Some(_)) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connect_memory;
    use crate::service::cash_movement::BankIn;
    use crate::test_support::*;
    use sqlx::SqlitePool;

    const NOW: &str = "2026-12-22T00:00:00+08:00";
    const MONTH: &str = "2099-10-01";

    fn hkd(account_id: Option<i64>) -> BankInTarget {
        BankInTarget {
            currency: Currency::Hkd,
            bank_in: BankIn::Bank,
            account_id,
        }
    }

    /// One already-received row per key, as the domain's guarded write left
    /// it, each in `MONTH`: `(key, auto_key, amount)`.
    async fn received_rows(pool: &SqlitePool) -> Vec<(ReceiptKey, String, f64)> {
        let deposit: i64 = sqlx::query_scalar(
            "INSERT INTO deposits (label, bank, principal, interest, end_date, received_at, \
             sort_order, created_at, updated_at) \
             VALUES ('SC-1', 'SC', 1000, 10, '2099-10-15', '2099-10-15', 1, \
             '2026-01-01T00:00:00', '2026-01-01T00:00:00') RETURNING id",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        let bond: i64 = sqlx::query_scalar(
            "INSERT INTO bonds (label, issue_no, principal, maturity_date, received_at, \
             sort_order, created_at, updated_at) \
             VALUES ('silver bond', 'x', 2000, '2099-10-15', '2099-10-15', 1, \
             '2026-01-01T00:00:00', '2026-01-01T00:00:00') RETURNING id",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        let coupon: i64 = sqlx::query_scalar(
            "INSERT INTO bond_coupons (bond_id, pay_date, received_amount, created_at, updated_at) \
             VALUES (?, '2099-10-15', 30, '2026-01-01T00:00:00', '2026-01-01T00:00:00') \
             RETURNING id",
        )
        .bind(bond)
        .fetch_one(pool)
        .await
        .unwrap();
        let stock_id = seed_stock(pool, "HK", "中國銀行").await;
        let dividend: i64 = sqlx::query_scalar(
            "INSERT INTO dividends (stock_id, pay_date, received_amount, created_at, updated_at) \
             VALUES (?, '2099-10-15', 40, '2026-01-01T00:00:00', '2026-01-01T00:00:00') \
             RETURNING id",
        )
        .bind(stock_id)
        .fetch_one(pool)
        .await
        .unwrap();
        vec![
            (
                ReceiptKey::DepEnd(deposit),
                format!("dep-end:{deposit}"),
                1010.0,
            ),
            (
                ReceiptKey::BondEnd(bond),
                format!("bond-end:{bond}"),
                2000.0,
            ),
            (ReceiptKey::Coupon(coupon), format!("coupon:{coupon}"), 30.0),
            (ReceiptKey::Div(dividend), format!("div:{dividend}"), 40.0),
        ]
    }

    /// The stamped `(account_id, amount)` for `key`, read through the same
    /// store readers the reversal uses.
    async fn stamped(pool: &SqlitePool, key: ReceiptKey) -> Option<(i64, f64)> {
        let conn = &mut *pool.acquire().await.unwrap();
        let credit = match key {
            ReceiptKey::DepEnd(id) => deposits::credit(conn, id).await,
            ReceiptKey::BondEnd(id) => bonds::bond_credit(conn, id).await,
            ReceiptKey::Coupon(id) => bonds::coupon_credit(conn, id).await,
            ReceiptKey::Div(id) => dividends::credit(conn, id).await,
        };
        credit.unwrap().map(|c| (c.account_id, c.amount))
    }

    async fn item_amount(pool: &SqlitePool, auto_key: &str) -> f64 {
        sqlx::query_scalar("SELECT amount FROM month_items WHERE auto_key = ? AND month = ?")
            .bind(auto_key)
            .bind(MONTH)
            .fetch_one(pool)
            .await
            .unwrap()
    }

    /// `receive` banks into the default account, stamps the credit, and
    /// records the item at the received amount — for every key.
    #[tokio::test]
    async fn receive_credits_stamps_and_records() {
        let pool = connect_memory().await.expect("memory db");
        seed_month(&pool, MONTH).await;
        let hs = seed_bank(&pool, "HS", 0.0, IsDefault::Yes).await;
        let mut banked = 0.0;
        for (key, auto_key, amount) in received_rows(&pool).await {
            let mut tx = pool.begin().await.unwrap();
            receive(&mut tx, key, amount, &hkd(None), NOW)
                .await
                .unwrap();
            tx.commit().await.unwrap();
            banked += amount;

            assert_eq!(account_amount(&pool, hs).await, banked, "{auto_key}");
            assert_eq!(stamped(&pool, key).await, Some((hs, amount)), "{auto_key}");
            assert_eq!(item_amount(&pool, &auto_key).await, amount, "{auto_key}");
        }
    }

    /// `receive` → `clear` restores the balance, nulls the stamp, and leaves
    /// no item or dismissal — the reversal runs before the stamp clears, for
    /// every key including the principal ones.
    #[tokio::test]
    async fn receive_then_clear_restores_everything() {
        let pool = connect_memory().await.expect("memory db");
        seed_month(&pool, MONTH).await;
        let hs = seed_bank(&pool, "HS", 0.0, IsDefault::Yes).await;
        for (key, auto_key, amount) in received_rows(&pool).await {
            let mut tx = pool.begin().await.unwrap();
            receive(&mut tx, key, amount, &hkd(None), NOW)
                .await
                .unwrap();
            tx.commit().await.unwrap();
            seed_dismissal(&pool, "2099-11-01", &auto_key).await;

            let mut tx = pool.begin().await.unwrap();
            clear(&mut tx, key, NOW).await.unwrap();
            tx.commit().await.unwrap();

            assert_eq!(account_amount(&pool, hs).await, 0.0, "{auto_key}");
            assert_eq!(stamped(&pool, key).await, None, "{auto_key}");
            assert_eq!(key_rows(&pool, &auto_key).await, (0, 0), "{auto_key}");
        }
    }

    /// `clear` after the credited account was deleted moves no other
    /// account and still nulls the stamp and retires the item.
    #[tokio::test]
    async fn clear_with_the_credited_account_gone_still_retires() {
        let pool = connect_memory().await.expect("memory db");
        seed_month(&pool, MONTH).await;
        let hs = seed_bank(&pool, "HS", 0.0, IsDefault::Yes).await;
        let sc = seed_bank(&pool, "渣打", 42.0, IsDefault::No).await;
        let (key, auto_key, amount) = received_rows(&pool).await.remove(2);

        let mut tx = pool.begin().await.unwrap();
        receive(&mut tx, key, amount, &hkd(Some(sc)), NOW)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        crate::store::cash_accounts::delete(&pool, sc)
            .await
            .unwrap();

        let mut tx = pool.begin().await.unwrap();
        clear(&mut tx, key, NOW).await.unwrap();
        tx.commit().await.unwrap();

        assert_eq!(account_amount(&pool, hs).await, 0.0);
        assert_eq!(stamped(&pool, key).await, None);
        assert_eq!(key_rows(&pool, &auto_key).await, (0, 0));
    }

    /// `settle` rejects a changed received amount with the key's label and
    /// moves nothing; an identical resubmission and None → None are no-ops.
    #[tokio::test]
    async fn settle_rejects_an_amount_edit_and_ignores_no_ops() {
        let pool = connect_memory().await.expect("memory db");
        seed_month(&pool, MONTH).await;
        let hs = seed_bank(&pool, "HS", 0.0, IsDefault::Yes).await;
        let rows = received_rows(&pool).await;
        for (key, auto_key, amount, label) in [
            (rows[2].0, &rows[2].1, rows[2].2, "實收利息"),
            (rows[3].0, &rows[3].1, rows[3].2, "實收派息"),
        ] {
            let mut tx = pool.begin().await.unwrap();
            settle(&mut tx, key, None, Some(amount), &hkd(None), NOW)
                .await
                .unwrap();
            tx.commit().await.unwrap();
            let banked = account_amount(&pool, hs).await;

            let mut tx = pool.begin().await.unwrap();
            let err = settle(
                &mut tx,
                key,
                Some(amount),
                Some(amount + 1.0),
                &hkd(None),
                NOW,
            )
            .await
            .expect_err("amount edit");
            tx.rollback().await.unwrap();
            let ServiceError::Validation(fields) = err else {
                panic!("expected validation, got {err}");
            };
            assert_eq!(fields[0].field, "received_amount", "{auto_key}");
            assert!(fields[0].message.contains(label), "{auto_key}");

            let mut tx = pool.begin().await.unwrap();
            settle(&mut tx, key, Some(amount), Some(amount), &hkd(None), NOW)
                .await
                .unwrap();
            settle(&mut tx, key, None, None, &hkd(None), NOW)
                .await
                .unwrap();
            tx.commit().await.unwrap();

            assert_eq!(account_amount(&pool, hs).await, banked, "{auto_key}");
            assert_eq!(key_rows(&pool, auto_key).await, (1, 0), "{auto_key}");
        }
    }
}
