use axum::Json;
use axum::extract::{Path, State};

use super::AppState;
use crate::error::{ApiError, ErrorBody};
use crate::models::{FxRate, FxRateEntry, FxRatePatch};
use crate::store::fx;

#[utoipa::path(
    operation_id = "fx_list",
    get,
    path = "/api/fx-rates",
    tag = "fx",
    responses(
        (status = 200, description = "Stored exchange rates to HKD", body = [FxRate]),
    )
)]
pub async fn list(State(state): State<AppState>) -> Result<Json<Vec<FxRate>>, ApiError> {
    Ok(Json(fx::list(&state.pool).await?))
}

/// Only `USD` exists in `fx_rates`; a number stores the rate and `null`
/// clears the row so every HKD-priced total drops out of the responses.
#[utoipa::path(
    operation_id = "fx_update",
    patch,
    path = "/api/fx-rates/{currency}",
    tag = "fx",
    params(("currency" = String, Path, description = "Rate currency; only USD is supported")),
    request_body = FxRatePatch,
    responses(
        (status = 200, description = "The stored or cleared rate", body = FxRateEntry),
        (status = 400, description = "Unsupported currency or invalid rate", body = ErrorBody),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    Path(currency): Path<String>,
    Json(patch): Json<FxRatePatch>,
) -> Result<Json<FxRateEntry>, ApiError> {
    Ok(Json(
        crate::service::settings::set_fx_rate(&state.pool, &currency, patch.rate).await?,
    ))
}
