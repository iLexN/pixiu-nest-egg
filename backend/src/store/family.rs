//! Family deposits (家人 定期): the same registry and 收訖 lifecycle as
//! `deposits.rs`, but hard-isolated — this module must never credit a cash
//! row or record a month item, because family money is not the user's money.

use chrono::Datelike;
use sqlx::Row;
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteRow;

use crate::calc::{DepositFacts, ValidatedDeposit, deposit_total};
use crate::models::{DepositStatus, FamilyDeposit};
use crate::store::{ReceivedFilter, SortOrder, StoreError, now_timestamp, stored_date};

pub const FAMILY_DEPOSIT_COLUMNS: &str = "id, holder, label, bank, principal, interest, \
     start_date, end_date, received_at, note, sort_order";

/// Like `row_to_deposit` minus the bank-in columns family deposits don't have;
/// `status` derives from `received_at` only (never auto-ended by date).
pub fn row_to_family_deposit(row: &SqliteRow) -> Result<FamilyDeposit, StoreError> {
    let end_date: String = row.try_get("end_date")?;
    let parsed = stored_date("end_date", &end_date)?;
    let principal: Option<f64> = row.try_get("principal")?;
    let interest: Option<f64> = row.try_get("interest")?;
    let received_at: Option<String> = row.try_get("received_at")?;
    Ok(FamilyDeposit {
        id: row.try_get("id")?,
        holder: row.try_get("holder")?,
        label: row.try_get("label")?,
        bank: row.try_get("bank")?,
        principal,
        interest,
        start_date: row.try_get("start_date")?,
        end_date,
        received_at: received_at.clone(),
        note: row.try_get("note")?,
        sort_order: row.try_get("sort_order")?,
        total: deposit_total(principal, interest),
        status: if received_at.is_some() {
            DepositStatus::End
        } else {
            DepositStatus::Active
        },
        end_year: parsed.year(),
        end_month: parsed.month(),
    })
}

/// A loaded family deposit reduced to the facts the summary needs — the same
/// parse-once rule as `store::deposits::facts_of`.
pub fn facts_of(deposit: &FamilyDeposit) -> Result<DepositFacts<'_>, StoreError> {
    Ok(DepositFacts {
        bank: deposit.bank.as_deref(),
        principal: deposit.principal,
        interest: deposit.interest,
        end_date: stored_date("end_date", &deposit.end_date)?,
        received: deposit.received_at.is_some(),
    })
}

/// `received`: `Unreceived` lists only 未收訖 rows, `Received` only received.
pub async fn list(
    pool: &SqlitePool,
    received: Option<ReceivedFilter>,
    holder: Option<&str>,
    year: Option<i32>,
    order: SortOrder,
) -> Result<Vec<FamilyDeposit>, StoreError> {
    let mut sql = format!("SELECT {FAMILY_DEPOSIT_COLUMNS} FROM family_deposits");
    let mut conditions: Vec<&str> = Vec::new();
    if let Some(received) = received {
        if received == ReceivedFilter::Received {
            conditions.push("received_at IS NOT NULL");
        } else {
            conditions.push("received_at IS NULL");
        }
    }
    if holder.is_some() {
        conditions.push("holder = ?");
    }
    if year.is_some() {
        conditions.push("end_date >= ? AND end_date <= ?");
    }
    if !conditions.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&conditions.join(" AND "));
    }
    sql.push_str(match order {
        SortOrder::Desc => " ORDER BY end_date DESC, sort_order DESC, id DESC",
        SortOrder::Asc => " ORDER BY end_date ASC, sort_order ASC, id ASC",
    });

    let mut statement = sqlx::query(sqlx::AssertSqlSafe(sql));
    if let Some(holder) = holder {
        statement = statement.bind(holder);
    }
    if let Some(year) = year {
        statement = statement
            .bind(format!("{year:04}-01-01"))
            .bind(format!("{year:04}-12-31"));
    }

    statement
        .fetch_all(pool)
        .await?
        .iter()
        .map(row_to_family_deposit)
        .collect::<Result<Vec<_>, _>>()
}

pub async fn next_sort_order(pool: &SqlitePool) -> Result<i64, StoreError> {
    Ok(
        sqlx::query_scalar("SELECT COALESCE(MAX(sort_order), 0) + 1 FROM family_deposits")
            .fetch_one(pool)
            .await?,
    )
}

/// Unlike `deposits`, a past `end_date` is never auto-received — the user
/// confirms receipt explicitly with 收訖.
pub async fn insert_family_deposit(
    pool: &SqlitePool,
    holder: &str,
    validated: &ValidatedDeposit,
    note: Option<&str>,
    sort_order: i64,
) -> Result<i64, StoreError> {
    let now = now_timestamp();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO family_deposits (holder, label, bank, principal, interest, start_date, \
         end_date, note, sort_order, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(holder)
    .bind(validated.label.as_deref())
    .bind(validated.bank.as_deref())
    .bind(validated.principal)
    .bind(validated.interest)
    .bind(validated.start_date.as_deref())
    .bind(&validated.end_date)
    .bind(note)
    .bind(sort_order)
    .bind(&now)
    .bind(&now)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

pub async fn update_family_deposit(
    pool: &SqlitePool,
    id: i64,
    holder: &str,
    validated: &ValidatedDeposit,
    note: &Option<String>,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE family_deposits SET holder = ?, label = ?, bank = ?, principal = ?, \
         interest = ?, start_date = ?, end_date = ?, note = ?, updated_at = ? WHERE id = ?",
    )
    .bind(holder)
    .bind(validated.label.as_deref())
    .bind(validated.bank.as_deref())
    .bind(validated.principal)
    .bind(validated.interest)
    .bind(validated.start_date.as_deref())
    .bind(&validated.end_date)
    .bind(note)
    .bind(now_timestamp())
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Rows deleted, so the handler can tell "not found" apart from success.
pub async fn delete_family_deposit(pool: &SqlitePool, id: i64) -> Result<u64, StoreError> {
    Ok(sqlx::query("DELETE FROM family_deposits WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?
        .rows_affected())
}

/// The field values 收訖 stamps on a family deposit row.
#[derive(Debug)]
pub struct MarkReceived<'a> {
    pub received_at: &'a str,
    pub interest: Option<f64>,
    pub end_date: &'a str,
    pub note: Option<&'a str>,
}

/// 收訖 the family deposit — the single-domain atomic op owns the
/// already-received guard, like deposits/bonds where the domain path checks.
/// `Err(NotFound)` while `id` names no deposit, `Err(Conflict)` when it was
/// already received.
pub async fn mark_received(
    pool: &SqlitePool,
    id: i64,
    input: MarkReceived<'_>,
) -> Result<(), StoreError> {
    let stored: Option<Option<String>> =
        sqlx::query_scalar("SELECT received_at FROM family_deposits WHERE id = ?")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    match stored {
        None => {
            return Err(StoreError::NotFound(format!(
                "family deposit {id} not found"
            )));
        }
        Some(Some(_)) => {
            return Err(StoreError::Conflict(format!(
                "family deposit {id} is already received"
            )));
        }
        Some(None) => {}
    }
    sqlx::query(
        "UPDATE family_deposits SET received_at = ?, interest = ?, end_date = ?, note = ?, \
         updated_at = ? WHERE id = ?",
    )
    .bind(input.received_at)
    .bind(input.interest)
    .bind(input.end_date)
    .bind(input.note)
    .bind(now_timestamp())
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn load_one(pool: &SqlitePool, id: i64) -> Result<FamilyDeposit, StoreError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {FAMILY_DEPOSIT_COLUMNS} FROM family_deposits WHERE id = ?"
    )))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| StoreError::NotFound(format!("family deposit {id} not found")))?;
    row_to_family_deposit(&row)
}

pub async fn load_all(pool: &SqlitePool) -> Result<Vec<FamilyDeposit>, StoreError> {
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {FAMILY_DEPOSIT_COLUMNS} FROM family_deposits ORDER BY sort_order, id"
    )))
    .fetch_all(pool)
    .await?;
    rows.iter()
        .map(row_to_family_deposit)
        .collect::<Result<Vec<_>, _>>()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connect_memory;

    /// 收訖 is final: marking an already-received deposit conflicts, and an
    /// unknown id is `NotFound`.
    #[tokio::test]
    async fn mark_received_on_a_received_deposit_conflicts() {
        let pool = connect_memory().await.expect("memory db");
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO family_deposits (holder, label, principal, end_date, received_at, \
             sort_order, created_at, updated_at) \
             VALUES ('媽媽', 'SC-9179', 100000, '2020-01-01', '2020-01-01', 1, \
             '2026-01-01T00:00:00', '2026-01-01T00:00:00') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        let err = mark_received(
            &pool,
            id,
            MarkReceived {
                received_at: "2026-11-16",
                interest: Some(500.0),
                end_date: "2026-11-16",
                note: None,
            },
        )
        .await
        .expect_err("already received");
        assert!(matches!(err, StoreError::Conflict(_)));

        let err = mark_received(
            &pool,
            9999,
            MarkReceived {
                received_at: "2026-11-16",
                interest: None,
                end_date: "2026-11-16",
                note: None,
            },
        )
        .await
        .expect_err("unknown id");
        assert!(matches!(err, StoreError::NotFound(_)));
    }
}
