//! Pure calculation core: no database, no HTTP types.
//!
//! Money is `f64` and is never rounded here; rounding belongs to display.
//! The formulas deliberately mirror the spreadsheet being replaced, including
//! 加權平均買入單價 dividing by shares *bought* rather than shares held.

mod aia;
mod assessment;
mod bonds;
mod candidates;
mod deposits;
mod dividends;
mod forecast;
mod months;
mod mpf;
mod overview;
mod stocks;
mod suggestions;
mod year_review;
mod yearly;

pub use aia::*;
pub use assessment::*;
pub use bonds::*;
pub use candidates::*;
pub use deposits::*;
pub use dividends::*;
pub use forecast::*;
pub use months::*;
pub use mpf::*;
pub use overview::*;
pub use stocks::*;
pub use suggestions::*;
pub use year_review::*;
pub use yearly::*;

use chrono::Datelike;
use serde::Serialize;

/// Relative tolerance used when comparing money figures.
pub const TOLERANCE: f64 = 1e-6;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct FieldError {
    pub field: String,
    pub message: String,
}

impl FieldError {
    pub fn new(field: &str, message: impl Into<String>) -> Self {
        Self {
            field: field.to_string(),
            message: message.into(),
        }
    }
}

fn has_note(note: Option<&str>) -> bool {
    note.is_some_and(|n| !n.trim().is_empty())
}

/// Relative comparison used by the tests.
pub fn approx_eq(left: f64, right: f64) -> bool {
    let scale = left.abs().max(right.abs()).max(1.0);
    (left - right).abs() <= TOLERANCE * scale
}

/// `usize`/`i64` counts → `f64` for the spreadsheet math (totals, averages).
/// Stored counts stay far below 2^53, so the mantissa never loses a unit.
pub(crate) trait ToF64 {
    fn to_f64(self) -> f64;
}

macro_rules! impl_to_f64 {
    ($($t:ty),+) => {$(
        impl ToF64 for $t {
            #[expect(
                clippy::as_conversions,
                clippy::cast_precision_loss,
                reason = "counts and stored integers stay far below 2^53; f64 matches the spreadsheet"
            )]
            fn to_f64(self) -> f64 {
                self as f64
            }
        }
    )+};
}
impl_to_f64!(usize, i64);

fn first_of_month(date: chrono::NaiveDate) -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(date.year(), date.month(), 1).expect("valid month")
}

/// A canonical `YYYY-MM-DD` date: chrono accepts non-zero-padded months and
/// days, so the parsed date must format back to the input exactly.
pub fn canonical_date(raw: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d")
        .ok()
        .filter(|date| date.to_string() == raw)
}

/// `YYYY-MM` or `YYYY-MM-01` normalised to `YYYY-MM-01`; `Err` carries the
/// shared `ym` field error each layer wraps in its own error type.
pub fn parse_ym(ym: &str) -> Result<chrono::NaiveDate, FieldError> {
    let invalid = || FieldError::new("ym", "month must be in YYYY-MM form");
    let candidate = if ym.len() == 7 {
        format!("{ym}-01")
    } else {
        ym.to_string()
    };
    let date = canonical_date(&candidate).ok_or_else(invalid)?;
    if date.day() != 1 {
        return Err(invalid());
    }
    Ok(date)
}

fn in_month(date: chrono::NaiveDate, month: chrono::NaiveDate) -> bool {
    date.year() == month.year() && date.month() == month.month()
}

/// The year filter's options: the distinct years in the data plus the
/// current year, sorted — every page's `history_years` builds the same list.
pub fn history_years(years: impl IntoIterator<Item = i32>, today: chrono::NaiveDate) -> Vec<i32> {
    let mut years: Vec<i32> = years.into_iter().collect();
    years.push(today.year());
    years.sort_unstable();
    years.dedup();
    years
}

#[cfg(test)]
pub(crate) mod test_helpers {
    use super::*;

    use crate::models::{MonthItemCategory, TradeType};

    pub(crate) fn buy(shares: f64, total: f64) -> TradeFacts {
        TradeFacts {
            trade_type: TradeType::Buy,
            shares,
            total,
        }
    }

    pub(crate) fn sell(shares: f64) -> TradeFacts {
        TradeFacts {
            trade_type: TradeType::Sell,
            shares,
            total: 0.0,
        }
    }

    pub(crate) fn day(date: &str) -> chrono::NaiveDate {
        chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").expect("date")
    }

    pub(crate) fn dated_buy(
        date: &str,
        shares: f64,
        total: f64,
    ) -> (chrono::NaiveDate, TradeFacts) {
        (day(date), buy(shares, total))
    }

    pub(crate) fn dividend_fact<'a>(
        code: &'a str,
        pay_date: &str,
        received: Option<f64>,
    ) -> DividendFacts<'a> {
        DividendFacts {
            code,
            pay_date: day(pay_date),
            received_amount: received,
        }
    }

    pub(crate) fn snapshot_year(
        invested: Option<f64>,
        cost: Option<f64>,
        market_value: Option<f64>,
    ) -> YearSnapshot {
        YearSnapshot {
            invested,
            cost,
            market_value,
            sold_pl: None,
            updated_at: "2026-01-01T00:00:00+08:00".to_string(),
        }
    }

    pub(crate) fn month_row(
        month: &str,
        start_cash: Option<f64>,
        salary: Option<f64>,
    ) -> MonthStatRow {
        MonthStatRow {
            month: chrono::NaiveDate::parse_from_str(month, "%Y-%m-%d").expect("month"),
            start_cash,
            salary,
            total_assets: None,
            liquid_assets: None,
            end_cash_override: None,
            interest: 0.0,
            pool_input: 0.0,
        }
    }

    pub(crate) fn item(category: MonthItemCategory, amount: f64) -> MonthItemFacts {
        MonthItemFacts {
            category,
            amount,
            exclude_from_living: false,
        }
    }

    pub(crate) fn ym(month: &str) -> chrono::NaiveDate {
        chrono::NaiveDate::parse_from_str(month, "%Y-%m-%d").expect("month")
    }
}

#[cfg(test)]
mod tests {
    use super::test_helpers::day;

    #[test]
    fn canonical_date_requires_zero_padding() {
        assert_eq!(
            super::canonical_date("2027-06-30").map(|date| date.to_string()),
            Some("2027-06-30".to_string())
        );
        for raw in ["2027-6-30", "2027-06-3", "2027-02-29", "not-a-date"] {
            assert!(super::canonical_date(raw).is_none(), "{raw} should fail");
        }
    }

    #[test]
    fn history_years_is_the_data_years_plus_today_sorted_distinct() {
        let today = day("2026-06-15");
        assert_eq!(
            super::history_years([2024, 2026, 2024, 2020], today),
            vec![2020, 2024, 2026]
        );
        // Today is always included even with no data.
        assert_eq!(super::history_years([], today), vec![2026]);
        // A data year ahead of today still sorts after it.
        assert_eq!(super::history_years([2030], today), vec![2026, 2030]);
    }
}
