//! Shared test fixtures — the one vocabulary for seeding rows, reading them
//! back, and asserting errors, used by the inline `#[cfg(test)]` modules and
//! by `tests/` through `common`. Compiled always (not `#[cfg(test)]`) so the
//! `tests/` binaries can reach it; `#[doc(hidden)]` marks it a test surface,
//! not app API. Raw `&SqlitePool` SQL only — every helper panics on failure,
//! which is what a fixture should do.

use chrono::{Datelike, NaiveDate};
use sqlx::SqlitePool;

use crate::models::{Currency, MonthSuggestion};
#[cfg(test)]
use crate::service::ServiceError;
#[cfg(test)]
use crate::store::StoreError;
use crate::store::today;

// ── Calendar ────────────────────────────────────────────────────────────────

/// First day of the current month.
pub fn this_month() -> NaiveDate {
    let today = today();
    NaiveDate::from_ymd_opt(today.year(), today.month(), 1).expect("first of the month exists")
}

/// The last day of the calendar month before today, as `YYYY-MM-DD`.
pub fn previous_month_end() -> String {
    let today = today();
    let first =
        NaiveDate::from_ymd_opt(today.year(), today.month(), 1).expect("first of the month exists");
    (first - chrono::Days::new(1)).to_string()
}

/// `YYYY-MM` + n months.
pub fn ym_add(ym: &str, months: i64) -> String {
    let year: i64 = ym[..4].parse().expect("year");
    let month: i64 = ym[5..7].parse().expect("month");
    let total = year * 12 + month - 1 + months;
    format!(
        "{:04}-{:02}",
        total.div_euclid(12),
        total.rem_euclid(12) + 1
    )
}

// ── Cash accounts (活期 / broker) ────────────────────────────────────────────

/// Whether the seeded account is its currency's default 存入活期 target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IsDefault {
    Yes,
    No,
}

impl From<bool> for IsDefault {
    /// `true` maps to `Yes`.
    fn from(default: bool) -> Self {
        if default { Self::Yes } else { Self::No }
    }
}

/// An HKD `bank` cash account seeded straight into SQL; `is_default` marks it
/// the receipt default. `sort_order` follows the existing rows.
pub async fn seed_bank(pool: &SqlitePool, label: &str, amount: f64, is_default: IsDefault) -> i64 {
    let sort: i64 =
        sqlx::query_scalar("SELECT COALESCE(MAX(sort_order), 0) + 1 FROM cash_accounts")
            .fetch_one(pool)
            .await
            .expect("next sort_order");
    sqlx::query_scalar(
        "INSERT INTO cash_accounts (label, currency, role, amount, is_default_receipt, \
         sort_order, updated_at) VALUES (?, 'HKD', 'bank', ?, ?, ?, \
         '2026-01-01T00:00:00') RETURNING id",
    )
    .bind(label)
    .bind(amount)
    .bind(i64::from(is_default == IsDefault::Yes))
    .bind(sort)
    .fetch_one(pool)
    .await
    .expect("insert bank")
}

/// An HKD `card` cash account (negative balance = 欠款) seeded straight into SQL.
pub async fn seed_card(pool: &SqlitePool, label: &str, amount: f64) -> i64 {
    let sort: i64 =
        sqlx::query_scalar("SELECT COALESCE(MAX(sort_order), 0) + 1 FROM cash_accounts")
            .fetch_one(pool)
            .await
            .expect("next sort_order");
    sqlx::query_scalar(
        "INSERT INTO cash_accounts (label, currency, role, amount, is_default_receipt, \
         sort_order, updated_at) VALUES (?, 'HKD', 'card', ?, 0, ?, \
         '2026-01-01T00:00:00') RETURNING id",
    )
    .bind(label)
    .bind(amount)
    .bind(sort)
    .fetch_one(pool)
    .await
    .expect("insert card")
}

/// A cash account's current amount.
pub async fn account_amount(pool: &SqlitePool, id: i64) -> f64 {
    sqlx::query_scalar("SELECT amount FROM cash_accounts WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await
        .expect("account row")
}

/// The migrated IBKR broker account's id for `currency`.
pub async fn broker_id(pool: &SqlitePool, currency: Currency) -> i64 {
    crate::store::cash_accounts::broker(pool, currency)
        .await
        .expect("broker query")
        .expect("broker account")
        .id
}

/// Set the broker cash account for `currency` to `amount` (an IBKR 活期 fixture).
pub async fn set_broker_cash(pool: &SqlitePool, currency: Currency, amount: f64) {
    let id = broker_id(pool, currency).await;
    let mut conn = pool.acquire().await.expect("pool connection");
    crate::store::cash_accounts::set_amount(&mut conn, id, amount, "2026-01-01T00:00:00")
        .await
        .expect("broker account amount");
}

/// The broker cash account's amount for `currency`.
pub async fn broker_cash_amount(pool: &SqlitePool, currency: Currency) -> f64 {
    crate::store::cash_accounts::broker(pool, currency)
        .await
        .expect("broker query")
        .expect("broker account")
        .amount
}

// ── Stocks & trades ─────────────────────────────────────────────────────────

/// A stock row seeded straight into SQL — bypassing the service, so no
/// `market_history` row is recorded.
pub async fn seed_stock(pool: &SqlitePool, market: &str, code: &str) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO stocks (market, code, sort_order) VALUES (?, ?, 1) RETURNING id",
    )
    .bind(market)
    .bind(code)
    .fetch_one(pool)
    .await
    .expect("insert stock")
}

/// A stock row with a manual 現價, seeded straight into SQL.
pub async fn seed_priced_stock(pool: &SqlitePool, market: &str, code: &str, price: f64) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO stocks (market, code, manual_price) VALUES (?, ?, ?) RETURNING id",
    )
    .bind(market)
    .bind(code)
    .bind(price)
    .fetch_one(pool)
    .await
    .expect("insert priced stock")
}

/// An inactive (hidden) stock row seeded straight into SQL.
pub async fn seed_inactive_stock(pool: &SqlitePool, market: &str, code: &str) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO stocks (market, code, is_active, sort_order) \
         VALUES (?, ?, 0, 1) RETURNING id",
    )
    .bind(market)
    .bind(code)
    .fetch_one(pool)
    .await
    .expect("insert inactive stock")
}

/// A stock row with a `ticker` (the Yahoo-lookup field), seeded into SQL.
pub async fn seed_tickered_stock(pool: &SqlitePool, market: &str, code: &str, ticker: &str) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO stocks (market, code, ticker, is_active, sort_order) \
         VALUES (?, ?, ?, 1, 1) RETURNING id",
    )
    .bind(market)
    .bind(code)
    .bind(ticker)
    .fetch_one(pool)
    .await
    .expect("insert tickered stock")
}

/// A US-fee-mode BUY trade seeded straight into SQL on 2026-01-01;
/// `unit_price` derives as `total / shares`.
pub async fn add_buy(pool: &SqlitePool, stock_id: i64, shares: f64, total: f64) {
    sqlx::query(
        "INSERT INTO trades (stock_id, trade_type, trade_date, shares, unit_price, fee, \
         total, input_mode, created_at, updated_at) \
         VALUES (?, 'BUY', '2026-01-01', ?, ?, 0.0, ?, 'US_FEE', 'x', 'x')",
    )
    .bind(stock_id)
    .bind(shares)
    .bind(total / shares)
    .bind(total)
    .execute(pool)
    .await
    .expect("insert trade");
}

/// An HK-total-mode BUY trade on `date`; `unit_price` derives as `total / shares`.
pub async fn add_hk_buy(pool: &SqlitePool, stock_id: i64, date: &str, shares: f64, total: f64) {
    sqlx::query(
        "INSERT INTO trades (stock_id, trade_type, trade_date, shares, unit_price, fee, \
         total, input_mode, created_at, updated_at) \
         VALUES (?, 'BUY', ?, ?, ?, 0.0, ?, 'HK_TOTAL', 'x', 'x')",
    )
    .bind(stock_id)
    .bind(date)
    .bind(shares)
    .bind(total / shares)
    .bind(total)
    .execute(pool)
    .await
    .expect("insert trade");
}

// ── Matured-unreceived instruments (已到期未收) ────────────────────────────────

/// A matured deposit inserted straight into the table stays unreceived —
/// `insert_deposit` would auto-receive the past `end_date`.
pub async fn seed_matured_deposit(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO deposits (label, bank, principal, interest, end_date, \
         sort_order, created_at, updated_at) \
         VALUES ('SC-9999', 'SC', 110000, 993, '2020-01-01', 1, \
         '2026-01-01T00:00:00', '2026-01-01T00:00:00') RETURNING id",
    )
    .fetch_one(pool)
    .await
    .expect("insert matured deposit")
}

/// A matured bond inserted straight into the table stays unreceived —
/// `insert_bond` would auto-receive the past `maturity_date`.
pub async fn seed_matured_bond(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO bonds (label, issue_no, principal, maturity_date, sort_order, \
         created_at, updated_at) \
         VALUES ('silver bond', '03GB2710R', 50000, '2020-01-01', 1, \
         '2026-01-01T00:00:00', '2026-01-01T00:00:00') RETURNING id",
    )
    .fetch_one(pool)
    .await
    .expect("insert matured bond")
}

// ── Market history ──────────────────────────────────────────────────────────

/// A `market_history` row seeded straight into SQL.
pub async fn seed_market_history(
    pool: &SqlitePool,
    market: &str,
    recorded_on: &str,
    cost: f64,
    value: f64,
) {
    sqlx::query(
        "INSERT INTO market_history \
         (market, recorded_on, buy_cost_priced, market_value, synthetic) \
         VALUES (?, ?, ?, ?, 0)",
    )
    .bind(market)
    .bind(recorded_on)
    .bind(cost)
    .bind(value)
    .execute(pool)
    .await
    .expect("seed history");
}

/// `(recorded_on, buy_cost_priced, market_value)` rows for `market`, in order.
pub async fn market_history_rows(pool: &SqlitePool, market: &str) -> Vec<(String, f64, f64)> {
    sqlx::query_as(
        "SELECT recorded_on, buy_cost_priced, market_value FROM market_history \
         WHERE market = ? ORDER BY recorded_on",
    )
    .bind(market)
    .fetch_all(pool)
    .await
    .expect("market_history")
}

/// `market_history` row count across markets.
pub async fn market_history_count(pool: &SqlitePool) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM market_history")
        .fetch_one(pool)
        .await
        .expect("count")
}

// ── Months, items & Candidates (月結) ─────────────────────────────────────────

/// A `month_stats` row for `YYYY-MM-DD`.
pub async fn seed_month(pool: &SqlitePool, month: &str) {
    sqlx::query("INSERT INTO month_stats (month, created_at, updated_at) VALUES (?, ?, ?)")
        .bind(month)
        .bind("2026-01-01T00:00:00")
        .bind("2026-01-01T00:00:00")
        .execute(pool)
        .await
        .expect("insert month");
}

/// `seed_month` for each `YYYY-MM-DD`.
pub async fn seed_months(pool: &SqlitePool, months: &[&str]) {
    for month in months {
        seed_month(pool, month).await;
    }
}

/// A stored `month_items` row as if the key's suggestion was accepted.
pub async fn seed_item(pool: &SqlitePool, month: &str, auto_key: &str) {
    sqlx::query(
        "INSERT INTO month_items (month, category, label, amount, auto_key, created_at) \
         VALUES (?, 'adjustment', 'seeded', 1.0, ?, '2026-01-01T00:00:00')",
    )
    .bind(month)
    .bind(auto_key)
    .execute(pool)
    .await
    .expect("insert item");
}

/// A dismissal tombstone for `auto_key` in `month`.
pub async fn seed_dismissal(pool: &SqlitePool, month: &str, auto_key: &str) {
    sqlx::query(
        "INSERT INTO month_item_dismissals (month, auto_key, created_at) \
         VALUES (?, ?, '2026-01-01T00:00:00')",
    )
    .bind(month)
    .bind(auto_key)
    .execute(pool)
    .await
    .expect("insert dismissal");
}

/// `month_items` rows carrying `auto_key`.
pub async fn item_count(pool: &SqlitePool, auto_key: &str) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM month_items WHERE auto_key = ?")
        .bind(auto_key)
        .fetch_one(pool)
        .await
        .expect("count items")
}

/// `(month_items, month_item_dismissals)` counts for `auto_key`.
pub async fn key_rows(pool: &SqlitePool, auto_key: &str) -> (i64, i64) {
    let items = item_count(pool, auto_key).await;
    let dismissals: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM month_item_dismissals WHERE auto_key = ?")
            .bind(auto_key)
            .fetch_one(pool)
            .await
            .expect("count dismissals");
    (items, dismissals)
}

/// The Candidate `auto_key` suggests for `month` — the same event shape the
/// suggestion read sees.
pub async fn suggestion_of(pool: &SqlitePool, month: NaiveDate, auto_key: &str) -> MonthSuggestion {
    let events = crate::service::months::load_events(pool, month)
        .await
        .expect("load events");
    let suggestions = crate::calc::build_suggestions(
        &month.to_string(),
        &events,
        &std::collections::HashSet::new(),
        &std::collections::HashSet::new(),
    );
    suggestions
        .into_iter()
        .find(|suggestion| suggestion.auto_key == auto_key)
        .unwrap_or_else(|| panic!("no suggestion {auto_key}"))
}

// ── Floats & errors ─────────────────────────────────────────────────────────

/// Approximate f64 equality (1e-6 absolute).
pub fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// The first field error of a `Validation` names `field`; panics on any
/// other error shape.
#[cfg(test)]
pub(crate) fn assert_validation(err: &ServiceError, field: &str) {
    match err {
        ServiceError::Validation(fields) => assert_eq!(fields[0].field, field),
        other => panic!("expected validation on {field}, got {other}"),
    }
}

/// The error is a store `NotFound`; panics on any other shape.
#[cfg(test)]
pub(crate) fn assert_not_found(err: &ServiceError) {
    assert!(
        matches!(err, ServiceError::Store(StoreError::NotFound(_))),
        "expected NotFound, got {err}"
    );
}
