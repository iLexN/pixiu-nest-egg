use sqlx::Row;
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteRow;

use crate::models::{Market, Stock};
use crate::store::StoreError;

pub const STOCK_COLUMNS: &str = "id, market, code, ticker, exchange, sector, manual_price, \
     price_updated_at, pe, eps, high52, low52, note, is_active, sort_order";

pub fn row_to_stock(row: &SqliteRow) -> Result<Stock, StoreError> {
    let market: String = row.try_get("market")?;
    Ok(Stock {
        id: row.try_get("id")?,
        market: Market::parse(&market)
            .ok_or_else(|| StoreError::Corrupt(format!("stored market {market} is not valid")))?,
        code: row.try_get("code")?,
        ticker: row.try_get("ticker")?,
        exchange: row.try_get("exchange")?,
        sector: row.try_get("sector")?,
        manual_price: row.try_get("manual_price")?,
        price_updated_at: row.try_get("price_updated_at")?,
        pe: row.try_get("pe")?,
        eps: row.try_get("eps")?,
        high52: row.try_get("high52")?,
        low52: row.try_get("low52")?,
        note: row.try_get("note")?,
        is_active: row.try_get::<i64, _>("is_active")? != 0,
        sort_order: row.try_get("sort_order")?,
    })
}

pub async fn load_stocks(
    pool: &SqlitePool,
    market: Option<Market>,
) -> Result<Vec<Stock>, StoreError> {
    let sql = format!(
        "SELECT {STOCK_COLUMNS} FROM stocks {} ORDER BY market, sort_order, code",
        if market.is_some() {
            "WHERE market = ?"
        } else {
            ""
        }
    );
    let mut statement = sqlx::query(sqlx::AssertSqlSafe(sql));
    if let Some(market) = market {
        statement = statement.bind(market.as_str());
    }
    statement
        .fetch_all(pool)
        .await?
        .iter()
        .map(row_to_stock)
        .collect()
}

pub async fn load_one(pool: &SqlitePool, id: i64) -> Result<Stock, StoreError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {STOCK_COLUMNS} FROM stocks WHERE id = ?"
    )))
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| StoreError::NotFound(format!("stock {id} not found")))?;
    row_to_stock(&row)
}

pub async fn find_by_code(
    pool: &SqlitePool,
    market: Market,
    code: &str,
) -> Result<Option<Stock>, StoreError> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT {STOCK_COLUMNS} FROM stocks WHERE market = ? AND code = ?"
    )))
    .bind(market.as_str())
    .bind(code)
    .fetch_optional(pool)
    .await?;
    row.as_ref().map(row_to_stock).transpose()
}

pub async fn next_sort_order(pool: &SqlitePool, market: Market) -> Result<i64, StoreError> {
    Ok(
        sqlx::query_scalar("SELECT COALESCE(MAX(sort_order), 0) + 1 FROM stocks WHERE market = ?")
            .bind(market.as_str())
            .fetch_one(pool)
            .await?,
    )
}

/// The writable `stocks` columns shared by `insert_stock` and `update_stock`;
/// `market`/`sort_order`/`is_active`/`id` stay regular args since each
/// signature needs a different subset.
#[derive(Debug)]
pub struct StockFields<'a> {
    pub code: &'a str,
    pub ticker: Option<&'a str>,
    pub exchange: Option<&'a str>,
    pub sector: Option<&'a str>,
    pub manual_price: Option<f64>,
    pub price_updated_at: Option<&'a str>,
    pub pe: Option<f64>,
    pub eps: Option<f64>,
    pub high52: Option<f64>,
    pub low52: Option<f64>,
    pub note: Option<&'a str>,
}

pub async fn insert_stock(
    pool: &SqlitePool,
    market: Market,
    sort_order: i64,
    fields: &StockFields<'_>,
) -> Result<i64, StoreError> {
    let id: i64 = sqlx::query_scalar(
        "INSERT INTO stocks (market, code, ticker, exchange, sector, manual_price, \
         price_updated_at, pe, eps, high52, low52, note, is_active, sort_order) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1, ?) RETURNING id",
    )
    .bind(market.as_str())
    .bind(fields.code)
    .bind(fields.ticker)
    .bind(fields.exchange)
    .bind(fields.sector)
    .bind(fields.manual_price)
    .bind(fields.price_updated_at)
    .bind(fields.pe)
    .bind(fields.eps)
    .bind(fields.high52)
    .bind(fields.low52)
    .bind(fields.note)
    .bind(sort_order)
    .fetch_one(pool)
    .await?;
    Ok(id)
}

/// Persist a market's full ordering in one transaction: `stock_ids[i]` gets
/// `sort_order = i + 1`. The route validates the id set; this owns the write.
pub async fn reorder(
    pool: &SqlitePool,
    market: Market,
    stock_ids: &[i64],
) -> Result<(), StoreError> {
    let mut tx = pool.begin().await?;
    for (index, stock_id) in stock_ids.iter().enumerate() {
        set_sort_order(
            &mut tx,
            i64::try_from(index + 1).expect("index fits i64"),
            *stock_id,
            market,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn set_sort_order(
    conn: &mut sqlx::SqliteConnection,
    sort_order: i64,
    stock_id: i64,
    market: Market,
) -> Result<(), StoreError> {
    sqlx::query("UPDATE stocks SET sort_order = ? WHERE id = ? AND market = ?")
        .bind(sort_order)
        .bind(stock_id)
        .bind(market.as_str())
        .execute(&mut *conn)
        .await?;
    Ok(())
}

pub async fn update_stock(
    pool: &SqlitePool,
    id: i64,
    is_active: i64,
    fields: &StockFields<'_>,
) -> Result<(), StoreError> {
    sqlx::query(
        "UPDATE stocks SET code = ?, ticker = ?, exchange = ?, sector = ?, manual_price = ?, \
         price_updated_at = ?, pe = ?, eps = ?, high52 = ?, low52 = ?, note = ?, is_active = ? \
         WHERE id = ?",
    )
    .bind(fields.code)
    .bind(fields.ticker)
    .bind(fields.exchange)
    .bind(fields.sector)
    .bind(fields.manual_price)
    .bind(fields.price_updated_at)
    .bind(fields.pe)
    .bind(fields.eps)
    .bind(fields.high52)
    .bind(fields.low52)
    .bind(fields.note)
    .bind(is_active)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn set_price(
    conn: &mut sqlx::SqliteConnection,
    price: f64,
    now: &str,
    id: i64,
) -> Result<(), StoreError> {
    sqlx::query("UPDATE stocks SET manual_price = ?, price_updated_at = ? WHERE id = ?")
        .bind(price)
        .bind(now)
        .bind(id)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

pub async fn count_trades(pool: &SqlitePool, stock_id: i64) -> Result<i64, StoreError> {
    Ok(
        sqlx::query_scalar("SELECT COUNT(*) FROM trades WHERE stock_id = ?")
            .bind(stock_id)
            .fetch_one(pool)
            .await?,
    )
}

pub async fn count_dividends(pool: &SqlitePool, stock_id: i64) -> Result<i64, StoreError> {
    Ok(
        sqlx::query_scalar("SELECT COUNT(*) FROM dividends WHERE stock_id = ?")
            .bind(stock_id)
            .fetch_one(pool)
            .await?,
    )
}

pub async fn delete_stock(pool: &SqlitePool, id: i64) -> Result<(), StoreError> {
    sqlx::query("DELETE FROM stocks WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn manual_price(pool: &SqlitePool, id: i64) -> Result<Option<f64>, StoreError> {
    Ok(
        sqlx::query_scalar("SELECT manual_price FROM stocks WHERE id = ?")
            .bind(id)
            .fetch_one(pool)
            .await?,
    )
}
