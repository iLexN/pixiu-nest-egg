//! `GET /api/assessment`: the 評估 rule layer's one read-only page read.

use axum::Json;
use axum::extract::State;
use axum::response::IntoResponse;

use super::AppState;
use crate::error::ApiError;
pub use crate::service::assessment::AssessmentResponse;

/// The fired 評估 cards, in display order; empty reads render the page's
/// all-clear line.
#[utoipa::path(
    operation_id = "assessment",
    get,
    path = "/api/assessment",
    tag = "assessment",
    responses(
        (status = 200, description = "The fired assessments in display order", body = AssessmentResponse),
    )
)]
pub async fn assessment(State(state): State<AppState>) -> Result<impl IntoResponse, ApiError> {
    let response = crate::service::assessment::build(&state.pool).await?;
    Ok(Json(response))
}
