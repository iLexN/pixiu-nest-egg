//! Family deposits (家人 定期): the same registry and 收訖 lifecycle as
//! `deposits.rs`, but hard-isolated — this module must never credit a cash
//! row or record a month item, because family money is not the user's money.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use serde::Deserialize;

use super::{AppState, finite_or, parse_order, parse_received_at, parse_status};
use crate::error::{ApiError, ErrorBody};
use crate::models::{FamilyDeposit, FamilyDepositPatch, MpfNotePatch, NewFamilyDeposit};
use crate::store::{ReceivedFilter, family as store};

pub use crate::service::family::{FamilyDepositSummary, FamilyHolderSummary, HolderNoteResponse};

#[derive(Debug, Deserialize, utoipa::ToSchema, utoipa::IntoParams)]
pub struct ListQuery {
    /// `active` (not yet 收訖, even past end date) or `ended` (received).
    pub status: Option<String>,
    /// Restrict to one holder (exact match).
    pub holder: Option<String>,
    /// Restrict to deposits ending in this year.
    pub year: Option<i32>,
    /// `asc` (default) or `desc`, by end date.
    pub order: Option<String>,
}

#[utoipa::path(
    operation_id = "family_list",
    get,
    path = "/api/family/deposits",
    tag = "family",
    params(ListQuery),
    responses(
        (status = 200, description = "List family deposits", body = [FamilyDeposit]),
    )
)]
pub async fn list(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> Result<Json<Vec<FamilyDeposit>>, ApiError> {
    let received = parse_status(query.status.as_deref(), "active", "ended")?;
    let order = parse_order(query.order.as_deref());
    store::list(
        &state.pool,
        received.map(ReceivedFilter::from),
        query.holder.as_deref(),
        query.year,
        order,
    )
    .await
    .map(Json)
    .map_err(ApiError::from)
}

#[utoipa::path(
    operation_id = "family_create",
    post,
    path = "/api/family/deposits",
    tag = "family",
    request_body = NewFamilyDeposit,
    responses(
        (status = 201, description = "Family deposit created", body = FamilyDeposit),
        (status = 400, description = "Missing or invalid fields", body = ErrorBody),
    )
)]
pub async fn create(
    State(state): State<AppState>,
    Json(body): Json<NewFamilyDeposit>,
) -> Result<(StatusCode, Json<FamilyDeposit>), ApiError> {
    Ok((
        StatusCode::CREATED,
        Json(crate::service::family::create(&state.pool, &body).await?),
    ))
}

#[utoipa::path(
    operation_id = "family_update",
    patch,
    path = "/api/family/deposits/{id}",
    tag = "family",
    params(("id" = i64, Path, description = "Family deposit id")),
    request_body = FamilyDepositPatch,
    responses(
        (status = 200, description = "Updated family deposit", body = FamilyDeposit),
        (status = 400, description = "Missing or invalid fields", body = ErrorBody),
        (status = 404, description = "Family deposit not found", body = ErrorBody),
    )
)]
pub async fn update(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(patch): Json<FamilyDepositPatch>,
) -> Result<Json<FamilyDeposit>, ApiError> {
    Ok(Json(
        crate::service::family::update(&state.pool, id, &patch).await?,
    ))
}

#[utoipa::path(
    operation_id = "family_remove",
    delete,
    path = "/api/family/deposits/{id}",
    tag = "family",
    params(("id" = i64, Path, description = "Family deposit id")),
    responses(
        (status = 204, description = "Family deposit deleted"),
        (status = 404, description = "Family deposit not found", body = ErrorBody),
    )
)]
pub async fn remove(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    crate::service::family::remove(&state.pool, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, utoipa::ToSchema, utoipa::IntoParams)]
pub struct ReceiveFamilyDeposit {
    /// 收訖日 (`YYYY-MM-DD`); defaults to today.
    pub received_at: Option<String>,
    /// Corrects the stored interest to the amount actually received.
    pub interest: Option<f64>,
}

/// 收訖: mark the deposit received and optionally correct the interest — no
/// cash credit and no month item; family money never enters the ledger.
#[utoipa::path(
    operation_id = "family_receive",
    post,
    path = "/api/family/deposits/{id}/receive",
    tag = "family",
    params(("id" = i64, Path, description = "Family deposit id")),
    request_body = ReceiveFamilyDeposit,
    responses(
        (status = 200, description = "Family deposit marked 收訖 (no side effects)", body = FamilyDeposit),
        (status = 400, description = "Missing or invalid fields", body = ErrorBody),
        (status = 404, description = "Family deposit not found", body = ErrorBody),
        (status = 409, description = "Family deposit already received", body = ErrorBody),
    )
)]
pub async fn receive(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(body): Json<ReceiveFamilyDeposit>,
) -> Result<Json<FamilyDeposit>, ApiError> {
    let existing = store::load_one(&state.pool, id).await?;
    let received_at = parse_received_at(body.received_at.as_deref())?;
    let interest = finite_or("interest", body.interest, existing.interest)?;

    Ok(Json(
        crate::service::family::mark_received(
            &state.pool,
            id,
            &crate::service::family::ReceiveInput {
                received_at,
                interest,
            },
        )
        .await?,
    ))
}

/// `PUT /family/holders/:holder/note` — an empty or `null` note clears it.
#[utoipa::path(
    operation_id = "family_update_note",
    put,
    path = "/api/family/holders/{holder}/note",
    tag = "family",
    params(("holder" = String, Path, description = "Holder name")),
    request_body = MpfNotePatch,
    responses(
        (status = 200, description = "Stored holder note (null clears it)", body = HolderNoteResponse),
    )
)]
pub async fn update_note(
    State(state): State<AppState>,
    Path(holder): Path<String>,
    Json(body): Json<MpfNotePatch>,
) -> Result<Json<HolderNoteResponse>, ApiError> {
    Ok(Json(
        crate::service::family::set_note(&state.pool, &holder, body.note.as_deref()).await?,
    ))
}

/// Every figure here is derived from the stored family deposits on each read.
#[utoipa::path(
    operation_id = "family_summary",
    get,
    path = "/api/family/deposits/summary",
    tag = "family",
    responses(
        (status = 200, description = "Per-holder family deposit summary", body = FamilyDepositSummary),
    )
)]
pub async fn summary(
    State(state): State<AppState>,
) -> Result<Json<FamilyDepositSummary>, ApiError> {
    Ok(Json(crate::service::family::summary(&state.pool).await?))
}
