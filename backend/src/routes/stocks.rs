use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use serde::Deserialize;

use super::{AppState, parse_market};
use crate::error::{ApiError, ErrorBody};
use crate::models::{Market, NewStock, PriceReport, Stock, StockPatch};
use crate::prices;
use crate::store::stocks as store;

#[derive(Debug, Deserialize, utoipa::ToSchema, utoipa::IntoParams)]
pub struct ListQuery {
    pub market: Option<String>,
}

#[utoipa::path(
    operation_id = "stocks_list",
    get,
    path = "/api/stocks",
    tag = "stocks",
    params(ListQuery),
    responses(
        (status = 200, description = "List stocks, optionally filtered by market", body = [Stock]),
        (status = 400, description = "Invalid market", body = ErrorBody),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> Result<Json<Vec<Stock>>, ApiError> {
    let market = query.market.as_deref().map(parse_market).transpose()?;
    Ok(Json(store::load_stocks(&state.pool, market).await?))
}

#[utoipa::path(
    operation_id = "stocks_create",
    post,
    path = "/api/stocks",
    tag = "stocks",
    request_body = NewStock,
    responses(
        (status = 201, description = "Stock created", body = Stock),
        (status = 400, description = "Missing or invalid fields", body = ErrorBody),
        (status = 409, description = "Stock code already exists in market", body = ErrorBody),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    Json(body): Json<NewStock>,
) -> Result<(StatusCode, Json<Stock>), ApiError> {
    Ok((
        StatusCode::CREATED,
        Json(crate::service::stocks::create(&state.pool, &body).await?),
    ))
}

#[derive(Debug, Deserialize, utoipa::ToSchema, utoipa::IntoParams)]
pub struct ReorderRequest {
    pub market: String,
    pub stock_ids: Vec<i64>,
}

/// Persist a complete ordering for one market. Requiring every stock prevents a
/// partial drag/drop request from silently dropping rows from the saved order.
#[utoipa::path(
    operation_id = "stocks_reorder",
    post,
    path = "/api/stocks/order",
    tag = "stocks",
    request_body = ReorderRequest,
    responses(
        (status = 200, description = "Stocks in the new saved order", body = [Stock]),
        (status = 400, description = "Id list is not the complete market set", body = ErrorBody),
    )
)]
pub async fn reorder(
    State(state): State<AppState>,
    Json(body): Json<ReorderRequest>,
) -> Result<Json<Vec<Stock>>, ApiError> {
    let market = parse_market(&body.market)?;
    Ok(Json(
        crate::service::stocks::reorder(&state.pool, market, &body.stock_ids).await?,
    ))
}

#[utoipa::path(
    operation_id = "stocks_update",
    patch,
    path = "/api/stocks/{id}",
    tag = "stocks",
    params(("id" = i64, Path, description = "Stock id")),
    request_body = StockPatch,
    responses(
        (status = 200, description = "Updated stock", body = Stock),
        (status = 400, description = "Missing or invalid fields", body = ErrorBody),
        (status = 404, description = "Stock not found", body = ErrorBody),
        (status = 409, description = "Stock code already exists in market", body = ErrorBody),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(patch): Json<StockPatch>,
) -> Result<Json<Stock>, ApiError> {
    Ok(Json(
        crate::service::stocks::update(&state.pool, id, &patch).await?,
    ))
}

/// Bulk 現價 update from a `current-price.json` body. Takes the raw file text
/// so parse errors surface as a normal validation response.
#[utoipa::path(
    operation_id = "stocks_upload_prices",
    post,
    path = "/api/stocks/prices",
    tag = "stocks",
    request_body(
        content = String,
        content_type = "text/plain",
        description = "Raw current-price.json text: {\"stocks\": [{\"symbol\", \"price\"}]}",
    ),
    responses(
        (status = 200, description = "Bulk price update report", body = PriceReport),
        (status = 400, description = "File could not be parsed", body = ErrorBody),
    )
)]
pub async fn upload_prices(
    State(state): State<AppState>,
    body: String,
) -> Result<Json<PriceReport>, ApiError> {
    let upload = prices::parse(&body)?;
    Ok(Json(prices::apply(&state.pool, upload).await?))
}

#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct FetchRequest {
    pub market: Market,
}

/// Fetch the latest Yahoo Finance price for every stock in one market and
/// apply it through the same pipeline as a price-file upload.
#[utoipa::path(
    operation_id = "stocks_fetch_prices",
    post,
    path = "/api/stocks/prices/fetch",
    tag = "stocks",
    request_body = FetchRequest,
    responses(
        (status = 200, description = "Price fetch report", body = PriceReport),
        (status = 400, description = "Missing or invalid fields", body = ErrorBody),
    )
)]
pub async fn fetch_prices(
    State(state): State<AppState>,
    Json(body): Json<FetchRequest>,
) -> Result<Json<PriceReport>, ApiError> {
    Ok(Json(prices::fetch_market(&state.pool, body.market).await?))
}

#[utoipa::path(
    operation_id = "stocks_remove",
    delete,
    path = "/api/stocks/{id}",
    tag = "stocks",
    params(("id" = i64, Path, description = "Stock id")),
    responses(
        (status = 204, description = "Stock deleted"),
        (status = 404, description = "Stock not found", body = ErrorBody),
        (status = 409, description = "Stock still has trades or dividends", body = ErrorBody),
    )
)]
pub async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    crate::service::stocks::remove(&state.pool, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
