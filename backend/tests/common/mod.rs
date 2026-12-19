//! Shared helpers for the HTTP-surface integration tests: app wiring,
//! request/response plumbing, seeded rows, and entity creators. Tests live in
//! the per-domain `tests/*.rs` binaries; helpers live here only.
// Each binary compiles this module fresh and uses a subset — dead code is
// expected, not drift.
#![allow(dead_code, reason = "each tests/ binary uses a different subset")]

use axum::body::Body;
use axum::http::Request;
use http_body_util::BodyExt;
use tower::ServiceExt;
use wealth_backend::db;
use wealth_backend::routes::{AppState, api_router};

pub(crate) use axum::Router;
pub(crate) use axum::http::StatusCode;
pub(crate) use serde_json::{Value, json};
pub(crate) use wealth_backend::test_support::*;

pub(crate) async fn app() -> Router {
    app_with_pool().await.0
}

pub(crate) async fn app_with_pool() -> (Router, sqlx::SqlitePool) {
    let pool = db::connect_memory().await.expect("in-memory database");
    // Route paths already carry the /api prefix.
    let (api, _openapi) = api_router(AppState { pool: pool.clone() });
    (Router::new().merge(api), pool)
}

/// A 活期 bank row seeded directly; 'HS' is flagged the receipt default,
/// matching the migrated production data.
pub(crate) async fn seed_cash(pool: &sqlx::SqlitePool, label: &str, amount: f64) -> i64 {
    seed_bank(pool, label, amount, IsDefault::from(label == "HS")).await
}

pub(crate) async fn send(
    app: &Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let request = Request::builder().method(method).uri(uri);
    let request = match body {
        Some(body) => request
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .expect("request"),
        None => request.body(Body::empty()).expect("request"),
    };
    let response = app.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("json body")
    };
    (status, value)
}

pub(crate) async fn create_stock(
    app: &Router,
    market: &str,
    code: &str,
    sector: Option<&str>,
) -> i64 {
    let (status, body) = send(
        app,
        "POST",
        "/api/stocks",
        Some(json!({ "market": market, "code": code, "sector": sector })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {body}");
    body["id"].as_i64().expect("stock id")
}

pub(crate) fn approx(value: &Value, expected: f64) {
    let actual = value
        .as_f64()
        .unwrap_or_else(|| panic!("not a number: {value}"));
    assert!(
        (actual - expected).abs() <= 1e-6 * actual.abs().max(expected.abs()).max(1.0),
        "expected {expected}, got {actual}"
    );
}

pub(crate) async fn create_deposit(app: &Router, body: Value) -> Value {
    let (status, body) = send(app, "POST", "/api/deposits", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "body = {body}");
    body
}

pub(crate) async fn create_buy(app: &Router, stock_id: i64, date: &str, shares: f64, total: f64) {
    let (status, body) = send(
        app,
        "POST",
        "/api/trades",
        Some(json!({
            "stock_id": stock_id, "trade_type": "BUY", "trade_date": date,
            "shares": shares, "unit_price": 1.0, "total": total
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {body}");
}

pub(crate) async fn create_family_deposit(app: &Router, body: Value) -> Value {
    let (status, body) = send(app, "POST", "/api/family/deposits", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "body = {body}");
    body
}

pub(crate) async fn set_price(app: &Router, stock_id: i64, price: f64) {
    let (status, body) = send(
        app,
        "PATCH",
        &format!("/api/stocks/{stock_id}"),
        Some(json!({ "manual_price": price })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "body = {body}");
}

pub(crate) async fn buy_trade(app: &Router, stock_id: i64, shares: f64, total: f64) -> i64 {
    let (status, body) = send(
        app,
        "POST",
        "/api/trades",
        Some(json!({
            "stock_id": stock_id, "trade_type": "BUY", "trade_date": "2026-01-05",
            "shares": shares, "unit_price": total / shares, "total": total
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "body = {body}");
    body["id"].as_i64().expect("trade id")
}
