use sqlx::Row;
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteRow;

use crate::calc::{
    DividendFacts, SuggestionReceipt, TradeFacts, ValidatedDividend, dividend_amount,
    dividend_variance, yield_on_cost, yield_on_price,
};
use crate::models::{Dividend, DividendStatus, Market, TradeType};
use crate::store::{
    Credit, ReceivedFilter, SortOrder, StoreError, now_timestamp, query_builder, static_sql,
    stored_date,
};

pub const DIVIDEND_SELECT: &str = "SELECT d.id, d.stock_id, s.market, s.code, d.pay_date, \
     d.per_share, d.shares_held, d.buy_cost, d.estimated_amount, d.received_amount, \
     d.received_price, d.withholding_tax, d.credited_account_id, d.credited_amount, d.note \
     FROM dividends d JOIN stocks s ON s.id = d.stock_id";

pub fn row_to_dividend(row: &SqliteRow) -> Result<Dividend, StoreError> {
    let market: String = row.try_get("market")?;
    let shares_held: Option<f64> = row.try_get("shares_held")?;
    let buy_cost: Option<f64> = row.try_get("buy_cost")?;
    let estimated_amount: Option<f64> = row.try_get("estimated_amount")?;
    let received_amount: Option<f64> = row.try_get("received_amount")?;
    let received_price: Option<f64> = row.try_get("received_price")?;
    let withholding_tax: Option<f64> = row.try_get("withholding_tax")?;
    let amount = dividend_amount(received_amount, estimated_amount);
    let gross_amount = match (received_amount, withholding_tax) {
        (Some(received), Some(tax)) => Some(received + tax),
        _ => None,
    };
    Ok(Dividend {
        id: row.try_get("id")?,
        stock_id: row.try_get("stock_id")?,
        market: Market::parse(&market)
            .ok_or_else(|| StoreError::Corrupt(format!("stored market {market} is not valid")))?,
        code: row.try_get("code")?,
        pay_date: row.try_get("pay_date")?,
        per_share: row.try_get("per_share")?,
        shares_held,
        buy_cost,
        estimated_amount,
        received_amount,
        received_price,
        withholding_tax,
        gross_amount,
        credited_account_id: row.try_get("credited_account_id")?,
        credited_amount: row.try_get("credited_amount")?,
        note: row.try_get("note")?,
        status: if received_amount.is_some() {
            DividendStatus::Received
        } else {
            DividendStatus::Pending
        },
        amount,
        yield_on_cost: yield_on_cost(amount, buy_cost),
        yield_on_price: yield_on_price(amount, received_price, shares_held),
        variance: dividend_variance(received_amount, estimated_amount),
    })
}

/// A loaded dividend reduced to the facts the summary rollup needs; a stored
/// `pay_date` that will not parse is `Corrupt`.
pub fn facts_of(dividend: &Dividend) -> Result<DividendFacts<'_>, StoreError> {
    Ok(DividendFacts {
        code: &dividend.code,
        pay_date: stored_date("pay_date", &dividend.pay_date)?,
        received_amount: dividend.received_amount,
    })
}

/// `received`: `Unreceived` lists only pending rows, `Received` only received.
pub async fn list(
    pool: &SqlitePool,
    market: Option<Market>,
    stock_id: Option<i64>,
    received: Option<ReceivedFilter>,
    year: Option<i32>,
    order: SortOrder,
) -> Result<Vec<Dividend>, StoreError> {
    let mut qb = query_builder(&[DIVIDEND_SELECT]);
    let mut glue = " WHERE ";
    if let Some(market) = market {
        qb.push(glue).push("s.market = ").push_bind(market.as_str());
        glue = " AND ";
    }
    if let Some(stock_id) = stock_id {
        qb.push(glue).push("d.stock_id = ").push_bind(stock_id);
        glue = " AND ";
    }
    if let Some(received) = received {
        qb.push(glue);
        glue = " AND ";
        if received == ReceivedFilter::Received {
            qb.push("d.received_amount IS NOT NULL");
        } else {
            qb.push("d.received_amount IS NULL");
        }
    }
    if let Some(year) = year {
        qb.push(glue)
            .push("d.pay_date >= ")
            .push_bind(format!("{year:04}-01-01"))
            .push(" AND d.pay_date <= ")
            .push_bind(format!("{year:04}-12-31"));
    }
    qb.push(match order {
        SortOrder::Desc => " ORDER BY d.pay_date DESC, d.id DESC",
        SortOrder::Asc => " ORDER BY d.pay_date ASC, d.id ASC",
    });

    qb.build()
        .fetch_all(pool)
        .await?
        .iter()
        .map(row_to_dividend)
        .collect::<Result<Vec<_>, _>>()
}

/// The summary list: every dividend, optionally restricted to one market.
pub async fn list_for_market(
    pool: &SqlitePool,
    market: Option<Market>,
) -> Result<Vec<Dividend>, StoreError> {
    let mut qb = query_builder(&[DIVIDEND_SELECT]);
    if let Some(market) = market {
        qb.push(" WHERE s.market = ").push_bind(market.as_str());
    }
    qb.push(" ORDER BY d.pay_date ASC, d.id ASC");
    qb.build()
        .fetch_all(pool)
        .await?
        .iter()
        .map(row_to_dividend)
        .collect::<Result<Vec<_>, _>>()
}

/// The stock's trades reduced to what the snapshot derivation needs.
pub async fn dated_trade_facts(
    pool: &SqlitePool,
    stock_id: i64,
) -> Result<Vec<(chrono::NaiveDate, TradeFacts)>, StoreError> {
    let rows = sqlx::query(
        "SELECT trade_type, trade_date, shares, total FROM trades \
         WHERE stock_id = ? ORDER BY trade_date, id",
    )
    .bind(stock_id)
    .fetch_all(pool)
    .await?;
    let mut facts = Vec::with_capacity(rows.len());
    for row in &rows {
        let trade_type: String = row.try_get("trade_type")?;
        let trade_date: String = row.try_get("trade_date")?;
        let parsed = stored_date("trade_date", &trade_date)?;
        facts.push((
            parsed,
            TradeFacts {
                trade_type: TradeType::parse(&trade_type).ok_or_else(|| {
                    StoreError::Corrupt(format!("stored trade type {trade_type} is not valid"))
                })?,
                shares: row.try_get("shares")?,
                total: row.try_get("total")?,
            },
        ));
    }
    Ok(facts)
}

pub async fn insert_dividend(
    pool: &SqlitePool,
    stock_id: i64,
    dividend: &ValidatedDividend,
    note: Option<&str>,
) -> Result<i64, StoreError> {
    let now = now_timestamp();
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO dividends (stock_id, pay_date, per_share, shares_held, buy_cost, \
         estimated_amount, received_amount, received_price, note, \
         created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(stock_id)
    .bind(&dividend.pay_date)
    .bind(dividend.per_share)
    .bind(dividend.shares_held)
    .bind(dividend.buy_cost)
    .bind(dividend.estimated_amount)
    .bind(dividend.received_amount)
    .bind(dividend.received_price)
    .bind(note)
    .bind(&now)
    .bind(&now)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// `expected_received` is the `received_amount` the caller based its
/// credit/reversal decision on, matched with the NULL-safe `IS` — a row whose
/// receipt changed since matches nothing, so the caller's zero-rows conflict
/// rolls back the wrong cash movement in the same transaction. Returns the
/// rows updated.
pub async fn update_dividend(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
    stock_id: i64,
    validated: &ValidatedDividend,
    note: Option<String>,
    now: &str,
    expected_received: Option<f64>,
) -> Result<u64, StoreError> {
    Ok(sqlx::query(
        "UPDATE dividends SET stock_id = ?, pay_date = ?, per_share = ?, shares_held = ?, \
         buy_cost = ?, estimated_amount = ?, received_amount = ?, \
         received_price = ?, withholding_tax = ?, note = ?, updated_at = ? WHERE id = ? \
         AND received_amount IS ?",
    )
    .bind(stock_id)
    .bind(&validated.pay_date)
    .bind(validated.per_share)
    .bind(validated.shares_held)
    .bind(validated.buy_cost)
    .bind(validated.estimated_amount)
    .bind(validated.received_amount)
    .bind(validated.received_price)
    .bind(validated.withholding_tax)
    .bind(note)
    .bind(now)
    .bind(id)
    .bind(expected_received)
    .execute(&mut *conn)
    .await?
    .rows_affected())
}

/// The stored receipt credit of a dividend, inside the caller's transaction.
pub async fn credit(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
) -> Result<Option<Credit>, StoreError> {
    let row =
        sqlx::query("SELECT credited_account_id, credited_amount FROM dividends WHERE id = ?")
            .bind(id)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or_else(|| StoreError::NotFound(format!("dividend {id} not found")))?;
    let account_id: Option<i64> = row.try_get("credited_account_id")?;
    let amount: Option<f64> = row.try_get("credited_amount")?;
    Ok(match (account_id, amount) {
        (Some(account_id), Some(amount)) => Some(Credit { account_id, amount }),
        _ => None,
    })
}

/// Write (or clear) a dividend's recorded credit, inside the caller's
/// transaction.
pub async fn set_credit(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
    credit: Option<Credit>,
) -> Result<(), StoreError> {
    sqlx::query("UPDATE dividends SET credited_account_id = ?, credited_amount = ? WHERE id = ?")
        .bind(credit.map(|c| c.account_id))
        .bind(credit.map(|c| c.amount))
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Rows deleted, inside the caller's transaction.
pub async fn delete_dividend(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
) -> Result<u64, StoreError> {
    Ok(sqlx::query("DELETE FROM dividends WHERE id = ?")
        .bind(id)
        .execute(&mut *conn)
        .await?
        .rows_affected())
}

pub async fn load_one(pool: &SqlitePool, id: i64) -> Result<Dividend, StoreError> {
    let row = sqlx::query(static_sql(&[DIVIDEND_SELECT, " WHERE d.id = ?"]))
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| StoreError::NotFound(format!("dividend {id} not found")))?;
    row_to_dividend(&row)
}

/// Σ received amount per stock over one market (累計派息 counts only received
/// amounts; pending estimates are excluded).
pub async fn received_totals(
    pool: &SqlitePool,
    market: Market,
) -> Result<std::collections::HashMap<i64, f64>, StoreError> {
    let rows = sqlx::query(
        "SELECT d.stock_id, SUM(d.received_amount) AS received FROM dividends d \
         JOIN stocks s ON s.id = d.stock_id WHERE s.market = ? \
         AND d.received_amount IS NOT NULL GROUP BY d.stock_id",
    )
    .bind(market.as_str())
    .fetch_all(pool)
    .await?;
    let mut dividends: std::collections::HashMap<i64, f64> =
        std::collections::HashMap::with_capacity(rows.len());
    for row in &rows {
        dividends.insert(row.try_get("stock_id")?, row.try_get("received")?);
    }
    Ok(dividends)
}

/// Only received amounts count toward a year's 派息; pending estimates are
/// filtered out here so the rollup sees nothing but real payouts.
pub async fn market_dividend_facts(
    pool: &SqlitePool,
    market: Market,
) -> Result<Vec<DividendFacts<'static>>, StoreError> {
    let rows = sqlx::query(
        "SELECT d.pay_date, d.received_amount FROM dividends d \
         JOIN stocks s ON s.id = d.stock_id WHERE s.market = ? \
         AND d.received_amount IS NOT NULL",
    )
    .bind(market.as_str())
    .fetch_all(pool)
    .await?;

    let mut facts = Vec::with_capacity(rows.len());
    for row in &rows {
        let pay_date: String = row.try_get("pay_date")?;
        let parsed = stored_date("pay_date", &pay_date)?;
        facts.push(DividendFacts {
            code: "",
            pay_date: parsed,
            received_amount: row.try_get("received_amount")?,
        });
    }
    Ok(facts)
}

const DIVIDEND_RECEIPT_SELECT: &str = "SELECT d.id, d.pay_date, d.received_amount, \
     d.estimated_amount, s.code FROM dividends d JOIN stocks s ON s.id = d.stock_id \
     WHERE s.market = 'HK'";

fn row_to_dividend_receipt(row: &SqliteRow) -> Result<SuggestionReceipt, StoreError> {
    let received_amount: Option<f64> = row.try_get("received_amount")?;
    let estimated_amount: Option<f64> = row.try_get("estimated_amount")?;
    let pay_date: String = row.try_get("pay_date")?;
    Ok(SuggestionReceipt {
        id: row.try_get("id")?,
        pay_date: stored_date("date", &pay_date)?,
        amount: received_amount.or(estimated_amount),
        label: row.try_get("code")?,
        received: received_amount.is_some(),
    })
}

/// Received HK dividends paid in `range`, or all of them when `None`.
pub async fn suggestion_receipts(
    pool: &SqlitePool,
    range: Option<(String, String)>,
) -> Result<Vec<SuggestionReceipt>, StoreError> {
    let mut qb = query_builder(&[DIVIDEND_RECEIPT_SELECT]);
    if let Some((first, next)) = &range {
        qb.push(" AND d.pay_date >= ")
            .push_bind(first)
            .push(" AND d.pay_date < ")
            .push_bind(next);
    }
    let rows = qb.build().fetch_all(pool).await?;
    rows.iter().map(row_to_dividend_receipt).collect()
}

/// One dividend as its suggestion event, inside the caller's transaction —
/// HK only, as the range query already is: a US dividend settles inside
/// IBKR and records no month item, so it loads `None`.
pub async fn suggestion_receipt(
    conn: &mut sqlx::SqliteConnection,
    id: i64,
) -> Result<Option<SuggestionReceipt>, StoreError> {
    let row = sqlx::query(static_sql(&[DIVIDEND_RECEIPT_SELECT, " AND d.id = ?"]))
        .bind(id)
        .fetch_optional(&mut *conn)
        .await?;
    row.as_ref().map(row_to_dividend_receipt).transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc::{DividendInput, validate_dividend};
    use crate::db::connect_memory;
    use crate::test_support::seed_stock;

    const NOW: &str = "2026-12-22T00:00:00+08:00";

    /// The row update is optimistic on the receipt the caller saw: a stale
    /// basis matches no row, the current one updates.
    #[tokio::test]
    async fn update_dividend_matches_only_the_expected_receipt() {
        let pool = connect_memory().await.expect("memory db");
        let stock_id = seed_stock(&pool, "HK", "0005").await;
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO dividends (stock_id, pay_date, created_at, updated_at) \
             VALUES (?, '2026-12-15', '2026-01-01T00:00:00', '2026-01-01T00:00:00') RETURNING id",
        )
        .bind(stock_id)
        .fetch_one(&pool)
        .await
        .expect("insert dividend");
        let validated = validate_dividend(&DividendInput {
            pay_date: "2026-12-15",
            per_share: None,
            shares_held: None,
            buy_cost: None,
            estimated_amount: None,
            received_amount: Some(1000.0),
            received_price: None,
            withholding_tax: None,
            gross_amount: None,
        })
        .expect("valid");

        let mut tx = pool.begin().await.expect("tx");
        let stale = update_dividend(&mut tx, id, stock_id, &validated, None, NOW, Some(500.0))
            .await
            .expect("stale");
        tx.rollback().await.expect("rollback");
        assert_eq!(stale, 0);

        let mut tx = pool.begin().await.expect("tx");
        let current = update_dividend(&mut tx, id, stock_id, &validated, None, NOW, None)
            .await
            .expect("current");
        tx.commit().await.expect("commit");
        assert_eq!(current, 1);
    }
}
