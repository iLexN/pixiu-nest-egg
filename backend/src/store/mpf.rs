//! MPF persistence helpers: the history-recording side of account updates.
//! Pure derivation lives in `calc/`; HTTP wiring lives in `routes/mpf.rs`.

use chrono::NaiveDate;
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};

use crate::calc::{MpfAccountFacts, MpfPoint, mpf_figures};
use crate::models::MpfHistoryRow;
use crate::store::{StoreError, now_timestamp, static_sql, stored_date};

const MPF_COLUMNS: &str = "id, label, trustee, contributions, balance, plan_name, \
     member_no, sort_order, seed_max_rate, seed_max_gain, created_at";

const HISTORY_COLUMNS: &str = "id, account_id, recorded_on, contributions, balance, synthetic";

/// The stored row, before derived figures are attached.
#[derive(Debug, Clone)]
pub struct StoredAccount {
    pub id: i64,
    pub label: String,
    pub trustee: Option<String>,
    pub contributions: f64,
    pub balance: f64,
    pub plan_name: Option<String>,
    pub member_no: Option<String>,
    pub sort_order: i64,
    pub seed_max_rate: Option<f64>,
    pub seed_max_gain: Option<f64>,
    pub created_on: NaiveDate,
}

pub fn row_to_stored(row: &SqliteRow) -> Result<StoredAccount, StoreError> {
    let created_at: String = row.try_get("created_at")?;
    let created_on = chrono::DateTime::parse_from_rfc3339(&created_at)
        .map(|stamp| stamp.date_naive())
        .map_err(|_| StoreError::Corrupt(format!("stored created_at {created_at} is not valid")))?;
    Ok(StoredAccount {
        id: row.try_get("id")?,
        label: row.try_get("label")?,
        trustee: row.try_get("trustee")?,
        contributions: row.try_get("contributions")?,
        balance: row.try_get("balance")?,
        plan_name: row.try_get("plan_name")?,
        member_no: row.try_get("member_no")?,
        sort_order: row.try_get("sort_order")?,
        seed_max_rate: row.try_get("seed_max_rate")?,
        seed_max_gain: row.try_get("seed_max_gain")?,
        created_on,
    })
}

fn row_to_history(row: &SqliteRow) -> Result<MpfHistoryRow, StoreError> {
    let contributions: f64 = row.try_get("contributions")?;
    let balance: f64 = row.try_get("balance")?;
    let recorded_on: String = row.try_get("recorded_on")?;
    let figures = mpf_figures(contributions, balance);
    Ok(MpfHistoryRow {
        id: row.try_get("id")?,
        account_id: row.try_get("account_id")?,
        recorded_on: stored_date("recorded_on", &recorded_on)?,
        contributions,
        balance,
        synthetic: row.try_get::<i64, _>("synthetic")? != 0,
        rate: figures.rate,
        gain: figures.gain,
    })
}

pub async fn load_stored(pool: &SqlitePool, id: i64) -> Result<StoredAccount, StoreError> {
    let row = sqlx::query(static_sql(&[
        "SELECT ",
        MPF_COLUMNS,
        " FROM mpf_accounts WHERE id = ?",
    ]))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| StoreError::NotFound(format!("mpf account {id} not found")))?;
    row_to_stored(&row)
}

pub async fn load_all_stored(pool: &SqlitePool) -> Result<Vec<StoredAccount>, StoreError> {
    let rows = sqlx::query(static_sql(&[
        "SELECT ",
        MPF_COLUMNS,
        " FROM mpf_accounts ORDER BY sort_order, id",
    ]))
    .fetch_all(pool)
    .await?;
    rows.iter().map(row_to_stored).collect()
}

pub async fn load_history(
    pool: &SqlitePool,
    account_id: Option<i64>,
) -> Result<Vec<MpfHistoryRow>, StoreError> {
    let rows = match account_id {
        Some(id) => {
            sqlx::query(static_sql(&[
                "SELECT ",
                HISTORY_COLUMNS,
                " FROM mpf_history WHERE account_id = ? ORDER BY recorded_on, id",
            ]))
            .bind(id)
            .fetch_all(pool)
            .await?
        }
        None => {
            sqlx::query(static_sql(&[
                "SELECT ",
                HISTORY_COLUMNS,
                " FROM mpf_history ORDER BY recorded_on, id",
            ]))
            .fetch_all(pool)
            .await?
        }
    };
    rows.iter().map(row_to_history).collect()
}

/// One year's history rows, newest first — the 記錄 page's read. Dates are
/// `YYYY-MM-DD` text, so the year is a plain string range.
pub async fn load_history_year(
    pool: &SqlitePool,
    year: i32,
    account_id: Option<i64>,
) -> Result<Vec<MpfHistoryRow>, StoreError> {
    let from = format!("{year:04}-01-01");
    let to = format!("{:04}-01-01", i64::from(year) + 1);
    let rows = match account_id {
        Some(id) => sqlx::query(static_sql(&[
            "SELECT ",
            HISTORY_COLUMNS,
            " FROM mpf_history WHERE recorded_on >= ? AND recorded_on < ?              AND account_id = ? ORDER BY recorded_on DESC, id DESC",
        ]))
        .bind(&from)
        .bind(&to)
        .bind(id)
        .fetch_all(pool)
        .await?,
        None => sqlx::query(static_sql(&[
            "SELECT ",
            HISTORY_COLUMNS,
            " FROM mpf_history WHERE recorded_on >= ? AND recorded_on < ?              ORDER BY recorded_on DESC, id DESC",
        ]))
        .bind(&from)
        .bind(&to)
        .fetch_all(pool)
        .await?,
    };
    rows.iter().map(row_to_history).collect()
}

pub fn facts_of(account: &StoredAccount, history: &[MpfHistoryRow]) -> MpfAccountFacts {
    MpfAccountFacts {
        created_on: account.created_on,
        contributions: account.contributions,
        balance: account.balance,
        seed_max_rate: account.seed_max_rate,
        seed_max_gain: account.seed_max_gain,
        history: history
            .iter()
            .filter(|row| row.account_id == account.id)
            .map(|row| MpfPoint {
                recorded_on: row.recorded_on,
                contributions: row.contributions,
                balance: row.balance,
            })
            .collect(),
    }
}

/// Record one contributions/balance update inside an open transaction. When
/// the account has no history yet and `fallback_on` (its creation date)
/// predates today, first write a synthetic baseline row dated `fallback_on`
/// with the pre-update values so earlier as-of lookups still resolve — then
/// upsert today's row so same-day corrections replace rather than append.
pub async fn record_history(
    conn: &mut sqlx::SqliteConnection,
    account_id: i64,
    previous: (f64, f64),
    current: (f64, f64),
    today: NaiveDate,
    fallback_on: NaiveDate,
) -> Result<(), StoreError> {
    let has_history: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM mpf_history WHERE account_id = ?)")
            .bind(account_id)
            .fetch_one(&mut *conn)
            .await?;

    if !has_history && fallback_on < today {
        sqlx::query(
            "INSERT OR IGNORE INTO mpf_history \
             (account_id, recorded_on, contributions, balance, synthetic) \
             VALUES (?, ?, ?, ?, 1)",
        )
        .bind(account_id)
        .bind(fallback_on.to_string())
        .bind(previous.0)
        .bind(previous.1)
        .execute(&mut *conn)
        .await?;
    }

    sqlx::query(
        "INSERT INTO mpf_history \
         (account_id, recorded_on, contributions, balance, synthetic) \
         VALUES (?, ?, ?, ?, 0) \
         ON CONFLICT (account_id, recorded_on) DO UPDATE SET \
         contributions = excluded.contributions, balance = excluded.balance, synthetic = 0",
    )
    .bind(account_id)
    .bind(today.to_string())
    .bind(current.0)
    .bind(current.1)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn next_sort_order(pool: &SqlitePool) -> Result<i64, StoreError> {
    Ok(
        sqlx::query_scalar("SELECT COALESCE(MAX(sort_order), 0) + 1 FROM mpf_accounts")
            .fetch_one(pool)
            .await?,
    )
}

/// The writable `mpf_accounts` columns shared by `insert_account` and
/// `update_account`; `sort_order` and `id` stay regular args.
#[derive(Debug)]
pub struct MpfAccountFields<'a> {
    pub label: &'a str,
    pub trustee: Option<&'a str>,
    pub contributions: f64,
    pub balance: f64,
    pub plan_name: Option<&'a str>,
    pub member_no: Option<&'a str>,
}

pub async fn insert_account(
    pool: &SqlitePool,
    fields: &MpfAccountFields<'_>,
    sort_order: i64,
) -> Result<i64, StoreError> {
    let now = now_timestamp();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO mpf_accounts (label, trustee, contributions, balance, plan_name, \
         member_no, sort_order, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(fields.label)
    .bind(fields.trustee)
    .bind(fields.contributions)
    .bind(fields.balance)
    .bind(fields.plan_name)
    .bind(fields.member_no)
    .bind(sort_order)
    .bind(&now)
    .bind(&now)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

pub async fn update_account(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
    fields: &MpfAccountFields<'_>,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE mpf_accounts SET label = ?, trustee = ?, contributions = ?, balance = ?, \
         plan_name = ?, member_no = ?, updated_at = ? WHERE id = ?",
    )
    .bind(fields.label)
    .bind(fields.trustee)
    .bind(fields.contributions)
    .bind(fields.balance)
    .bind(fields.plan_name)
    .bind(fields.member_no)
    .bind(now_timestamp())
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn count_history(pool: &SqlitePool, account_id: i64) -> Result<i64, StoreError> {
    Ok(
        sqlx::query_scalar("SELECT COUNT(*) FROM mpf_history WHERE account_id = ?")
            .bind(account_id)
            .fetch_one(pool)
            .await?,
    )
}

pub async fn delete_account(pool: &SqlitePool, id: i64) -> Result<(), StoreError> {
    sqlx::query("DELETE FROM mpf_accounts WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

/// Rows deleted, so the handler can tell "not found" apart from success.
pub async fn delete_history(pool: &SqlitePool, id: i64) -> Result<u64, StoreError> {
    Ok(sqlx::query("DELETE FROM mpf_history WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?
        .rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connect_memory;

    async fn insert_account(pool: &SqlitePool, created_at: &str) -> i64 {
        sqlx::query_scalar(
            "INSERT INTO mpf_accounts (label, sort_order, created_at, updated_at) \
             VALUES ('acc', 1, ?, ?) RETURNING id",
        )
        .bind(created_at)
        .bind(created_at)
        .fetch_one(pool)
        .await
        .expect("insert account")
    }

    async fn history(pool: &SqlitePool, account_id: i64) -> Vec<(String, f64, f64, i64)> {
        sqlx::query_as(
            "SELECT recorded_on, contributions, balance, synthetic FROM mpf_history \
             WHERE account_id = ? ORDER BY recorded_on",
        )
        .bind(account_id)
        .fetch_all(pool)
        .await
        .expect("read history")
    }

    async fn insert_history(pool: &SqlitePool, account_id: i64, recorded_on: &str) {
        sqlx::query(
            "INSERT INTO mpf_history \
             (account_id, recorded_on, contributions, balance, synthetic) \
             VALUES (?, ?, 0, 0, 0)",
        )
        .bind(account_id)
        .bind(recorded_on)
        .execute(pool)
        .await
        .expect("insert history");
    }

    async fn record(
        pool: &SqlitePool,
        account_id: i64,
        previous: (f64, f64),
        current: (f64, f64),
        today: &str,
        fallback_on: &str,
    ) {
        let mut tx = pool.begin().await.expect("begin");
        record_history(
            &mut tx,
            account_id,
            previous,
            current,
            NaiveDate::parse_from_str(today, "%Y-%m-%d").unwrap(),
            NaiveDate::parse_from_str(fallback_on, "%Y-%m-%d").unwrap(),
        )
        .await
        .expect("record history");
        tx.commit().await.expect("commit");
    }

    #[tokio::test]
    async fn load_history_year_returns_only_that_year_newest_first() {
        let pool = connect_memory().await.unwrap();
        let id = insert_account(&pool, "2025-01-01T00:00:00+08:00").await;
        for date in ["2025-12-31", "2026-01-31", "2026-02-28"] {
            insert_history(&pool, id, date).await;
        }

        let rows = load_history_year(&pool, 2026, None).await.unwrap();
        assert_eq!(
            rows.iter()
                .map(|row| row.recorded_on.to_string())
                .collect::<Vec<_>>(),
            vec!["2026-02-28", "2026-01-31"]
        );
    }

    #[tokio::test]
    async fn load_history_year_keeps_only_the_given_account() {
        let pool = connect_memory().await.unwrap();
        let first = insert_account(&pool, "2025-01-01T00:00:00+08:00").await;
        let second = insert_account(&pool, "2025-01-01T00:00:00+08:00").await;
        insert_history(&pool, first, "2026-01-31").await;
        insert_history(&pool, second, "2026-01-31").await;
        insert_history(&pool, second, "2026-02-28").await;

        let rows = load_history_year(&pool, 2026, Some(first)).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert!(rows.iter().all(|row| row.account_id == first));
    }

    #[tokio::test]
    async fn load_history_year_handles_the_largest_year_without_overflow() {
        let pool = connect_memory().await.unwrap();
        let rows = load_history_year(&pool, i32::MAX, None).await.unwrap();
        assert!(rows.is_empty());
    }

    #[tokio::test]
    async fn load_history_fails_corrupt_on_a_bad_stored_date() {
        let pool = connect_memory().await.unwrap();
        let id = insert_account(&pool, "2025-01-01T00:00:00+08:00").await;
        insert_history(&pool, id, "not-a-date").await;

        let err = load_history(&pool, None).await.unwrap_err();
        assert!(matches!(err, StoreError::Corrupt(_)), "got {err}");
    }

    #[tokio::test]
    async fn same_day_updates_replace_the_row() {
        let pool = connect_memory().await.unwrap();
        let id = insert_account(&pool, "2026-09-01T00:00:00+08:00").await;

        record(
            &pool,
            id,
            (0.0, 0.0),
            (100.0, 110.0),
            "2026-09-17",
            "2026-09-01",
        )
        .await;
        record(
            &pool,
            id,
            (100.0, 110.0),
            (100.0, 120.0),
            "2026-09-17",
            "2026-09-01",
        )
        .await;

        let rows = history(&pool, id).await;
        assert_eq!(
            rows,
            vec![
                ("2026-09-01".to_string(), 0.0, 0.0, 1),
                ("2026-09-17".to_string(), 100.0, 120.0, 0),
            ]
        );
    }

    #[tokio::test]
    async fn first_update_writes_a_creation_day_baseline() {
        let pool = connect_memory().await.unwrap();
        let id = insert_account(&pool, "2026-07-10T00:00:00+08:00").await;

        record(
            &pool,
            id,
            (80.0, 90.0),
            (100.0, 150.0),
            "2026-10-05",
            "2026-07-10",
        )
        .await;

        // A single synthetic baseline at the creation date — no month-end
        // rows for the gap in between.
        let rows = history(&pool, id).await;
        assert_eq!(
            rows,
            vec![
                ("2026-07-10".to_string(), 80.0, 90.0, 1),
                ("2026-10-05".to_string(), 100.0, 150.0, 0),
            ]
        );
    }

    #[tokio::test]
    async fn same_day_creation_writes_no_baseline() {
        let pool = connect_memory().await.unwrap();
        let id = insert_account(&pool, "2026-10-05T00:00:00+08:00").await;

        record(
            &pool,
            id,
            (80.0, 90.0),
            (100.0, 150.0),
            "2026-10-05",
            "2026-10-05",
        )
        .await;

        let rows = history(&pool, id).await;
        assert_eq!(rows, vec![("2026-10-05".to_string(), 100.0, 150.0, 0)]);
    }

    #[tokio::test]
    async fn later_updates_add_no_baseline_or_gap_rows() {
        let pool = connect_memory().await.unwrap();
        let id = insert_account(&pool, "2026-08-01T00:00:00+08:00").await;

        record(
            &pool,
            id,
            (0.0, 0.0),
            (100.0, 110.0),
            "2026-08-28",
            "2026-08-01",
        )
        .await;
        // History now exists, so the multi-month gap writes only today's row.
        record(
            &pool,
            id,
            (100.0, 110.0),
            (100.0, 130.0),
            "2026-10-05",
            "2026-08-01",
        )
        .await;

        let rows = history(&pool, id).await;
        assert_eq!(
            rows,
            vec![
                ("2026-08-01".to_string(), 0.0, 0.0, 1),
                ("2026-08-28".to_string(), 100.0, 110.0, 0),
                ("2026-10-05".to_string(), 100.0, 130.0, 0),
            ]
        );
    }
}
