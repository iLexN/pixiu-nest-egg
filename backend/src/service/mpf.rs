use chrono::Datelike;
use serde::Serialize;
use sqlx::SqlitePool;

use crate::calc::{
    MpfAccountInput, MpfPoint, MpfTotals, history_years, mpf_figures, mpf_last_month, mpf_max,
    mpf_totals, validate_mpf_account,
};
use crate::models::{MpfAccount, MpfAccountPatch, MpfHistoryRow, NewMpfAccount};
use crate::patch::merge_text;
use crate::service::ServiceError;
use crate::store::mpf::{self, StoredAccount};
use crate::store::{StoreError, today};

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct MpfResponse {
    pub today: String,
    pub accounts: Vec<MpfAccount>,
    pub totals: MpfTotals,
    pub note: Option<String>,
    pub history_years: Vec<i32>,
}

/// The MPF page read model — accounts with derived figures, note, totals,
/// and the years available on the history read. History rows themselves are
/// served one year at a time by `history`.
pub async fn overview(pool: &SqlitePool) -> Result<MpfResponse, StoreError> {
    let today = today();
    let stored = mpf::load_all_stored(pool).await?;
    let history = mpf::load_history(pool, None).await?;
    let accounts: Vec<MpfAccount> = stored
        .iter()
        .map(|account| present_account(account, &history, today))
        .collect();
    let facts: Vec<_> = stored
        .iter()
        .map(|account| mpf::facts_of(account, &history))
        .collect();
    let seed_max = crate::store::settings::mpf_seed_max(pool).await?;
    let totals = mpf_totals(&facts, today, seed_max.0, seed_max.1);
    let note = crate::store::settings::mpf_note(pool).await?;
    let years = history.iter().map(|row| row.recorded_on.year());
    Ok(MpfResponse {
        today: today.to_string(),
        accounts,
        totals,
        note,
        history_years: history_years(years, today),
    })
}

/// One year's history rows, newest first. `Err(NotFound)` while `account_id`
/// names no account; a year with no rows is `Ok(vec![])`.
pub async fn history(
    pool: &SqlitePool,
    year: i32,
    account_id: Option<i64>,
) -> Result<Vec<MpfHistoryRow>, ServiceError> {
    if let Some(id) = account_id {
        mpf::load_stored(pool, id).await?;
    }
    Ok(mpf::load_history_year(pool, year, account_id).await?)
}

/// Create an account at the market's next `sort_order` and return it
/// presented. `Err(Validation)` on invalid figures.
pub async fn create(pool: &SqlitePool, body: &NewMpfAccount) -> Result<MpfAccount, ServiceError> {
    let contributions = body.contributions.unwrap_or(0.0);
    let balance = body.balance.unwrap_or(0.0);
    validate_mpf_account(&MpfAccountInput {
        label: &body.label,
        contributions,
        balance,
    })
    .map_err(ServiceError::Validation)?;

    let sort_order = mpf::next_sort_order(pool).await?;
    let id = mpf::insert_account(
        pool,
        &mpf::MpfAccountFields {
            label: body.label.trim(),
            trustee: body.trustee.as_deref(),
            contributions,
            balance,
            plan_name: body.plan_name.as_deref(),
            member_no: body.member_no.as_deref(),
        },
        sort_order,
    )
    .await?;

    let stored = mpf::load_stored(pool, id).await?;
    Ok(present_account(&stored, &[], today()))
}

/// Delete an account. An account with history rows is `Err(Conflict)` so the
/// record never loses its past; `Err(NotFound)` while `id` names no account.
pub async fn remove(pool: &SqlitePool, id: i64) -> Result<(), ServiceError> {
    mpf::load_stored(pool, id).await?;
    if mpf::count_history(pool, id).await? > 0 {
        return Err(ServiceError::Conflict(format!(
            "mpf account {id} has history records"
        )));
    }
    mpf::delete_account(pool, id).await?;
    Ok(())
}

/// Store the MPF page note (`None`/blank clears it); returns the stored note.
pub async fn set_note(
    pool: &SqlitePool,
    note: Option<&str>,
) -> Result<Option<String>, ServiceError> {
    crate::store::settings::set_mpf_note(pool, note).await?;
    Ok(crate::store::settings::mpf_note(pool).await?)
}

/// Delete a history row. `Err(NotFound)` while `id` names no row.
pub async fn remove_history(pool: &SqlitePool, id: i64) -> Result<(), ServiceError> {
    if mpf::delete_history(pool, id).await? == 0 {
        return Err(ServiceError::NotFound(format!(
            "mpf history row {id} not found"
        )));
    }
    Ok(())
}

/// Patch an account in one transaction: `record_history` only when
/// contributions or balance actually changed. Returns the presented account.
/// `Err(NotFound)` while `id` names no account.
pub async fn update(
    pool: &SqlitePool,
    id: i64,
    patch: &MpfAccountPatch,
) -> Result<MpfAccount, ServiceError> {
    let existing = mpf::load_stored(pool, id).await?;

    let label = patch.label.clone().unwrap_or(existing.label);
    let trustee = merge_text(patch.trustee.clone(), existing.trustee);
    let plan_name = merge_text(patch.plan_name.clone(), existing.plan_name);
    let member_no = merge_text(patch.member_no.clone(), existing.member_no);
    let contributions = patch
        .contributions
        .flatten()
        .unwrap_or(existing.contributions);
    let balance = patch.balance.flatten().unwrap_or(existing.balance);

    validate_mpf_account(&MpfAccountInput {
        label: &label,
        contributions,
        balance,
    })
    .map_err(ServiceError::Validation)?;

    #[expect(
        clippy::float_cmp,
        reason = "any stored-vs-input difference marks the account changed"
    )]
    let values_changed = contributions != existing.contributions || balance != existing.balance;

    let mut tx = pool.begin().await.map_err(StoreError::from)?;
    mpf::update_account(
        &mut tx,
        id,
        &mpf::MpfAccountFields {
            label: label.trim(),
            trustee: trustee.as_deref(),
            contributions,
            balance,
            plan_name: plan_name.as_deref(),
            member_no: member_no.as_deref(),
        },
    )
    .await?;
    if values_changed {
        mpf::record_history(
            &mut tx,
            id,
            (existing.contributions, existing.balance),
            (contributions, balance),
            today(),
            existing.created_on,
        )
        .await?;
    }
    tx.commit().await.map_err(StoreError::from)?;

    let stored = mpf::load_stored(pool, id).await?;
    let history = mpf::load_history(pool, Some(id)).await?;
    Ok(present_account(&stored, &history, today()))
}

/// A stored MPF account plus its derived figures and history cells.
pub fn present_account(
    account: &StoredAccount,
    history: &[MpfHistoryRow],
    today: chrono::NaiveDate,
) -> MpfAccount {
    let facts = mpf::facts_of(account, history);
    let current = MpfPoint {
        recorded_on: today,
        contributions: account.contributions,
        balance: account.balance,
    };
    let figures = mpf_figures(account.contributions, account.balance);
    MpfAccount {
        id: account.id,
        label: account.label.clone(),
        trustee: account.trustee.clone(),
        contributions: account.contributions,
        balance: account.balance,
        plan_name: account.plan_name.clone(),
        member_no: account.member_no.clone(),
        sort_order: account.sort_order,
        rate: figures.rate,
        gain: figures.gain,
        last_month: mpf_last_month(&facts.history, today),
        max: mpf_max(
            &facts.history,
            Some(current),
            account.seed_max_rate,
            account.seed_max_gain,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn balance_patch(balance: f64) -> MpfAccountPatch {
        MpfAccountPatch {
            label: None,
            trustee: None,
            contributions: None,
            balance: Some(Some(balance)),
            plan_name: None,
            member_no: None,
        }
    }

    fn account_fields() -> mpf::MpfAccountFields<'static> {
        mpf::MpfAccountFields {
            label: "MPF",
            trustee: None,
            contributions: 1000.0,
            balance: 2000.0,
            plan_name: None,
            member_no: None,
        }
    }

    async fn history_count(pool: &SqlitePool, id: i64) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM mpf_history WHERE account_id = ?")
            .bind(id)
            .fetch_one(pool)
            .await
            .expect("count")
    }

    #[tokio::test]
    async fn update_records_history_only_when_values_change() {
        let pool = crate::db::connect_memory().await.expect("memory db");
        let id = mpf::insert_account(&pool, &account_fields(), 0)
            .await
            .expect("account");

        update(&pool, id, &balance_patch(2000.0))
            .await
            .expect("same");
        assert_eq!(history_count(&pool, id).await, 0);

        update(&pool, id, &balance_patch(2500.0))
            .await
            .expect("changed");
        assert!(history_count(&pool, id).await >= 1);
    }

    /// create lands the account at the next `sort_order`; invalid figures are
    /// `Err(Validation)`.
    #[tokio::test]
    async fn create_assigns_sort_order_and_validates() {
        let pool = crate::db::connect_memory().await.expect("memory db");

        let bad = create(
            &pool,
            &NewMpfAccount {
                label: "  ".to_string(),
                trustee: None,
                contributions: None,
                balance: None,
                plan_name: None,
                member_no: None,
            },
        )
        .await
        .expect_err("blank label");
        assert!(matches!(bad, ServiceError::Validation(_)));

        let first = create(
            &pool,
            &NewMpfAccount {
                label: "MPF A".to_string(),
                trustee: None,
                contributions: Some(1000.0),
                balance: Some(2000.0),
                plan_name: None,
                member_no: None,
            },
        )
        .await
        .expect("first");
        let second = create(
            &pool,
            &NewMpfAccount {
                label: "MPF B".to_string(),
                trustee: None,
                contributions: None,
                balance: None,
                plan_name: None,
                member_no: None,
            },
        )
        .await
        .expect("second");
        assert_eq!(first.sort_order, 1);
        assert_eq!(second.sort_order, 2);
    }

    /// An account with history is `Err(Conflict)`; a clean account deletes;
    /// unknown ids are `Err(NotFound)` on both delete paths.
    #[tokio::test]
    async fn remove_guards_history_and_missing_ids() {
        let pool = crate::db::connect_memory().await.expect("memory db");
        let id = mpf::insert_account(&pool, &account_fields(), 0)
            .await
            .expect("account");
        update(&pool, id, &balance_patch(3000.0))
            .await
            .expect("history seed");

        let conflict = remove(&pool, id).await.expect_err("has history");
        assert_eq!(
            conflict.to_string(),
            format!("mpf account {id} has history records")
        );

        let missing = remove(&pool, 9999).await.expect_err("missing");
        assert_eq!(missing.to_string(), "mpf account 9999 not found");

        let missing_row = remove_history(&pool, 9999).await.expect_err("missing row");
        assert_eq!(missing_row.to_string(), "mpf history row 9999 not found");

        let row: i64 = sqlx::query_scalar("SELECT id FROM mpf_history WHERE account_id = ?")
            .bind(id)
            .fetch_one(&pool)
            .await
            .expect("history row");
        remove_history(&pool, row).await.expect("delete row");
        remove(&pool, id).await.expect("now clean");
    }

    /// `history_years` is the distinct history years plus today's.
    #[tokio::test]
    async fn overview_lists_history_years_plus_today() {
        let pool = crate::db::connect_memory().await.expect("memory db");
        let today = today();

        let empty = overview(&pool).await.expect("empty overview");
        assert_eq!(empty.history_years, vec![today.year()]);

        let id = mpf::insert_account(&pool, &account_fields(), 0)
            .await
            .expect("account");
        // Month-end rows in the two years before today's: none of the data
        // years is today's, so only `history_years` brings today's year in.
        let data_years = [today.year() - 2, today.year() - 1];
        for year in data_years {
            sqlx::query(
                "INSERT INTO mpf_history \
                 (account_id, recorded_on, contributions, balance, synthetic) \
                 VALUES (?, ?, 0, 0, 0)",
            )
            .bind(id)
            .bind(format!("{year}-12-31"))
            .execute(&pool)
            .await
            .expect("history row");
        }

        let response = overview(&pool).await.expect("overview");
        let mut expected = data_years.to_vec();
        expected.push(today.year());
        assert_eq!(response.history_years, expected);
    }

    /// An unknown account id is `Err(NotFound)`; a year with no rows is
    /// `Ok(vec![])`.
    #[tokio::test]
    async fn history_rejects_unknown_account_and_empty_year() {
        let pool = crate::db::connect_memory().await.expect("memory db");

        let missing = history(&pool, 2026, Some(9999)).await.expect_err("missing");
        assert_eq!(missing.to_string(), "mpf account 9999 not found");

        let rows = history(&pool, 1999, None).await.expect("empty year");
        assert!(rows.is_empty());
    }

    /// The page note round-trips and clears.
    #[tokio::test]
    async fn set_note_round_trips_and_clears() {
        let pool = crate::db::connect_memory().await.expect("memory db");
        let stored = set_note(&pool, Some("employer + voluntary"))
            .await
            .expect("set");
        assert_eq!(stored.as_deref(), Some("employer + voluntary"));

        let cleared = set_note(&pool, None).await.expect("clear");
        assert_eq!(cleared, None);
    }
}
