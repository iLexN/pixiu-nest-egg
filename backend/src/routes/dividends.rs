use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use serde::Deserialize;

use super::{AppState, parse_order, parse_status};
use crate::error::{ApiError, ErrorBody};
use crate::models::{Dividend, DividendPatch, NewDividend};
use crate::store::{ReceivedFilter, dividends as store};

pub use crate::service::dividends::DividendSummaryResponse;

#[derive(Debug, Deserialize, utoipa::ToSchema, utoipa::IntoParams)]
pub struct ListQuery {
    pub market: Option<String>,
    pub stock_id: Option<i64>,
    /// `pending` (no received amount yet) or `received`.
    pub status: Option<String>,
    /// Restrict to dividends whose pay date falls in this year.
    pub year: Option<i32>,
    /// `asc` (default) or `desc`, by pay date.
    pub order: Option<String>,
}

#[utoipa::path(
    operation_id = "dividends_list",
    get,
    path = "/api/dividends",
    tag = "dividends",
    params(ListQuery),
    responses(
        (status = 200, description = "List dividend records", body = [Dividend]),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> Result<Json<Vec<Dividend>>, ApiError> {
    let received = parse_status(query.status.as_deref(), "pending", "received")?;
    let market = query
        .market
        .as_deref()
        .map(super::parse_market)
        .transpose()?;
    let order = parse_order(query.order.as_deref());
    store::list(
        &state.pool,
        market,
        query.stock_id,
        received.map(ReceivedFilter::from),
        query.year,
        order,
    )
    .await
    .map(Json)
    .map_err(ApiError::from)
}

#[utoipa::path(
    operation_id = "dividends_create",
    post,
    path = "/api/dividends",
    tag = "dividends",
    request_body = NewDividend,
    responses(
        (status = 201, description = "Dividend created with frozen holding/cost snapshots", body = Dividend),
        (status = 400, description = "Missing or invalid fields", body = ErrorBody),
        (status = 404, description = "Stock not found", body = ErrorBody),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    Json(body): Json<NewDividend>,
) -> Result<(StatusCode, Json<Dividend>), ApiError> {
    Ok((
        StatusCode::CREATED,
        Json(crate::service::dividends::create(&state.pool, &body).await?),
    ))
}

#[utoipa::path(
    operation_id = "dividends_update",
    patch,
    path = "/api/dividends/{id}",
    tag = "dividends",
    params(("id" = i64, Path, description = "Dividend id")),
    request_body = DividendPatch,
    responses(
        (status = 200, description = "Updated dividend (receipt lifecycle fields)", body = Dividend),
        (status = 400, description = "Missing or invalid fields", body = ErrorBody),
        (status = 404, description = "Dividend not found", body = ErrorBody),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(patch): Json<DividendPatch>,
) -> Result<Json<Dividend>, ApiError> {
    Ok(Json(
        crate::service::dividends::update(&state.pool, id, &patch).await?,
    ))
}

#[utoipa::path(
    operation_id = "dividends_remove",
    delete,
    path = "/api/dividends/{id}",
    tag = "dividends",
    params(("id" = i64, Path, description = "Dividend id")),
    responses(
        (status = 204, description = "Dividend deleted"),
        (status = 404, description = "Dividend not found", body = ErrorBody),
    )
)]
pub async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    crate::service::dividends::delete(&state.pool, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Every figure here is derived from the stored dividends on each read.
#[utoipa::path(
    operation_id = "dividends_summary",
    get,
    path = "/api/dividends/summary",
    tag = "dividends",
    params(ListQuery),
    responses(
        (status = 200, description = "Dividend totals and year rollups", body = DividendSummaryResponse),
    )
)]
pub async fn summary(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> Result<Json<DividendSummaryResponse>, ApiError> {
    let market = query
        .market
        .as_deref()
        .map(super::parse_market)
        .transpose()?;
    Ok(Json(
        crate::service::dividends::summary(&state.pool, market).await?,
    ))
}
