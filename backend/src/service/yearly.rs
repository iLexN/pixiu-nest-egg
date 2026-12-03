use chrono::Datelike;
use serde::Serialize;
use sqlx::SqlitePool;

use crate::calc::{FieldError, YearRow, yearly_rows};
use crate::models::{Market, YearSnapshot, YearlyPatch};
use crate::patch::merge_num;
use crate::service::ServiceError;
use crate::store::{StoreError, now_timestamp, today, yearly};

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct YearlyResponse {
    pub market: Market,
    /// The date the response was generated.
    pub today: String,
    pub years: Vec<YearRow>,
}

/// Every figure here is derived from stored trades, dividends and snapshots
/// on each read.
pub async fn build(pool: &SqlitePool, market: Market) -> Result<YearlyResponse, StoreError> {
    build_with(
        pool,
        market,
        super::summary::market_value_only(pool, market).await?,
    )
    .await
}

/// `build` with the live market value supplied — a caller holding the read
/// context passes its figure instead of paying `summarize_market` again.
pub(crate) async fn build_with(
    pool: &SqlitePool,
    market: Market,
    live_market_value: Option<f64>,
) -> Result<YearlyResponse, StoreError> {
    let trades = crate::store::trades::market_dated_trade_facts(pool, market).await?;
    let dividends = crate::store::dividends::market_dividend_facts(pool, market).await?;
    let snapshots = yearly::load_snapshots(pool, market).await?;

    Ok(YearlyResponse {
        market,
        today: today().to_string(),
        years: yearly_rows(
            &trades,
            &dividends,
            &snapshots,
            live_market_value,
            today().year(),
        ),
    })
}

fn validate_year(year: i32) -> Result<(), ServiceError> {
    if !(2000..=2100).contains(&year) {
        return Err(ServiceError::Validation(vec![FieldError::new(
            "year",
            "year must be a plausible year",
        )]));
    }
    Ok(())
}

fn validate_figure(field: &str, value: Option<f64>) -> Result<Option<f64>, ServiceError> {
    match value {
        Some(value) if !value.is_finite() || value < 0.0 => {
            Err(ServiceError::Validation(vec![FieldError::new(
                field,
                format!("{field} must be a non-negative number"),
            )]))
        }
        other => Ok(other),
    }
}

/// sold P/L may be negative — only finiteness is enforced.
fn validate_signed_figure(field: &str, value: Option<f64>) -> Result<Option<f64>, ServiceError> {
    match value {
        Some(value) if !value.is_finite() => Err(ServiceError::Validation(vec![FieldError::new(
            field,
            format!("{field} must be a number"),
        )])),
        other => Ok(other),
    }
}

/// Patch one (market, year) snapshot: merge the patch over the stored row,
/// validate the figures, then upsert — clearing the last stored figure
/// removes the row entirely and answers the empty snapshot.
pub async fn update(
    pool: &SqlitePool,
    market: Market,
    year: i32,
    patch: &YearlyPatch,
) -> Result<YearSnapshot, ServiceError> {
    validate_year(year)?;
    if patch.invested.is_none()
        && patch.cost.is_none()
        && patch.market_value.is_none()
        && patch.sold_pl.is_none()
    {
        return Err(ServiceError::Validation(vec![FieldError::new(
            "patch",
            "at least one of invested, cost, market_value, sold_pl is required",
        )]));
    }

    let existing = yearly::load_snapshot(pool, market, year).await?;
    let (invested, cost, market_value, sold_pl) = match &existing {
        Some(existing) => (
            validate_figure("invested", merge_num(patch.invested, existing.invested))?,
            validate_figure("cost", merge_num(patch.cost, existing.cost))?,
            validate_figure(
                "market_value",
                merge_num(patch.market_value, existing.market_value),
            )?,
            validate_signed_figure("sold_pl", merge_num(patch.sold_pl, existing.sold_pl))?,
        ),
        None => (
            validate_figure("invested", patch.invested.flatten())?,
            validate_figure("cost", patch.cost.flatten())?,
            validate_figure("market_value", patch.market_value.flatten())?,
            validate_signed_figure("sold_pl", patch.sold_pl.flatten())?,
        ),
    };

    if invested.is_none() && cost.is_none() && market_value.is_none() && sold_pl.is_none() {
        // Clearing the last stored figure removes the row entirely.
        if existing.is_some() {
            remove(pool, market, year).await?;
        }
        return Ok(YearSnapshot {
            market,
            year,
            invested: None,
            cost: None,
            market_value: None,
            sold_pl: None,
            updated_at: now_timestamp(),
        });
    }

    yearly::upsert_snapshot(pool, market, year, invested, cost, market_value, sold_pl).await?;

    Ok(yearly::load_snapshot(pool, market, year)
        .await?
        .expect("just upserted"))
}

/// Freeze the year: store the currently computed cumulative 成本 and the
/// live 總市值 as the snapshot. `invested` is left untouched.
pub async fn freeze(
    pool: &SqlitePool,
    market: Market,
    year: i32,
) -> Result<YearSnapshot, ServiceError> {
    validate_year(year)?;

    let cost = yearly::buy_cost_sum(pool, market, year).await?;
    let market_value = super::summary::market_value_only(pool, market).await?;

    yearly::upsert_frozen(pool, market, year, cost, market_value).await?;

    Ok(yearly::load_snapshot(pool, market, year)
        .await?
        .expect("just upserted"))
}

/// Delete a (market, year) snapshot. `Err(NotFound)` while none is stored.
pub async fn remove(pool: &SqlitePool, market: Market, year: i32) -> Result<(), ServiceError> {
    if yearly::load_snapshot(pool, market, year).await?.is_none() {
        return Err(ServiceError::NotFound(format!(
            "year snapshot {} {year} not found",
            market.as_str()
        )));
    }
    yearly::delete_snapshot(pool, market, year).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc::ValidatedTrade;
    use crate::db::connect_memory;
    use crate::models::{InputMode, TradeType};
    use crate::store::{stocks, trades};

    async fn seed_stock_with_buy(pool: &SqlitePool, total: f64) -> i64 {
        let stock_id = stocks::insert_stock(
            pool,
            Market::Hk,
            1,
            &stocks::StockFields {
                code: "0005",
                ticker: None,
                exchange: None,
                sector: None,
                manual_price: Some(10.0),
                price_updated_at: None,
                pe: None,
                eps: None,
                high52: None,
                low52: None,
                note: None,
            },
        )
        .await
        .expect("stock");
        trades::insert_trade(
            pool,
            stock_id,
            &ValidatedTrade {
                trade_type: TradeType::Buy,
                trade_date: "2024-03-01".to_string(),
                shares: 100.0,
                unit_price: 10.0,
                fee: 0.0,
                total,
                input_mode: InputMode::HkTotal,
            },
            None,
            None,
        )
        .await
        .expect("trade");
        stock_id
    }

    /// The patch write seam: figures merge over the stored row, clearing the
    /// last figure deletes it, and an empty patch is `Validation`.
    #[tokio::test]
    async fn update_merges_then_deletes_when_all_cleared() {
        let pool = connect_memory().await.expect("memory db");

        let empty_patch = update(&pool, Market::Hk, 2024, &YearlyPatch::default())
            .await
            .expect_err("empty patch");
        assert!(
            matches!(empty_patch, ServiceError::Validation(fields) if fields[0].field == "patch")
        );

        let bad_year = update(
            &pool,
            Market::Hk,
            1999,
            &YearlyPatch {
                invested: Some(Some(1.0)),
                ..Default::default()
            },
        )
        .await
        .expect_err("bad year");
        assert!(matches!(bad_year, ServiceError::Validation(fields) if fields[0].field == "year"));

        let stored = update(
            &pool,
            Market::Hk,
            2024,
            &YearlyPatch {
                invested: Some(Some(50_000.0)),
                sold_pl: Some(Some(-1_200.0)),
                ..Default::default()
            },
        )
        .await
        .expect("store");
        assert_eq!(stored.invested, Some(50_000.0));
        assert_eq!(stored.sold_pl, Some(-1_200.0));

        // A merge patch keeps untouched figures and updates the rest.
        let merged = update(
            &pool,
            Market::Hk,
            2024,
            &YearlyPatch {
                sold_pl: Some(Some(300.0)),
                ..Default::default()
            },
        )
        .await
        .expect("merge");
        assert_eq!(merged.invested, Some(50_000.0));
        assert_eq!(merged.sold_pl, Some(300.0));

        // Clearing every figure removes the row and answers the empty
        // snapshot — a following remove is NotFound.
        let cleared = update(
            &pool,
            Market::Hk,
            2024,
            &YearlyPatch {
                invested: Some(None),
                sold_pl: Some(None),
                ..Default::default()
            },
        )
        .await
        .expect("clear");
        assert_eq!(cleared.invested, None);
        assert_eq!(cleared.sold_pl, None);
        assert!(
            yearly::load_snapshot(&pool, Market::Hk, 2024)
                .await
                .expect("load")
                .is_none()
        );
        let gone = remove(&pool, Market::Hk, 2024).await.expect_err("gone");
        assert_eq!(gone.to_string(), "year snapshot HK 2024 not found");
    }

    /// freeze stores the cumulative 總買入成本 up to the year end and the
    /// live 總市值; invested is untouched.
    #[tokio::test]
    async fn freeze_snapshots_cost_and_live_market_value() {
        let pool = connect_memory().await.expect("memory db");
        seed_stock_with_buy(&pool, 12_000.0).await;

        update(
            &pool,
            Market::Hk,
            2024,
            &YearlyPatch {
                invested: Some(Some(9_999.0)),
                ..Default::default()
            },
        )
        .await
        .expect("invested");

        let frozen = freeze(&pool, Market::Hk, 2024).await.expect("freeze");
        assert_eq!(frozen.cost, Some(12_000.0));
        assert_eq!(frozen.market_value, Some(1_000.0)); // 100 shares × 10
        assert_eq!(frozen.invested, Some(9_999.0));

        remove(&pool, Market::Hk, 2024).await.expect("remove");
    }
}
