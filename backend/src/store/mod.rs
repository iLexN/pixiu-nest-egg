//! Storage layer: the only place that issues SQL. Functions here return
//! `StoreError`, which carries no HTTP semantics; the routes layer maps it to
//! the HTTP error type.

pub mod aia;
pub mod bonds;
pub mod cash_accounts;
pub mod deposits;
pub mod dividends;
pub mod family;
pub mod forecast;
pub mod fx;
pub mod ibkr;
pub mod manual_assets;
pub mod market_history;
pub mod months;
pub mod mpf;
pub mod settings;
pub mod stocks;
pub mod trades;
pub mod year_review;
pub mod yearly;

pub(super) mod meta;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    /// A stored id/row the caller named does not exist. The message embeds
    /// the id/value so the caller can render it. `NotFound`/`Conflict` are
    /// deliberately repeated in `ServiceError` so each layer can fail with a
    /// domain error without depending on the layer above it.
    #[error("{0}")]
    NotFound(String),
    /// Stored data that fails to parse back (e.g. a non-canonical date) —
    /// data corruption, mapped to 409 so the UI prompts a fix; `error.rs`
    /// also logs it so a real bug is not silently hidden.
    #[error("{0}")]
    Corrupt(String),
    /// A state conflict the caller maps to HTTP 409 (e.g. deleting a
    /// protected cash account).
    #[error("{0}")]
    Conflict(String),
}

impl StoreError {
    /// Whether this is a unique-constraint violation on the database. The
    /// write path pre-checks uniqueness for a friendly message; this catches
    /// the rare concurrent insert/update so it maps to the same precise
    /// conflict rather than the generic "duplicate key" text.
    pub(crate) fn is_unique_violation(&self) -> bool {
        matches!(
            self,
            StoreError::Database(sqlx::Error::Database(db)) if db.is_unique_violation()
        )
    }
}

/// Sort direction for the store list functions: ascending or descending on
/// each list's date column (then `sort_order`, then `id`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    Asc,
    Desc,
}

impl From<bool> for SortOrder {
    /// `true` maps to `Desc` — the `?order=desc` flag the routes parse.
    fn from(descending: bool) -> Self {
        if descending { Self::Desc } else { Self::Asc }
    }
}

/// The `received` filter the store list functions share: `Unreceived`
/// selects rows still open (the received column `IS NULL`), `Received` only
/// receipt-recorded ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceivedFilter {
    Unreceived,
    Received,
}

impl From<bool> for ReceivedFilter {
    /// `true` maps to `Received` — `parse_status`'s "done" arm.
    fn from(received: bool) -> Self {
        if received {
            Self::Received
        } else {
            Self::Unreceived
        }
    }
}

/// A recorded receipt credit: the cash account it banked into and the amount
/// added there, so a reversal subtracts from the same account.
#[derive(Debug, Clone, Copy)]
pub struct Credit {
    pub account_id: i64,
    pub amount: f64,
}

/// SQL assembled from compile-time-static fragments. Only `&'static str`
/// fits, so user-controlled text cannot be concatenated in by construction —
/// dynamic values must go through `.bind`, and genuinely dynamic assembly
/// through `sqlx::QueryBuilder`.
pub(crate) fn static_sql(parts: &[&'static str]) -> sqlx::AssertSqlSafe<String> {
    sqlx::AssertSqlSafe(parts.concat())
}

/// Start a `QueryBuilder` from compile-time-static fragments — the
/// dynamic-query twin of `static_sql`. Optional filters `.push` further
/// static fragments and `.push_bind` every value.
pub(crate) fn query_builder(parts: &[&'static str]) -> sqlx::QueryBuilder<sqlx::Sqlite> {
    sqlx::QueryBuilder::new(parts.concat())
}

pub(crate) fn now_timestamp() -> String {
    chrono::Local::now().to_rfc3339()
}

/// Local today: what deposit status derives from.
pub fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

/// A stored canonical `YYYY-MM-DD` column value; one that won't parse or is
/// not zero-padded is data corruption (`Corrupt`, served as 409), never a
/// request error.
pub fn stored_date(column: &str, raw: &str) -> Result<chrono::NaiveDate, StoreError> {
    crate::calc::canonical_date(raw)
        .ok_or_else(|| StoreError::Corrupt(format!("stored {column} {raw} is not valid")))
}

#[cfg(test)]
mod tests {
    use super::{StoreError, stored_date};

    #[test]
    fn stored_date_requires_canonical_yyyy_mm_dd() {
        assert!(stored_date("date", "2027-06-30").is_ok());
        for raw in ["2027-6-30", "2027-06-3", "not-a-date"] {
            let err = stored_date("date", raw).expect_err("non-canonical date");
            assert!(matches!(err, StoreError::Corrupt(_)));
        }
    }
}
