use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use super::AppState;
use crate::error::{ApiError, ErrorBody};
use crate::models::{MpfAccount, MpfAccountPatch, MpfHistoryRow, MpfNotePatch, NewMpfAccount};

pub use crate::service::mpf::MpfResponse;

#[utoipa::path(
    operation_id = "mpf_overview",
    get,
    path = "/api/mpf",
    tag = "mpf",
    responses(
        (status = 200, description = "MPF accounts with derived figures, note, totals, and history years", body = MpfResponse),
    )
)]
pub async fn overview(State(state): State<AppState>) -> Result<Json<MpfResponse>, ApiError> {
    Ok(Json(crate::service::mpf::overview(&state.pool).await?))
}

#[derive(Debug, Deserialize, utoipa::ToSchema, utoipa::IntoParams)]
pub struct HistoryQuery {
    /// The year to list (required).
    pub year: i32,
    /// Restrict to one account.
    pub account_id: Option<i64>,
}

#[utoipa::path(
    operation_id = "mpf_history",
    get,
    path = "/api/mpf/history",
    tag = "mpf",
    params(HistoryQuery),
    responses(
        (status = 200, description = "MPF history rows for the year, newest first", body = [MpfHistoryRow]),
        (status = 404, description = "MPF account not found", body = ErrorBody),
    )
)]
pub async fn history(
    State(state): State<AppState>,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<Vec<MpfHistoryRow>>, ApiError> {
    Ok(Json(
        crate::service::mpf::history(&state.pool, query.year, query.account_id).await?,
    ))
}

#[utoipa::path(
    operation_id = "mpf_create",
    post,
    path = "/api/mpf/accounts",
    tag = "mpf",
    request_body = NewMpfAccount,
    responses(
        (status = 201, description = "MPF account created", body = MpfAccount),
        (status = 400, description = "Missing or invalid fields", body = ErrorBody),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    Json(body): Json<NewMpfAccount>,
) -> Result<(StatusCode, Json<MpfAccount>), ApiError> {
    let account = crate::service::mpf::create(&state.pool, &body).await?;
    Ok((StatusCode::CREATED, Json(account)))
}

#[utoipa::path(
    operation_id = "mpf_update",
    patch,
    path = "/api/mpf/accounts/{id}",
    tag = "mpf",
    params(("id" = i64, Path, description = "MPF account id")),
    request_body = MpfAccountPatch,
    responses(
        (status = 200, description = "Updated MPF account (a balance update also records history)", body = MpfAccount),
        (status = 400, description = "Missing or invalid fields", body = ErrorBody),
        (status = 404, description = "MPF account not found", body = ErrorBody),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(patch): Json<MpfAccountPatch>,
) -> Result<Json<MpfAccount>, ApiError> {
    Ok(Json(
        crate::service::mpf::update(&state.pool, id, &patch).await?,
    ))
}

/// An account with history rows is refused so the record never loses its past.
#[utoipa::path(
    operation_id = "mpf_remove",
    delete,
    path = "/api/mpf/accounts/{id}",
    tag = "mpf",
    params(("id" = i64, Path, description = "MPF account id")),
    responses(
        (status = 204, description = "MPF account and its history deleted"),
        (status = 404, description = "MPF account not found", body = ErrorBody),
    )
)]
pub async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    crate::service::mpf::remove(&state.pool, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct NoteResponse {
    pub note: Option<String>,
}

#[utoipa::path(
    operation_id = "mpf_update_note",
    patch,
    path = "/api/mpf/note",
    tag = "mpf",
    request_body = MpfNotePatch,
    responses(
        (status = 200, description = "Stored MPF page note (null clears it)", body = NoteResponse),
    )
)]
pub async fn update_note(
    State(state): State<AppState>,
    Json(body): Json<MpfNotePatch>,
) -> Result<Json<NoteResponse>, ApiError> {
    Ok(Json(NoteResponse {
        note: crate::service::mpf::set_note(&state.pool, body.note.as_deref()).await?,
    }))
}

/// Deleting a stale row recomputes last-month/max without it on next read.
#[utoipa::path(
    operation_id = "mpf_remove_history",
    delete,
    path = "/api/mpf/history/{id}",
    tag = "mpf",
    params(("id" = i64, Path, description = "History row id")),
    responses(
        (status = 204, description = "History row deleted"),
        (status = 404, description = "History row not found", body = ErrorBody),
    )
)]
pub async fn remove_history(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    crate::service::mpf::remove_history(&state.pool, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connect_memory;

    #[tokio::test]
    async fn history_rejects_a_missing_or_malformed_year() {
        let pool = connect_memory().await.expect("memory db");
        let (router, _api) = crate::routes::api_router(AppState { pool });
        for uri in ["/api/mpf/history", "/api/mpf/history?year=abc"] {
            let response = tower::ServiceExt::oneshot(
                router.clone(),
                axum::http::Request::builder()
                    .uri(uri)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .expect("response");
            assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{uri}");
        }
    }
}
