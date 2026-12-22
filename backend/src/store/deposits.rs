use chrono::Datelike;
use sqlx::Row;
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteRow;

use crate::calc::ValidatedDeposit;
use crate::calc::{DepositFacts, SuggestionDeposit, deposit_total, derive_rate};
use crate::models::{Deposit, DepositStatus, NewDeposit};
use crate::store::{
    Credit, ReceivedFilter, SortOrder, StoreError, now_timestamp, query_builder, static_sql,
    stored_date, today,
};

pub const DEPOSIT_COLUMNS: &str = "id, label, bank, principal, rate, interest, start_date, \
     end_date, received_at, credited_account_id, credited_amount, \
     debited_account_id, debited_amount, note1, note2, sort_order";

pub fn row_to_deposit(row: &SqliteRow, _today: chrono::NaiveDate) -> Result<Deposit, StoreError> {
    let end_date: String = row.try_get("end_date")?;
    let parsed = stored_date("end_date", &end_date)?;
    let principal: Option<f64> = row.try_get("principal")?;
    let interest: Option<f64> = row.try_get("interest")?;
    let received_at: Option<String> = row.try_get("received_at")?;
    let stored_rate: Option<f64> = row.try_get("rate")?;
    let start_date: Option<String> = row.try_get("start_date")?;
    // No entered rate → derive it on read from interest, principal and the
    // start→end days. Never stored.
    let derived = stored_rate
        .is_none()
        .then(|| derive_rate(principal, interest, start_date.as_deref(), &end_date))
        .flatten();
    Ok(Deposit {
        id: row.try_get("id")?,
        label: row.try_get("label")?,
        bank: row.try_get("bank")?,
        principal,
        rate: stored_rate.or(derived),
        rate_derived: derived.is_some(),
        interest,
        start_date,
        end_date,
        received_at: received_at.clone(),
        credited_account_id: row.try_get("credited_account_id")?,
        credited_amount: row.try_get("credited_amount")?,
        debited_account_id: row.try_get("debited_account_id")?,
        debited_amount: row.try_get("debited_amount")?,
        note1: row.try_get("note1")?,
        note2: row.try_get("note2")?,
        sort_order: row.try_get("sort_order")?,
        total: deposit_total(principal, interest),
        // A deposit stays "active" until 收訖 — even past its end date.
        status: if received_at.is_some() {
            DepositStatus::End
        } else {
            DepositStatus::Active
        },
        end_year: parsed.year(),
        end_month: parsed.month(),
    })
}

/// `received`: `Unreceived` lists only 未收訖 rows (`received_at` IS NULL),
/// `Received` only received rows.
pub async fn list(
    pool: &SqlitePool,
    received: Option<ReceivedFilter>,
    year: Option<i32>,
    order: SortOrder,
) -> Result<Vec<Deposit>, StoreError> {
    let mut qb = query_builder(&["SELECT ", DEPOSIT_COLUMNS, " FROM deposits"]);
    let mut glue = " WHERE ";
    if let Some(received) = received {
        qb.push(glue);
        glue = " AND ";
        if received == ReceivedFilter::Received {
            qb.push("received_at IS NOT NULL");
        } else {
            qb.push("received_at IS NULL");
        }
    }
    if let Some(year) = year {
        qb.push(glue)
            .push("end_date >= ")
            .push_bind(format!("{year:04}-01-01"))
            .push(" AND end_date <= ")
            .push_bind(format!("{year:04}-12-31"));
    }
    qb.push(match order {
        SortOrder::Desc => " ORDER BY end_date DESC, sort_order DESC, id DESC",
        SortOrder::Asc => " ORDER BY end_date ASC, sort_order ASC, id ASC",
    });

    let today = today();
    qb.build()
        .fetch_all(pool)
        .await?
        .iter()
        .map(|row| row_to_deposit(row, today))
        .collect::<Result<Vec<_>, _>>()
}

/// `exec` may be the pool or a transaction — `service::deposits::place`
/// inserts inside the placement transaction.
pub async fn insert_deposit<'e, E>(
    exec: E,
    deposit: &ValidatedDeposit,
    sort_order: i64,
    body: &NewDeposit,
) -> Result<i64, StoreError>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let now = now_timestamp();
    // A deposit entered already past its end date is recorded as received —
    // its interest fed 利息 all along. 收訖 only applies to future deposits.
    let received_at = (deposit.end_date.as_str() <= today().to_string().as_str())
        .then(|| deposit.end_date.clone());
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO deposits (label, bank, principal, rate, interest, start_date, end_date, \
         received_at, note1, note2, sort_order, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(deposit.label.as_deref())
    .bind(deposit.bank.as_deref())
    .bind(deposit.principal)
    .bind(deposit.rate)
    .bind(deposit.interest)
    .bind(deposit.start_date.as_deref())
    .bind(&deposit.end_date)
    .bind(&received_at)
    .bind(body.note1.as_deref())
    .bind(body.note2.as_deref())
    .bind(sort_order)
    .bind(&now)
    .bind(&now)
    .fetch_one(exec)
    .await?;
    Ok(id)
}

pub async fn update_deposit(
    pool: &SqlitePool,
    id: i64,
    validated: &ValidatedDeposit,
    note1: &Option<String>,
    note2: &Option<String>,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE deposits SET label = ?, bank = ?, principal = ?, rate = ?, interest = ?, \
         start_date = ?, end_date = ?, note1 = ?, note2 = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&validated.label)
    .bind(&validated.bank)
    .bind(validated.principal)
    .bind(validated.rate)
    .bind(validated.interest)
    .bind(&validated.start_date)
    .bind(&validated.end_date)
    .bind(note1)
    .bind(note2)
    .bind(now_timestamp())
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Record the placement debit on the row, inside the caller's transaction.
pub async fn set_debit(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
    account_id: i64,
    amount: f64,
    now: &str,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE deposits SET debited_account_id = ?, debited_amount = ?, updated_at = ? \
         WHERE id = ?",
    )
    .bind(account_id)
    .bind(amount)
    .bind(now)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// `true` while the stored row carries `received_at` — including the
/// auto-receive `insert_deposit` stamps on a past `end_date`, which is why
/// `place` checks this before debiting.
pub async fn is_received(conn: &mut sqlx::SqliteConnection, id: i64) -> Result<bool, StoreError> {
    Ok(
        sqlx::query_scalar("SELECT received_at IS NOT NULL FROM deposits WHERE id = ?")
            .bind(id)
            .fetch_one(&mut *conn)
            .await?,
    )
}

/// The debit a placement recorded, shaped like a `Credit` for the delete
/// reversal; `None` while either column is NULL.
pub async fn load_debit(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
) -> Result<Option<Credit>, StoreError> {
    let row = sqlx::query("SELECT debited_account_id, debited_amount FROM deposits WHERE id = ?")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| StoreError::NotFound(format!("deposit {id} not found")))?;
    let account_id: Option<i64> = row.try_get("debited_account_id")?;
    let amount: Option<f64> = row.try_get("debited_amount")?;
    Ok(account_id
        .zip(amount)
        .map(|(account_id, amount)| Credit { account_id, amount }))
}

/// The stored 收訖 credit of a deposit, inside the caller's transaction;
/// `None` while either column is NULL.
pub async fn credit(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
) -> Result<Option<Credit>, StoreError> {
    let row = sqlx::query("SELECT credited_account_id, credited_amount FROM deposits WHERE id = ?")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| StoreError::NotFound(format!("deposit {id} not found")))?;
    let account_id: Option<i64> = row.try_get("credited_account_id")?;
    let amount: Option<f64> = row.try_get("credited_amount")?;
    Ok(account_id
        .zip(amount)
        .map(|(account_id, amount)| Credit { account_id, amount }))
}

/// Write (or clear) a deposit's recorded 收訖 credit, inside the caller's
/// transaction.
pub async fn set_credit(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
    credit: Option<Credit>,
) -> Result<(), StoreError> {
    sqlx::query("UPDATE deposits SET credited_account_id = ?, credited_amount = ? WHERE id = ?")
        .bind(credit.map(|c| c.account_id))
        .bind(credit.map(|c| c.amount))
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Rows deleted, inside the caller's transaction — the service checks
/// existence itself before deleting.
pub async fn delete_deposit(conn: &mut sqlx::SqliteConnection, id: i64) -> Result<u64, StoreError> {
    Ok(sqlx::query("DELETE FROM deposits WHERE id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await?
        .rows_affected())
}

pub async fn next_sort_order(pool: &SqlitePool) -> Result<i64, StoreError> {
    Ok(
        sqlx::query_scalar("SELECT COALESCE(MAX(sort_order), 0) + 1 FROM deposits")
            .fetch_one(pool)
            .await?,
    )
}

/// The field values 收訖 stamps on a deposit row; the credit columns are
/// stamped separately by `service::receipt` through [`set_credit`].
#[derive(Debug)]
pub struct MarkReceived<'a> {
    pub received_at: &'a str,
    pub interest: Option<f64>,
    pub end_date: &'a str,
    pub note1: Option<&'a str>,
    pub now: &'a str,
}

/// The `AND received_at IS NULL` guard makes the write itself the
/// already-received check: a second concurrent receive matches no row, so the
/// caller's zero-rows conflict skips the credit and rolls back the
/// transaction. Returns the rows updated.
pub async fn mark_received(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
    input: MarkReceived<'_>,
) -> Result<u64, StoreError> {
    Ok(sqlx::query(
        "UPDATE deposits SET received_at = ?, interest = ?, end_date = ?, note1 = ?, \
         updated_at = ? WHERE id = ? AND received_at IS NULL",
    )
    .bind(input.received_at)
    .bind(input.interest)
    .bind(input.end_date)
    .bind(input.note1)
    .bind(input.now)
    .bind(id)
    .execute(&mut *conn)
    .await?
    .rows_affected())
}

pub async fn load_one(pool: &SqlitePool, id: i64) -> Result<Deposit, StoreError> {
    let row = sqlx::query(static_sql(&[
        "SELECT ",
        DEPOSIT_COLUMNS,
        " FROM deposits WHERE id = ?",
    ]))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| StoreError::NotFound(format!("deposit {id} not found")))?;
    row_to_deposit(&row, today())
}

pub async fn load_all(pool: &SqlitePool) -> Result<Vec<Deposit>, StoreError> {
    let rows = sqlx::query(static_sql(&[
        "SELECT ",
        DEPOSIT_COLUMNS,
        " FROM deposits ORDER BY sort_order, id",
    ]))
    .fetch_all(pool)
    .await?;
    let today = today();
    rows.iter()
        .map(|row| row_to_deposit(row, today))
        .collect::<Result<Vec<_>, _>>()
}

/// The deposits reduced to `principal/interest/end_date` for the year review —
/// unordered, exactly as the original `deposit_facts` loader.
pub async fn year_facts(pool: &SqlitePool) -> Result<Vec<DepositFacts<'static>>, StoreError> {
    let rows = sqlx::query("SELECT principal, interest, end_date, received_at FROM deposits")
        .fetch_all(pool)
        .await?;
    rows_to_facts(&rows)
}

/// The same facts in `sort_order` — the live totals path used that ordering.
pub async fn active_facts(pool: &SqlitePool) -> Result<Vec<DepositFacts<'static>>, StoreError> {
    let rows = sqlx::query(
        "SELECT principal, interest, end_date, received_at FROM deposits \
         ORDER BY sort_order, id",
    )
    .fetch_all(pool)
    .await?;
    rows_to_facts(&rows)
}

/// A loaded deposit reduced to the facts the summary rollups need; a stored
/// `end_date` that will not parse is `Corrupt` — `row_to_deposit` already
/// refused it on the way in, so this can only fail on hand-edited data.
pub fn facts_of(deposit: &Deposit) -> Result<DepositFacts<'_>, StoreError> {
    Ok(DepositFacts {
        bank: deposit.bank.as_deref(),
        principal: deposit.principal,
        interest: deposit.interest,
        end_date: stored_date("end_date", &deposit.end_date)?,
        received: deposit.received_at.is_some(),
    })
}

fn rows_to_facts(rows: &[SqliteRow]) -> Result<Vec<DepositFacts<'static>>, StoreError> {
    let mut facts = Vec::with_capacity(rows.len());
    for row in rows {
        let end_date: String = row.try_get("end_date")?;
        let received_at: Option<String> = row.try_get("received_at")?;
        facts.push(DepositFacts {
            bank: None,
            principal: row.try_get("principal")?,
            interest: row.try_get("interest")?,
            end_date: stored_date("end_date", &end_date)?,
            received: received_at.is_some(),
        });
    }
    Ok(facts)
}

const SUGGESTION_DEPOSIT_COLUMNS: &str =
    "id, label, bank, start_date, end_date, principal, interest, received_at";

fn row_to_suggestion_deposit(row: &SqliteRow) -> Result<SuggestionDeposit, StoreError> {
    let start_date: Option<String> = row.try_get("start_date")?;
    let received_at: Option<String> = row.try_get("received_at")?;
    let end_date: String = row.try_get("end_date")?;
    Ok(SuggestionDeposit {
        id: row.try_get("id")?,
        start_date: start_date
            .map(|date| stored_date("date", &date))
            .transpose()?,
        end_date: stored_date("date", &end_date)?,
        principal: row.try_get::<Option<f64>, _>("principal")?.unwrap_or(0.0),
        interest: row.try_get::<Option<f64>, _>("interest")?.unwrap_or(0.0),
        label: row.try_get("label")?,
        received: received_at.is_some(),
        bank: row.try_get("bank")?,
    })
}

/// Deposits whose start or end date falls in `range` (`[first, next)`); `None`
/// loads them all — the derived 利息 needs every month at once.
pub async fn suggestion_events(
    pool: &SqlitePool,
    range: Option<(String, String)>,
) -> Result<Vec<SuggestionDeposit>, StoreError> {
    let rows = match &range {
        Some((first, next)) => {
            sqlx::query(static_sql(&[
                "SELECT ",
                SUGGESTION_DEPOSIT_COLUMNS,
                " FROM deposits \
             WHERE (start_date IS NOT NULL AND start_date >= ? AND start_date < ?) \
             OR (end_date >= ? AND end_date < ?)",
            ]))
            .bind(first)
            .bind(next)
            .bind(first)
            .bind(next)
            .fetch_all(pool)
            .await?
        }
        None => {
            sqlx::query(static_sql(&[
                "SELECT ",
                SUGGESTION_DEPOSIT_COLUMNS,
                " FROM deposits",
            ]))
            .fetch_all(pool)
            .await?
        }
    };
    rows.iter().map(row_to_suggestion_deposit).collect()
}

/// One deposit as its suggestion event, inside the caller's transaction —
/// the write paths rebuild their Candidate from the stored row.
pub async fn suggestion_event(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
) -> Result<Option<SuggestionDeposit>, StoreError> {
    let row = sqlx::query(static_sql(&[
        "SELECT ",
        SUGGESTION_DEPOSIT_COLUMNS,
        " FROM deposits WHERE id = ?",
    ]))
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?;
    row.as_ref().map(row_to_suggestion_deposit).transpose()
}

/// Next deposit sort order, inside the caller's transaction (the 轉為定期
/// conversion).
pub async fn next_sort_order_tx(conn: &mut sqlx::SqliteConnection) -> Result<i64, StoreError> {
    Ok(
        sqlx::query_scalar("SELECT COALESCE(MAX(sort_order), 0) + 1 FROM deposits")
            .fetch_one(&mut *conn)
            .await?,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connect_memory;
    use crate::test_support::seed_matured_deposit;

    const NOW: &str = "2026-12-22T00:00:00+08:00";

    fn input<'a>(received_at: &'a str, end_date: &'a str, now: &'a str) -> MarkReceived<'a> {
        MarkReceived {
            received_at,
            interest: Some(993.0),
            end_date,
            note1: None,
            now,
        }
    }

    /// The receive guard is in the write itself: the first 收訖 updates one
    /// row, a second concurrent one matches nothing.
    #[tokio::test]
    async fn a_second_mark_received_updates_no_row() {
        let pool = connect_memory().await.expect("memory db");
        let id = seed_matured_deposit(&pool).await;

        let mut tx = pool.begin().await.expect("tx");
        let first = mark_received(&mut tx, id, input("2026-12-01", "2020-01-01", NOW))
            .await
            .expect("first");
        tx.commit().await.expect("commit");
        assert_eq!(first, 1);

        let mut tx = pool.begin().await.expect("tx");
        let second = mark_received(&mut tx, id, input("2026-12-02", "2020-01-01", NOW))
            .await
            .expect("second");
        assert_eq!(second, 0);
    }
}
