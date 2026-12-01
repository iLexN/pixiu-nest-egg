# Tasks

## 1. `calc::parse_ym`

- [x] 1.1 Add `pub fn parse_ym(ym: &str) -> Result<chrono::NaiveDate, FieldError>` to `backend/src/calc/mod.rs` beside `parse_month`, moving the len-7 → `-01` / `%Y-%m-%d` / `day()==1` logic and emitting `FieldError::new("ym", "month must be in YYYY-MM form")`. Verify: `cargo build` clean.

## 2. Collapse the twins

- [x] 2.1 `routes/mod.rs`: `parse_ym` delegates to `calc::parse_ym` (wrap `FieldError` in `ApiError::Validation`); delete `resolve_stock`. Verify: `cargo build` clean.
- [x] 2.2 `routes/trades.rs`: drop `resolve_stock` from the `super::` import; `create` calls `crate::service::stocks::resolve_field(&state.pool, body.stock_id, body.market, body.code.as_deref()).await?`. Verify: `cargo build` clean.
- [x] 2.3 `service/forecast.rs`: private `parse_ym` delegates to `calc::parse_ym` (wrap in `ServiceError::Validation`); `validate_return_month` unchanged. Verify: `cargo build` clean.

## 3. Verify + restart

- [x] 3.1 `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` — all green; check `docs/` for any mention of the deleted helpers and fix if stale. Restart the backend per AGENTS and confirm `GET /api/months` and `POST /api/trades` (bad stock → 400 with `stock_id`/`code` field) answer on the live DB.

## Workflow follow-up

- Archive the change after verification (`openspec archive`; `skip_specs: true` — no delta sync).
