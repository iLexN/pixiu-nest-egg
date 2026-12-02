//! The 月結 module: `book` is the assembled ledger every month-derived read
//! opens; `read` holds the page envelopes; `write` holds the mutation
//! workflows.

mod book;
pub(crate) mod candidates;
mod read;
mod write;

pub(crate) use book::load_events;
pub use book::{MonthBook, live_from};
pub(crate) use book::{load_interest_events, stat_rows_no_live};
pub use read::{MonthDetailResponse, MonthSummaryResponse, detail, list, summary};
pub use write::{create_item, delete_month, dismiss, remove_item, undismiss, update_item, upsert};
