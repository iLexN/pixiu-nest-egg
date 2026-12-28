//! Family deposits (家人 定期): the per-holder summary read and the write
//! seam — hard-isolated, so the writes never credit a cash row or record a
//! month item (family money is not the user's money).

use serde::Serialize;
use sqlx::SqlitePool;

use crate::calc::{
    DepositFacts, DepositInput, FieldError, active_totals, early_redemption, history_years,
    validate_deposit,
};
use crate::models::{FamilyDeposit, FamilyDepositPatch, NewFamilyDeposit};
use crate::patch::{merge_num, merge_text};
use crate::service::ServiceError;
use crate::store::{StoreError, family, settings, today};

/// `PUT /family/holders/:holder/note` response: the validated (trimmed)
/// holder and its stored note.
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct HolderNoteResponse {
    pub holder: String,
    pub note: Option<String>,
}

/// What a `POST /family/deposits/{id}/receive` body resolves to once the
/// route maps it (`received_at` parsed, `interest` finite-checked).
#[derive(Debug)]
pub struct ReceiveInput {
    pub received_at: String,
    pub interest: Option<f64>,
}

/// The `holder` field shared by `create/update/set_note` — blank is a field
/// error, otherwise the trimmed name.
fn validate_holder(holder: &str) -> Result<String, ServiceError> {
    let holder = holder.trim();
    if holder.is_empty() {
        return Err(ServiceError::Validation(vec![FieldError::new(
            "holder",
            "holder is required",
        )]));
    }
    Ok(holder.to_string())
}

/// Create a family deposit: validate, then insert at the next `sort_order`.
/// Returns the stored row.
pub async fn create(
    pool: &SqlitePool,
    body: &NewFamilyDeposit,
) -> Result<FamilyDeposit, ServiceError> {
    let holder = validate_holder(&body.holder)?;
    let validated = validate_deposit(&DepositInput {
        label: body.label.as_deref(),
        bank: body.bank.as_deref(),
        principal: body.principal,
        rate: None,
        interest: body.interest,
        start_date: body.start_date.as_deref(),
        end_date: &body.end_date,
    })
    .map_err(ServiceError::Validation)?;

    let sort_order = family::next_sort_order(pool).await?;
    let note = body
        .note
        .as_deref()
        .map(str::trim)
        .filter(|note| !note.is_empty());
    let id = family::insert_family_deposit(pool, &holder, &validated, note, sort_order).await?;
    Ok(family::load_one(pool, id).await?)
}

/// Patch a family deposit: load (`Err(NotFound)` while `id` names no
/// deposit), merge, validate, write, and return the reloaded row.
pub async fn update(
    pool: &SqlitePool,
    id: i64,
    patch: &FamilyDepositPatch,
) -> Result<FamilyDeposit, ServiceError> {
    let existing = family::load_one(pool, id).await?;

    let holder = match &patch.holder {
        Some(holder) => validate_holder(holder)?,
        None => existing.holder,
    };
    let label = merge_text(patch.label.clone(), existing.label);
    let bank = merge_text(patch.bank.clone(), existing.bank);
    let note = merge_text(patch.note.clone(), existing.note);
    let principal = merge_num(patch.principal, existing.principal);
    let interest = merge_num(patch.interest, existing.interest);
    let start_date = merge_text(patch.start_date.clone(), existing.start_date);
    let end_date = patch.end_date.clone().unwrap_or(existing.end_date);

    let validated = validate_deposit(&DepositInput {
        label: label.as_deref(),
        bank: bank.as_deref(),
        principal,
        rate: None,
        interest,
        start_date: start_date.as_deref(),
        end_date: &end_date,
    })
    .map_err(ServiceError::Validation)?;

    family::update_family_deposit(pool, id, &holder, &validated, &note).await?;

    Ok(family::load_one(pool, id).await?)
}

/// Delete a family deposit. `Err(NotFound)` while `id` names no deposit.
pub async fn remove(pool: &SqlitePool, id: i64) -> Result<(), ServiceError> {
    family::load_one(pool, id).await?;
    family::delete_family_deposit(pool, id).await?;
    Ok(())
}

/// 收訖: mark the deposit received — record-only, no cash credit and no
/// month item. `Err(NotFound)` while `id` names no deposit, `Err(Conflict)`
/// when it was already received (both from the store's atomic op).
/// 提早贖回 applies the 定期 rule to `note`.
pub async fn mark_received(
    pool: &SqlitePool,
    id: i64,
    input: &ReceiveInput,
) -> Result<FamilyDeposit, ServiceError> {
    let deposit = family::load_one(pool, id).await?;
    // A corrected interest defaults to the stored one.
    let interest = input.interest.or(deposit.interest);
    let (end_date, note) = early_redemption(
        &deposit.end_date,
        &input.received_at,
        deposit.note.as_deref(),
    );
    family::mark_received(
        pool,
        id,
        family::MarkReceived {
            received_at: &input.received_at,
            interest,
            end_date: &end_date,
            note: note.as_deref(),
        },
    )
    .await?;
    Ok(family::load_one(pool, id).await?)
}

/// Store the holder's page note — blank/`None` clears it. Returns the
/// trimmed holder and the stored note.
pub async fn set_note(
    pool: &SqlitePool,
    holder: &str,
    note: Option<&str>,
) -> Result<HolderNoteResponse, ServiceError> {
    let holder = validate_holder(holder)?;
    let note = note.map(str::trim).filter(|note| !note.is_empty());
    settings::set_family_note(pool, &holder, note).await?;
    Ok(HolderNoteResponse {
        note: settings::family_note(pool, &holder).await?,
        holder,
    })
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct FamilyHolderSummary {
    pub holder: String,
    pub note: Option<String>,
    /// Unreceived deposits, earliest maturity first.
    pub upcoming: Vec<FamilyDeposit>,
    /// Σ principal over this holder's unreceived deposits.
    pub active_principal: f64,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct FamilyDepositSummary {
    /// The date `status`/`active_principal` were derived against.
    pub today: String,
    /// Every holder with deposits or a stored note, sorted by name.
    pub holders: Vec<FamilyHolderSummary>,
    /// Distinct end years in the data plus the current year, for the filter.
    pub history_years: Vec<i32>,
}

/// The 家人 → 定期 page read model — every figure derived from the stored
/// family deposits on each read.
pub async fn summary(pool: &SqlitePool) -> Result<FamilyDepositSummary, StoreError> {
    let today = today();
    let deposits = family::load_all(pool).await?;

    // Holders = distinct deposit holders ∪ holders with a stored note.
    let mut holders: Vec<String> = deposits
        .iter()
        .map(|deposit| deposit.holder.clone())
        .collect();
    holders.extend(settings::family_note_holders(pool).await?);
    holders.sort();
    holders.dedup();

    let mut summaries = Vec::with_capacity(holders.len());
    for holder in holders {
        let rows: Vec<&FamilyDeposit> = deposits
            .iter()
            .filter(|deposit| deposit.holder == holder)
            .collect();
        let mut upcoming: Vec<FamilyDeposit> = rows
            .iter()
            .filter(|deposit| deposit.received_at.is_none())
            .map(|deposit| (*deposit).clone())
            .collect();
        upcoming.sort_by(|a, b| {
            a.end_date
                .cmp(&b.end_date)
                .then(a.sort_order.cmp(&b.sort_order))
        });
        let facts: Vec<DepositFacts<'_>> = rows
            .iter()
            .map(|deposit| family::facts_of(deposit))
            .collect::<Result<_, _>>()?;
        summaries.push(FamilyHolderSummary {
            note: settings::family_note(pool, &holder).await?,
            holder,
            upcoming,
            active_principal: active_totals(&facts).principal,
        });
    }

    Ok(FamilyDepositSummary {
        today: today.to_string(),
        holders: summaries,
        history_years: history_years(deposits.iter().map(|deposit| deposit.end_year), today),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc::{DepositInput, validate_deposit};
    use crate::db::connect_memory;

    #[tokio::test]
    async fn matured_unreceived_deposit_counts_in_the_holders_active_principal() {
        let pool = connect_memory().await.expect("memory db");
        let validated = validate_deposit(&DepositInput {
            label: Some("SC-9179"),
            bank: Some("SC"),
            principal: Some(100_000.0),
            rate: None,
            interest: Some(500.0),
            start_date: None,
            end_date: "2020-01-01",
        })
        .expect("valid");
        family::insert_family_deposit(&pool, "媽媽", &validated, None, 1)
            .await
            .unwrap();

        let response = summary(&pool).await.expect("summary");
        let holder = response
            .holders
            .iter()
            .find(|holder| holder.holder == "媽媽")
            .expect("holder");
        assert_eq!(holder.active_principal, 100_000.0);
        assert_eq!(holder.upcoming.len(), 1);
    }

    fn new_deposit(holder: &str, end_date: &str) -> NewFamilyDeposit {
        NewFamilyDeposit {
            holder: holder.to_string(),
            label: Some("SC-1".to_string()),
            bank: Some("SC".to_string()),
            principal: Some(100_000.0),
            interest: Some(500.0),
            start_date: None,
            end_date: end_date.to_string(),
            note: None,
        }
    }

    #[tokio::test]
    async fn create_then_remove_round_trips_and_unknown_ids_are_not_found() {
        let pool = connect_memory().await.expect("memory db");
        let created = create(&pool, &new_deposit("媽媽", "2099-01-01"))
            .await
            .expect("create");
        assert_eq!(created.holder, "媽媽");
        assert_eq!(created.sort_order, 1);

        remove(&pool, created.id).await.expect("remove");
        let err = remove(&pool, created.id).await.expect_err("gone");
        assert_eq!(
            err.to_string(),
            format!("family deposit {} not found", created.id)
        );

        let err = update(&pool, 9999, &FamilyDepositPatch::default())
            .await
            .expect_err("unknown id");
        assert!(err.to_string().contains("9999 not found"));

        let err = create(&pool, &new_deposit("  ", "2099-01-01"))
            .await
            .expect_err("blank holder");
        assert!(matches!(err, ServiceError::Validation(fields) if fields[0].field == "holder"));
    }

    /// 收訖 writes the received date and the corrected interest; a re-receive
    /// surfaces the store's Conflict.
    #[tokio::test]
    async fn mark_received_stamps_and_conflicts_on_re_receive() {
        let pool = connect_memory().await.expect("memory db");
        let created = create(&pool, &new_deposit("爸爸", "2099-01-01"))
            .await
            .expect("create");

        let received = mark_received(
            &pool,
            created.id,
            &ReceiveInput {
                received_at: "2099-01-10".to_string(),
                interest: Some(920.29),
            },
        )
        .await
        .expect("receive");
        assert_eq!(received.received_at.as_deref(), Some("2099-01-10"));
        assert_eq!(received.interest, Some(920.29));

        let err = mark_received(
            &pool,
            created.id,
            &ReceiveInput {
                received_at: "2099-01-11".to_string(),
                interest: None,
            },
        )
        .await
        .expect_err("already received");
        assert!(matches!(err, ServiceError::Store(StoreError::Conflict(_))));
    }

    /// 提早贖回: a 收訖日 before the contract `end_date` shortens it to the
    /// 收訖日 and `note` keeps the original maturity (annotation alone when
    /// `note` was empty); a 收訖日 at or after `end_date` changes neither.
    #[tokio::test]
    async fn mark_received_early_shortens_end_date_and_annotates_note() {
        let pool = connect_memory().await.expect("memory db");
        let mut scheduled = new_deposit("爸爸", "2099-01-01");
        scheduled.note = Some("schedule".to_string());
        let created = create(&pool, &scheduled).await.expect("create");

        let received = mark_received(
            &pool,
            created.id,
            &ReceiveInput {
                received_at: "2098-06-15".to_string(),
                interest: Some(500.0),
            },
        )
        .await
        .expect("receive");
        assert_eq!(received.end_date, "2098-06-15");
        assert_eq!(
            received.note.as_deref(),
            Some("schedule\n提早贖回，原到期 2099-01-01")
        );

        // An empty note gains the annotation alone.
        let bare = create(&pool, &new_deposit("媽媽", "2099-01-01"))
            .await
            .expect("create");
        let received = mark_received(
            &pool,
            bare.id,
            &ReceiveInput {
                received_at: "2098-06-15".to_string(),
                interest: None,
            },
        )
        .await
        .expect("receive");
        assert_eq!(received.end_date, "2098-06-15");
        assert_eq!(
            received.note.as_deref(),
            Some("提早贖回，原到期 2099-01-01")
        );

        // On time and late leave end_date and note untouched.
        for received_at in ["2099-01-01", "2099-02-10"] {
            let on_time = create(&pool, &scheduled).await.expect("create");
            let received = mark_received(
                &pool,
                on_time.id,
                &ReceiveInput {
                    received_at: received_at.to_string(),
                    interest: None,
                },
            )
            .await
            .expect("receive");
            assert_eq!(received.end_date, "2099-01-01");
            assert_eq!(received.note.as_deref(), Some("schedule"));
        }
    }

    /// The holder note round-trips trimmed, and a blank clears it; a blank
    /// holder is a `holder` field error.
    #[tokio::test]
    async fn set_note_round_trips_and_clears() {
        let pool = connect_memory().await.expect("memory db");
        let response = set_note(&pool, " 媽媽 ", Some("  note  "))
            .await
            .expect("set");
        assert_eq!(response.holder, "媽媽");
        assert_eq!(response.note.as_deref(), Some("note"));

        let cleared = set_note(&pool, "媽媽", None).await.expect("clear");
        assert_eq!(cleared.note, None);

        let err = set_note(&pool, "  ", Some("x"))
            .await
            .expect_err("blank holder");
        assert!(matches!(err, ServiceError::Validation(fields) if fields[0].field == "holder"));
    }
}
