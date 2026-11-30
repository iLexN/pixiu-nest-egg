use axum::Json;
use axum::extract::{Path, Query, State};
use serde::Deserialize;

use super::{AppState, parse_market};
use crate::error::{ApiError, ErrorBody};
use crate::models::YearlyPatch;
use crate::service::yearly::{YearlyResponse, build};

#[derive(Debug, Deserialize, utoipa::ToSchema, utoipa::IntoParams)]
pub struct YearlyQuery {
    pub market: String,
}

#[utoipa::path(
    operation_id = "yearly_list",
    get,
    path = "/api/summary/yearly",
    tag = "summary",
    params(YearlyQuery),
    responses(
        (status = 200, description = "Per-year rollup for one market", body = YearlyResponse),
        (status = 400, description = "Invalid market", body = ErrorBody),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    Query(query): Query<YearlyQuery>,
) -> Result<Json<YearlyResponse>, ApiError> {
    let market = parse_market(&query.market)?;
    Ok(Json(build(&state.pool, market).await?))
}

#[utoipa::path(
    operation_id = "yearly_update",
    patch,
    path = "/api/summary/yearly/{market}/{year}",
    tag = "summary",
    params(
        ("market" = String, Path, description = "HK or US"),
        ("year" = i32, Path, description = "Snapshot year"),
    ),
    request_body = YearlyPatch,
    responses(
        (status = 200, description = "Upserted or cleared year snapshot", body = crate::models::YearSnapshot),
        (status = 400, description = "Invalid market, year, or figure", body = ErrorBody),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    Path((market, year)): Path<(String, i32)>,
    Json(patch): Json<YearlyPatch>,
) -> Result<Json<crate::models::YearSnapshot>, ApiError> {
    let market = parse_market(&market)?;
    Ok(Json(
        crate::service::yearly::update(&state.pool, market, year, &patch).await?,
    ))
}

/// Freeze the year: store the currently computed cumulative 成本 and the
/// live 總市值 as the snapshot. `invested` is left untouched.
#[utoipa::path(
    operation_id = "yearly_freeze",
    post,
    path = "/api/summary/yearly/{market}/{year}/freeze",
    tag = "summary",
    params(
        ("market" = String, Path, description = "HK or US"),
        ("year" = i32, Path, description = "Snapshot year"),
    ),
    responses(
        (status = 200, description = "Snapshot frozen at computed cost and live market value", body = crate::models::YearSnapshot),
        (status = 400, description = "Invalid market or year", body = ErrorBody),
    )
)]
pub async fn freeze(
    State(state): State<AppState>,
    Path((market, year)): Path<(String, i32)>,
) -> Result<Json<crate::models::YearSnapshot>, ApiError> {
    let market = parse_market(&market)?;
    Ok(Json(
        crate::service::yearly::freeze(&state.pool, market, year).await?,
    ))
}
