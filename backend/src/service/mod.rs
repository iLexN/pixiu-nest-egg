//! Service layer: composition across stores and calculations. Functions here
//! return `StoreError`/`ServiceError` and may call `store::*` and `calc::*`,
//! never `routes::*`. Routes own HTTP concerns and map errors to `ApiError`.

use crate::store::StoreError;

#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("validation failed")]
    Validation(Vec<crate::calc::FieldError>),
    /// Repeats `StoreError::NotFound` so a service can fail on a cross-store
    /// invariant without returning a store error directly; the message embeds
    /// the id/value.
    #[error("{0}")]
    NotFound(String),
    /// Repeats `StoreError::Conflict` for the same reason as `NotFound`.
    #[error("{0}")]
    Conflict(String),
}

impl From<sqlx::Error> for ServiceError {
    fn from(err: sqlx::Error) -> Self {
        ServiceError::Store(StoreError::Database(err))
    }
}

pub mod aia;
pub mod assessment;
pub mod bonds;
pub mod cash_accounts;
pub mod cash_movement;
pub mod deposits;
pub mod dividends;
pub mod export;
pub mod family;
pub mod forecast;
pub mod ibkr;
pub mod manual_assets;
pub mod months;
pub mod mpf;
pub mod overview;
pub mod receipt;
pub mod settings;
pub mod stocks;
pub mod summary;
pub mod trades;
pub mod wealth;
pub mod year_review;
pub mod yearly;
