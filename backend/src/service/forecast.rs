//! The 預測 grid read (`Overview!A20:H36`): loads the window's inputs,
//! derives the seven month columns, and buckets each column's lines into its
//! plan-row cells — the whole grid is derived on read; only
//! `forecast_items` is stored. `create_item`/`update_item`/`remove_item` own
//! the items' write rules (month parse, `amount/return_month` validation,
//! note trim, sort order).

use serde::Serialize;
use sqlx::SqlitePool;
use utoipa::ToSchema;

use crate::calc::{self, FieldError};
use crate::models::{ForecastItem, ForecastItemKind, ForecastItemPatch, NewForecastItem};
use crate::service::ServiceError;
use crate::store::{StoreError, forecast};

/// `GET /api/forecast`: seven columns from the current month.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ForecastResponse {
    /// The effective quarterly bill amount (`forecast.bill_amount` or 2158).
    pub bill_amount: f64,
    /// The 活期 red line shared by the grid and 評估 cash-dip rule.
    pub cash_red_line: f64,
    pub months: Vec<calc::ForecastMonth>,
}

/// The seven-month 預測 grid, fully derived on read. A stored item month
/// that does not parse is `Err(Corrupt)`.
pub async fn build(pool: &SqlitePool) -> Result<ForecastResponse, StoreError> {
    let ctx = super::wealth::LiveContext::open(pool).await?;
    build_with_ctx(pool, &ctx).await
}

/// `build` for a caller already holding the `LiveContext` — `pool` still
/// serves the loads the context does not cover (`load_month`,
/// `load_interest_events`, HK trades, IBKR transfers, forecast items).
pub async fn build_with_ctx(
    pool: &SqlitePool,
    ctx: &super::wealth::LiveContext,
) -> Result<ForecastResponse, StoreError> {
    let totals = ctx.totals;
    let stored = &ctx.stored;
    let salary = stored.salary;
    let bill_amount = stored
        .bill_amount
        .unwrap_or(crate::store::months::DEFAULT_BILL_AMOUNT);
    let semi_liquid_target = ctx.semi_liquid_target();
    let first = super::months::live_from();
    // The first column anchors on the current month's 月初(出糧後); while it is
    // unset the context's live 活期 sum stands in (zero with no bank/card row).
    let start = crate::store::months::load_month(pool, &first.to_string())
        .await?
        .and_then(|stored| stored.start_cash)
        .or(Some(ctx.input.cash_sum));

    let trailing = ctx.book.trailing_averages();
    let spend = trailing.living_budget.map(|budget| -budget);
    let events = super::months::load_interest_events(pool).await?;
    // HK trades inside the window move 活期 in their month; US trades settle
    // inside IBKR and stay out (the 月結 `trade:` suggestion rule).
    let window_end = first
        .checked_add_months(chrono::Months::new(calc::FORECAST_MONTHS))
        .expect("forecast window overflow")
        .to_string();
    let trades =
        crate::store::trades::hk_suggestion_trades(pool, &first.to_string(), &window_end).await?;
    // Every `ibkr_transfers` row in the window is a 活期 flow in its month —
    // log-only legacy rows moved cash the same way.
    let ibkr_transfers = crate::store::ibkr::transfers_in_range(
        pool,
        &first.to_string(),
        &window_end,
        crate::store::ibkr::TransferScope::All,
    )
    .await?;

    let items = forecast::load_all_items(pool).await?;
    let facts = items
        .iter()
        .map(forecast::facts_of)
        .collect::<Result<Vec<_>, _>>()?;

    let months = calc::forecast_grid(&calc::ForecastInput {
        first_month: first,
        start,
        salary,
        spend,
        liquid_assets: totals.liquid_assets,
        semi_liquid_target,
        locked_base: calc::forecast_locked_anchor(&events.deposits, first),
        bill_amount,
        events: &events,
        items: &facts,
        trades: &trades,
        ibkr_transfers: &ibkr_transfers,
    });
    Ok(ForecastResponse {
        bill_amount,
        cash_red_line: calc::FORECAST_CASH_RED,
        months,
    })
}

/// `:ym` accepts `YYYY-MM` or `YYYY-MM-01` and normalises to `YYYY-MM-01` —
/// `calc::parse_ym` dressed in the service layer's error type.
fn parse_ym(ym: &str) -> Result<chrono::NaiveDate, ServiceError> {
    calc::parse_ym(ym).map_err(|e| ServiceError::Validation(vec![e]))
}

/// `YYYY-MM`/`YYYY-MM-01` → `YYYY-MM-01`, deposit kinds only.
fn validate_return_month(
    kind: ForecastItemKind,
    value: Option<String>,
) -> Result<Option<String>, Vec<FieldError>> {
    let Some(value) = value else {
        return Ok(None);
    };
    if kind.deposit_lag().is_none() {
        return Err(vec![FieldError::new(
            "return_month",
            "return_month only applies to 定期 plan items",
        )]);
    }
    parse_ym(&value)
        .map(|date| date.to_string())
        .map(Some)
        .map_err(|_| {
            vec![FieldError::new(
                "return_month",
                "return_month must be in YYYY-MM form",
            )]
        })
}

fn validate_amount(amount: f64) -> Result<(), Vec<FieldError>> {
    if !amount.is_finite() || amount == 0.0 {
        return Err(vec![FieldError::new(
            "amount",
            "amount must be a non-zero number",
        )]);
    }
    Ok(())
}

/// Create a forecast item in `ym`'s month: parse the month key, collect the
/// `amount/return_month` field errors together, then insert at the month's
/// next `sort_order`. Returns the stored row.
pub async fn create_item(
    pool: &SqlitePool,
    ym: &str,
    body: &NewForecastItem,
) -> Result<ForecastItem, ServiceError> {
    let month = parse_ym(ym)?.to_string();

    let mut errors = Vec::new();
    if let Err(mut fields) = validate_amount(body.amount) {
        errors.append(&mut fields);
    }
    let return_month = match validate_return_month(body.kind, body.return_month.clone()) {
        Ok(value) => value,
        Err(mut fields) => {
            errors.append(&mut fields);
            None
        }
    };
    if !errors.is_empty() {
        return Err(ServiceError::Validation(errors));
    }

    let note = body
        .note
        .as_deref()
        .map(str::trim)
        .filter(|note| !note.is_empty())
        .map(str::to_string);
    let sort_order = forecast::next_sort_order(pool, &month).await?;
    let id = forecast::insert_item(
        pool,
        &month,
        body.kind.as_str(),
        body.amount,
        &return_month,
        &note,
        sort_order,
    )
    .await?;
    Ok(forecast::load_item(pool, id).await?)
}

/// Patch a forecast item: load (`Err(NotFound)` while `id` names no item),
/// merge kind/amount/note, collect the field errors, apply the
/// return_month-vs-kind rule (an explicit value validates against the
/// resulting kind; a non-deposit kind clears a stored override), write, and
/// return the reloaded row.
pub async fn update_item(
    pool: &SqlitePool,
    id: i64,
    patch: &ForecastItemPatch,
) -> Result<ForecastItem, ServiceError> {
    let existing = forecast::load_item(pool, id).await?;

    let kind = patch.kind.unwrap_or(existing.kind);
    let amount = patch.amount.unwrap_or(existing.amount);
    let note = match &patch.note {
        Some(value) => value
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string),
        None => existing.note,
    };

    let mut errors = Vec::new();
    if let Err(mut fields) = validate_amount(amount) {
        errors.append(&mut fields);
    }
    // An explicit return_month validates against the resulting kind; switching
    // to a non-deposit kind clears a stored override (the exclude_from_living
    // rule's shape).
    let return_month = match patch.return_month.clone() {
        Some(value) => match validate_return_month(kind, value) {
            Ok(parsed) => parsed,
            Err(mut fields) => {
                errors.append(&mut fields);
                existing.return_month.clone()
            }
        },
        None if kind.deposit_lag().is_none() => None,
        None => existing.return_month.clone(),
    };
    if !errors.is_empty() {
        return Err(ServiceError::Validation(errors));
    }

    forecast::update_item(pool, id, kind.as_str(), amount, &return_month, &note).await?;
    Ok(forecast::load_item(pool, id).await?)
}

/// Delete a forecast item. `Err(NotFound)` while `id` names no item.
pub async fn remove_item(pool: &SqlitePool, id: i64) -> Result<(), ServiceError> {
    forecast::load_item(pool, id).await?;
    forecast::delete_item(pool, id).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc::{ForecastCell, ForecastIbkrTransfer, ForecastMonth};
    use crate::db::connect_memory;
    use crate::models::ForecastItemKind;
    use chrono::Datelike;

    fn stock_cell(month: &ForecastMonth) -> &ForecastCell {
        month
            .cells
            .iter()
            .find(|cell| cell.kind == ForecastItemKind::Stock)
            .expect("stock cell")
    }

    /// No cash accounts still anchors the grid: the first column's 月初(出糧後)
    /// stands in at zero, so every 活期 figure stays present and each column
    /// chains on the one before. An empty database holds no 繳費 row, so the
    /// only flow is the recurring 差餉 default — on the first column whenever
    /// the window opens on a quarter month.
    #[tokio::test]
    async fn no_cash_accounts_still_anchor_the_forecast_at_zero() {
        let pool = connect_memory().await.expect("memory db");
        let first = super::super::months::live_from();
        let first_cash = if calc::BILL_QUARTER_MONTHS.contains(&first.month()) {
            -crate::store::months::DEFAULT_BILL_AMOUNT
        } else {
            0.0
        };

        let response = build(&pool).await.expect("forecast");

        assert_eq!(response.months[0].month, first.to_string());
        assert_eq!(response.months[0].start, Some(0.0));
        assert_eq!(response.months[0].cash, Some(first_cash));
        assert_eq!(response.months[1].start, response.months[0].cash);
        assert!(response.months[1].cash.is_some());
    }

    /// An in-window transfer lands in its column's `stock` cell `ibkr_lines`
    /// with the signed −amount; a pre-window one appears nowhere.
    #[tokio::test]
    async fn forecast_lists_the_windows_ibkr_transfers() {
        let pool = connect_memory().await.expect("memory db");
        let first = super::super::months::live_from();
        let in_window = format!("{}-05", &first.to_string()[..7]);
        let pre_window = first
            .checked_sub_months(chrono::Months::new(2))
            .expect("pre-window month")
            .to_string();
        sqlx::query(
            "INSERT INTO ibkr_transfers (transfer_date, amount_hkd, created_at) \
             VALUES (?, 50000, '2026-01-01T00:00:00'), \
                    (?, 90000, '2026-01-01T00:00:00')",
        )
        .bind(&in_window)
        .bind(&pre_window)
        .execute(&pool)
        .await
        .unwrap();

        let response = build(&pool).await.expect("forecast");
        let lines: Vec<&ForecastIbkrTransfer> = response
            .months
            .iter()
            .flat_map(|month| month.cells.iter().flat_map(|cell| cell.ibkr_lines.iter()))
            .collect();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].transfer_date, in_window);
        assert_eq!(lines[0].amount, -50000.0);
        assert_eq!(stock_cell(&response.months[0]).figure, Some(-50000.0));
    }

    /// The item write seam: bad `month/amount/return_month` collect into one
    /// `Validation`, and a valid body lands a row at the month's next
    /// `sort_order`.
    #[tokio::test]
    async fn create_item_collects_field_errors_and_inserts() {
        let pool = connect_memory().await.expect("memory db");

        let bad_month = create_item(
            &pool,
            "2099-13",
            &NewForecastItem {
                kind: ForecastItemKind::Tax,
                amount: -100.0,
                return_month: None,
                note: None,
            },
        )
        .await
        .expect_err("bad month");
        assert!(matches!(bad_month, ServiceError::Validation(fields) if fields[0].field == "ym"));

        // A zero amount AND a return_month on a non-deposit kind both land in
        // the same Validation.
        let both = create_item(
            &pool,
            "2099-10",
            &NewForecastItem {
                kind: ForecastItemKind::Tax,
                amount: 0.0,
                return_month: Some("2100-01".to_string()),
                note: None,
            },
        )
        .await
        .expect_err("two errors");
        let ServiceError::Validation(fields) = both else {
            panic!("expected validation");
        };
        assert_eq!(
            fields.iter().map(|f| f.field.as_str()).collect::<Vec<_>>(),
            ["amount", "return_month"]
        );

        let item = create_item(
            &pool,
            "2099-10",
            &NewForecastItem {
                kind: ForecastItemKind::HsDeposit,
                amount: -55_000.0,
                return_month: Some("2100-02".to_string()),
                note: Some("  note  ".to_string()),
            },
        )
        .await
        .expect("create");
        assert_eq!(item.month, "2099-10-01");
        assert_eq!(item.return_month.as_deref(), Some("2100-02-01"));
        assert_eq!(item.note.as_deref(), Some("note"));
        assert_eq!(item.sort_order, 1);
    }

    /// Switching a deposit plan to a non-deposit kind clears the stored
    /// `return_month` override; patching a deposit kind without `return_month`
    /// keeps it.
    #[tokio::test]
    async fn update_item_clears_return_month_on_a_non_deposit_kind() {
        let pool = connect_memory().await.expect("memory db");
        let item = create_item(
            &pool,
            "2099-10",
            &NewForecastItem {
                kind: ForecastItemKind::HsDeposit,
                amount: -55_000.0,
                return_month: Some("2100-02".to_string()),
                note: None,
            },
        )
        .await
        .expect("create");

        let moved = update_item(
            &pool,
            item.id,
            &ForecastItemPatch {
                kind: Some(ForecastItemKind::Tax),
                ..Default::default()
            },
        )
        .await
        .expect("rekind");
        assert_eq!(moved.kind, ForecastItemKind::Tax);
        assert_eq!(moved.return_month, None);

        let kept = update_item(
            &pool,
            item.id,
            &ForecastItemPatch {
                kind: Some(ForecastItemKind::ScDeposit),
                return_month: Some(Some("2100-03".to_string())),
                ..Default::default()
            },
        )
        .await
        .expect("rekind back");
        assert_eq!(kept.return_month.as_deref(), Some("2100-03-01"));

        // An explicit return_month on a non-deposit resulting kind is a
        // field error.
        let err = update_item(
            &pool,
            item.id,
            &ForecastItemPatch {
                kind: Some(ForecastItemKind::Tax),
                return_month: Some(Some("2100-04".to_string())),
                ..Default::default()
            },
        )
        .await
        .expect_err("deposit-only field");
        assert!(
            matches!(err, ServiceError::Validation(fields) if fields[0].field == "return_month")
        );
    }

    #[tokio::test]
    async fn remove_item_and_unknown_ids_are_not_found() {
        let pool = connect_memory().await.expect("memory db");
        let item = create_item(
            &pool,
            "2099-10",
            &NewForecastItem {
                kind: ForecastItemKind::Tax,
                amount: -30000.0,
                return_month: None,
                note: None,
            },
        )
        .await
        .expect("create");

        remove_item(&pool, item.id).await.expect("remove");
        let err = remove_item(&pool, item.id).await.expect_err("gone");
        assert_eq!(
            err.to_string(),
            format!("forecast item {} not found", item.id)
        );
        let err = update_item(&pool, 9999, &ForecastItemPatch::default())
            .await
            .expect_err("unknown id");
        assert!(err.to_string().contains("9999 not found"));
    }

    /// A real deposit placed in a window month lands in its bank's cell, and
    /// the empty sibling cell shows no figure.
    #[tokio::test]
    async fn forecast_routes_a_placement_to_its_bank_cell() {
        let pool = connect_memory().await.expect("memory db");
        let first = super::super::months::live_from();
        let start = format!("{}-10", &first.to_string()[..7]);
        let end = first
            .checked_add_months(chrono::Months::new(12))
            .expect("end")
            .to_string();
        sqlx::query(
            "INSERT INTO deposits (label, bank, principal, interest, start_date, end_date, \
             sort_order, created_at, updated_at) VALUES ('HS-1', 'HS', 130000, 900, ?, ?, 1, \
             '2026-01-01T00:00:00', '2026-01-01T00:00:00')",
        )
        .bind(&start)
        .bind(&end)
        .execute(&pool)
        .await
        .unwrap();

        let response = build(&pool).await.expect("forecast");
        let cells = &response.months[0].cells;
        let hs = cells
            .iter()
            .find(|cell| cell.kind == ForecastItemKind::HsDeposit)
            .expect("hs cell");
        assert_eq!(hs.placements.len(), 1);
        assert_eq!(hs.figure, Some(-130_000.0));
        let sc = cells
            .iter()
            .find(|cell| cell.kind == ForecastItemKind::ScDeposit)
            .expect("sc cell");
        assert!(sc.placements.is_empty());
        assert_eq!(sc.figure, None);
    }
}
