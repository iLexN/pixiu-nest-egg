use sqlx::Row;
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteRow;

use crate::calc::{
    BondYearFacts, SuggestionBond, SuggestionReceipt, ValidatedBond, ValidatedCoupon, bond_active,
    coupon_expected, coupon_status, coupon_variance,
};
use crate::models::{Bond, BondCoupon, BondStatus, NewBond, NewBondCoupon};
use crate::store::{Credit, StoreError, now_timestamp, stored_date, today};

/// `next_pay_date` comes from a scalar subquery on non-received coupons.
pub const BOND_SELECT: &str = "SELECT b.id, b.label, b.issue_no, b.principal, b.maturity_date, \
     b.received_at, b.credited_account_id, b.credited_amount, b.note, b.sort_order, \
     (SELECT MIN(c.pay_date) FROM bond_coupons c \
     WHERE c.bond_id = b.id AND c.received_amount IS NULL) AS next_pay_date FROM bonds b";

pub fn row_to_bond(row: &SqliteRow) -> Result<Bond, StoreError> {
    let maturity_date: String = row.try_get("maturity_date")?;
    stored_date("maturity_date", &maturity_date)?;
    let received_at: Option<String> = row.try_get("received_at")?;
    let status = if bond_active(received_at.as_deref()) {
        BondStatus::Active
    } else {
        BondStatus::Matured
    };
    Ok(Bond {
        id: row.try_get("id")?,
        label: row.try_get("label")?,
        issue_no: row.try_get("issue_no")?,
        principal: row.try_get("principal")?,
        maturity_date,
        received_at,
        credited_account_id: row.try_get("credited_account_id")?,
        credited_amount: row.try_get("credited_amount")?,
        note: row.try_get("note")?,
        sort_order: row.try_get("sort_order")?,
        status,
        next_pay_date: row.try_get("next_pay_date")?,
    })
}

/// `principal` is joined from the parent bond so `expected` can be derived.
pub const COUPON_SELECT: &str = "SELECT c.id, c.bond_id, c.pay_date, c.fixing_date, \
     c.annual_rate, c.per_10k, c.received_amount, c.credited_account_id, c.credited_amount, \
     c.note, b.principal \
     FROM bond_coupons c JOIN bonds b ON b.id = c.bond_id";

pub fn row_to_coupon(row: &SqliteRow) -> Result<BondCoupon, StoreError> {
    let annual_rate: Option<f64> = row.try_get("annual_rate")?;
    let per_10k: Option<f64> = row.try_get("per_10k")?;
    let received_amount: Option<f64> = row.try_get("received_amount")?;
    let principal: f64 = row.try_get("principal")?;
    let expected = coupon_expected(per_10k, principal);
    Ok(BondCoupon {
        id: row.try_get("id")?,
        bond_id: row.try_get("bond_id")?,
        pay_date: row.try_get("pay_date")?,
        fixing_date: row.try_get("fixing_date")?,
        annual_rate,
        per_10k,
        received_amount,
        credited_account_id: row.try_get("credited_account_id")?,
        credited_amount: row.try_get("credited_amount")?,
        note: row.try_get("note")?,
        status: coupon_status(received_amount, annual_rate, per_10k),
        expected,
        variance: coupon_variance(received_amount, expected),
    })
}

/// `matured`: Some(false) lists only bonds still on the books
/// (`received_at IS NULL`), Some(true) only 收訖'd ones — the receipt rule,
/// not the maturity date.
pub async fn list(
    pool: &SqlitePool,
    matured: Option<bool>,
    descending: bool,
) -> Result<Vec<Bond>, StoreError> {
    let mut sql = BOND_SELECT.to_string();
    if let Some(matured) = matured {
        sql.push_str(if matured {
            " WHERE b.received_at IS NOT NULL"
        } else {
            " WHERE b.received_at IS NULL"
        });
    }
    sql.push_str(if descending {
        " ORDER BY b.maturity_date DESC, b.sort_order DESC, b.id DESC"
    } else {
        " ORDER BY b.maturity_date ASC, b.sort_order ASC, b.id ASC"
    });

    sqlx::query(sqlx::AssertSqlSafe(sql))
        .fetch_all(pool)
        .await?
        .iter()
        .map(row_to_bond)
        .collect::<Result<Vec<_>, _>>()
}

pub async fn next_sort_order(pool: &SqlitePool) -> Result<i64, StoreError> {
    Ok(
        sqlx::query_scalar("SELECT COALESCE(MAX(sort_order), 0) + 1 FROM bonds")
            .fetch_one(pool)
            .await?,
    )
}

pub async fn insert_bond(
    pool: &SqlitePool,
    bond: &ValidatedBond,
    sort_order: i64,
    body: &NewBond,
) -> Result<i64, StoreError> {
    let now = now_timestamp();
    // A bond entered already past maturity is recorded as received — its
    // principal already came back. 收訖 only applies to live bonds.
    let received_at =
        (bond.maturity_date <= today().to_string()).then(|| bond.maturity_date.clone());
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO bonds (label, issue_no, principal, maturity_date, received_at, note, \
         sort_order, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(&bond.label)
    .bind(bond.issue_no.as_deref())
    .bind(bond.principal)
    .bind(&bond.maturity_date)
    .bind(&received_at)
    .bind(body.note.as_deref())
    .bind(sort_order)
    .bind(&now)
    .bind(&now)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

pub async fn insert_coupon(
    pool: &SqlitePool,
    coupon: &ValidatedCoupon,
    body: &NewBondCoupon,
) -> Result<i64, StoreError> {
    let now = now_timestamp();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO bond_coupons (bond_id, pay_date, fixing_date, annual_rate, per_10k, \
         received_amount, note, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(body.bond_id)
    .bind(&coupon.pay_date)
    .bind(coupon.fixing_date.as_deref())
    .bind(coupon.annual_rate)
    .bind(coupon.per_10k)
    .bind(coupon.received_amount)
    .bind(body.note.as_deref())
    .bind(&now)
    .bind(&now)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

pub async fn update_bond(
    pool: &SqlitePool,
    id: i64,
    validated: &ValidatedBond,
    note: &Option<String>,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE bonds SET label = ?, issue_no = ?, principal = ?, maturity_date = ?, \
         note = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&validated.label)
    .bind(validated.issue_no.as_deref())
    .bind(validated.principal)
    .bind(&validated.maturity_date)
    .bind(note)
    .bind(now_timestamp())
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn mark_received(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
    received_at: &str,
    credit: Option<Credit>,
    now: &str,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE bonds SET received_at = ?, credited_account_id = ?, credited_amount = ?, \
         updated_at = ? WHERE id = ?",
    )
    .bind(received_at)
    .bind(credit.map(|c| c.account_id))
    .bind(credit.map(|c| c.amount))
    .bind(now)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The stored principal credit of a bond, inside the caller's transaction.
pub async fn bond_credit(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
) -> Result<Option<Credit>, StoreError> {
    let row = sqlx::query("SELECT credited_account_id, credited_amount FROM bonds WHERE id = ?")
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or_else(|| StoreError::NotFound(format!("bond {id} not found")))?;
    let account_id: Option<i64> = row.try_get("credited_account_id")?;
    let amount: Option<f64> = row.try_get("credited_amount")?;
    Ok(match (account_id, amount) {
        (Some(account_id), Some(amount)) => Some(Credit { account_id, amount }),
        _ => None,
    })
}

/// Every child coupon's id with its stored receipt credit, ordered by id,
/// inside the caller's transaction — the bond delete loops them for
/// reversal and Candidate retirement.
pub async fn coupon_credits_for_bond(
    conn: &mut sqlx::SqliteConnection,
    bond_id: i64,
) -> Result<Vec<(i64, Option<Credit>)>, StoreError> {
    let rows = sqlx::query(
        "SELECT id, credited_account_id, credited_amount FROM bond_coupons \
         WHERE bond_id = ? ORDER BY id",
    )
    .bind(bond_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut coupons = Vec::with_capacity(rows.len());
    for row in &rows {
        let account_id: Option<i64> = row.try_get("credited_account_id")?;
        let amount: Option<f64> = row.try_get("credited_amount")?;
        let credit = match (account_id, amount) {
            (Some(account_id), Some(amount)) => Some(Credit { account_id, amount }),
            _ => None,
        };
        coupons.push((row.try_get("id")?, credit));
    }
    Ok(coupons)
}

/// Deleting a bond removes its coupons: nothing outside the bond references
/// them. Returns the bond rows deleted, so the caller can tell "not found"
/// apart from success. Inside the caller's transaction.
pub async fn delete_with_coupons(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
) -> Result<u64, StoreError> {
    sqlx::query("DELETE FROM bond_coupons WHERE bond_id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(sqlx::query("DELETE FROM bonds WHERE id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await?
        .rows_affected())
}

pub async fn update_coupon(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
    bond_id: i64,
    validated: &ValidatedCoupon,
    note: &Option<String>,
    now: &str,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE bond_coupons SET bond_id = ?, pay_date = ?, fixing_date = ?, annual_rate = ?, \
         per_10k = ?, received_amount = ?, note = ?, updated_at = ? WHERE id = ?",
    )
    .bind(bond_id)
    .bind(&validated.pay_date)
    .bind(validated.fixing_date.as_deref())
    .bind(validated.annual_rate)
    .bind(validated.per_10k)
    .bind(validated.received_amount)
    .bind(note)
    .bind(now)
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The stored receipt credit of a coupon, inside the caller's transaction.
pub async fn coupon_credit(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
) -> Result<Option<Credit>, StoreError> {
    let row =
        sqlx::query("SELECT credited_account_id, credited_amount FROM bond_coupons WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or_else(|| StoreError::NotFound(format!("coupon {id} not found")))?;
    let account_id: Option<i64> = row.try_get("credited_account_id")?;
    let amount: Option<f64> = row.try_get("credited_amount")?;
    Ok(match (account_id, amount) {
        (Some(account_id), Some(amount)) => Some(Credit { account_id, amount }),
        _ => None,
    })
}

/// Write (or clear) a coupon's recorded credit, inside the caller's
/// transaction.
pub async fn set_coupon_credit(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
    credit: Option<Credit>,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE bond_coupons SET credited_account_id = ?, credited_amount = ? WHERE id = ?",
    )
    .bind(credit.map(|c| c.account_id))
    .bind(credit.map(|c| c.amount))
    .bind(id)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The bond's label, inside the caller's transaction (the coupon receipt's
/// month item carries it).
pub async fn bond_label(conn: &mut sqlx::SqliteConnection, id: i64) -> Result<String, StoreError> {
    Ok(sqlx::query_scalar("SELECT label FROM bonds WHERE id = ?")
        .bind(id)
        .fetch_one(&mut *conn)
        .await?)
}

/// Rows deleted, inside the caller's transaction.
pub async fn delete_coupon(conn: &mut sqlx::SqliteConnection, id: i64) -> Result<u64, StoreError> {
    Ok(sqlx::query("DELETE FROM bond_coupons WHERE id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await?
        .rows_affected())
}

pub async fn load_bond(pool: &SqlitePool, id: i64) -> Result<Bond, StoreError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!("{BOND_SELECT} WHERE b.id = ?")))
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| StoreError::NotFound(format!("bond {id} not found")))?;
    row_to_bond(&row)
}

pub async fn load_all_bonds(pool: &SqlitePool) -> Result<Vec<Bond>, StoreError> {
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "{BOND_SELECT} ORDER BY b.sort_order, b.id"
    )))
    .fetch_all(pool)
    .await?;
    rows.iter().map(row_to_bond).collect::<Result<Vec<_>, _>>()
}

pub async fn load_bond_coupons(
    pool: &SqlitePool,
    bond_id: i64,
) -> Result<Vec<BondCoupon>, StoreError> {
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "{COUPON_SELECT} WHERE c.bond_id = ? ORDER BY c.pay_date, c.id"
    )))
    .bind(bond_id)
    .fetch_all(pool)
    .await?;
    rows.iter()
        .map(row_to_coupon)
        .collect::<Result<Vec<_>, _>>()
}

pub async fn list_coupons(
    pool: &SqlitePool,
    bond_id: Option<i64>,
) -> Result<Vec<BondCoupon>, StoreError> {
    let mut sql = COUPON_SELECT.to_string();
    if bond_id.is_some() {
        sql.push_str(" WHERE c.bond_id = ?");
    }
    sql.push_str(" ORDER BY c.pay_date, c.id");
    let mut statement = sqlx::query(sqlx::AssertSqlSafe(sql));
    if let Some(bond_id) = bond_id {
        statement = statement.bind(bond_id);
    }
    statement
        .fetch_all(pool)
        .await?
        .iter()
        .map(row_to_coupon)
        .collect::<Result<Vec<_>, _>>()
}

pub async fn load_coupon(pool: &SqlitePool, id: i64) -> Result<BondCoupon, StoreError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "{COUPON_SELECT} WHERE c.id = ?"
    )))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| StoreError::NotFound(format!("coupon {id} not found")))?;
    row_to_coupon(&row)
}

fn row_to_suggestion_bond(row: &SqliteRow) -> Result<SuggestionBond, StoreError> {
    let maturity_date: String = row.try_get("maturity_date")?;
    Ok(SuggestionBond {
        id: row.try_get("id")?,
        maturity_date: stored_date("maturity_date", &maturity_date)?,
        principal: row.try_get("principal")?,
        credited_amount: row.try_get("credited_amount")?,
        label: row.try_get("label")?,
    })
}

/// Bonds maturing in `range` (`[first, next)`), or all of them when `None`
/// — the `bond-end:<id>` suggestion source. `credited_amount` carries the
/// 收訖 figure once banked.
pub async fn bond_end_events(
    pool: &SqlitePool,
    range: Option<(String, String)>,
) -> Result<Vec<SuggestionBond>, StoreError> {
    let mut sql =
        "SELECT id, label, principal, maturity_date, credited_amount FROM bonds".to_string();
    if range.is_some() {
        sql.push_str(" WHERE maturity_date >= ? AND maturity_date < ?");
    }
    let mut query = sqlx::query(sqlx::AssertSqlSafe(sql));
    if let Some((first, next)) = &range {
        query = query.bind(first).bind(next);
    }
    let rows = query.fetch_all(pool).await?;
    rows.iter().map(row_to_suggestion_bond).collect()
}

/// One bond as its bond-end event, inside the caller's transaction — the
/// 收訖 write rebuilds its Candidate from the stored row.
pub async fn bond_end_event(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
) -> Result<Option<SuggestionBond>, StoreError> {
    let row = sqlx::query(
        "SELECT id, label, principal, maturity_date, credited_amount FROM bonds WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?;
    row.as_ref().map(row_to_suggestion_bond).transpose()
}

const COUPON_RECEIPT_SELECT: &str = "SELECT c.id, c.pay_date, c.received_amount, c.per_10k, \
     b.principal, b.label FROM bond_coupons c JOIN bonds b ON b.id = c.bond_id";

fn row_to_coupon_receipt(row: &SqliteRow) -> Result<SuggestionReceipt, StoreError> {
    let received_amount: Option<f64> = row.try_get("received_amount")?;
    let per_10k: Option<f64> = row.try_get("per_10k")?;
    let principal: f64 = row.try_get("principal")?;
    let pay_date: String = row.try_get("pay_date")?;
    Ok(SuggestionReceipt {
        id: row.try_get("id")?,
        pay_date: stored_date("pay_date", &pay_date)?,
        amount: received_amount.or(coupon_expected(per_10k, principal)),
        label: row.try_get("label")?,
        received: received_amount.is_some(),
    })
}

/// Bond coupons paid in `range`, or all of them when `None` — received ones
/// carry their amount, pending ones the expected figure (None while 待定).
pub async fn suggestion_receipts(
    pool: &SqlitePool,
    range: Option<(String, String)>,
) -> Result<Vec<SuggestionReceipt>, StoreError> {
    let mut sql = COUPON_RECEIPT_SELECT.to_string();
    if range.is_some() {
        sql.push_str(" WHERE c.pay_date >= ? AND c.pay_date < ?");
    }
    let mut query = sqlx::query(sqlx::AssertSqlSafe(sql));
    if let Some((first, next)) = &range {
        query = query.bind(first).bind(next);
    }
    let rows = query.fetch_all(pool).await?;
    rows.iter().map(row_to_coupon_receipt).collect()
}

/// One coupon as its suggestion event, inside the caller's transaction — the
/// 收訖 write rebuilds its Candidate from the stored row.
pub async fn coupon_event(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
) -> Result<Option<SuggestionReceipt>, StoreError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "{COUPON_RECEIPT_SELECT} WHERE c.id = ?"
    )))
    .bind(id)
    .fetch_optional(&mut *conn)
    .await?;
    row.as_ref().map(row_to_coupon_receipt).transpose()
}

/// Bonds reduced to what the year review needs: principal, maturity, the
/// coupon schedule's first pay year (the purchase proxy), and each received
/// coupon's (pay year, amount).
pub async fn year_facts(pool: &SqlitePool) -> Result<Vec<BondYearFacts>, StoreError> {
    let rows = sqlx::query(
        "SELECT b.id, b.principal, b.maturity_date, c.pay_date, c.received_amount \
         FROM bonds b LEFT JOIN bond_coupons c ON c.bond_id = b.id \
         ORDER BY b.sort_order, b.id, c.pay_date",
    )
    .fetch_all(pool)
    .await?;

    let mut facts: Vec<BondYearFacts> = Vec::new();
    let mut last_id: Option<i64> = None;
    for row in &rows {
        let id: i64 = row.try_get("id")?;
        if last_id != Some(id) {
            let maturity_date: String = row.try_get("maturity_date")?;
            facts.push(BondYearFacts {
                principal: row.try_get("principal")?,
                first_coupon_year: None,
                maturity_date: stored_date("maturity_date", &maturity_date)?,
                received: Vec::new(),
            });
            last_id = Some(id);
        }
        let pay_date: Option<String> = row.try_get("pay_date")?;
        let Some(pay_date) = pay_date else { continue };
        let parsed = stored_date("pay_date", &pay_date)?;
        let fact = facts.last_mut().expect("just pushed");
        let year = chrono::Datelike::year(&parsed);
        fact.first_coupon_year = Some(fact.first_coupon_year.map_or(year, |first| first.min(year)));
        if let Some(amount) = row.try_get::<Option<f64>, _>("received_amount")? {
            fact.received.push((year, amount));
        }
    }
    Ok(facts)
}
