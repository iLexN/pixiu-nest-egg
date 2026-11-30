# Tasks

## 1. 股票 write module (`service::stocks`)

- [x] 1.1 Create `backend/src/service/stocks.rs` (exported from `backend/src/service/mod.rs`) with `resolve` (moved from `service::trades::resolve_stock`), `create`, `update` (reusing `crate::patch::{merge_num, merge_text}`), `reorder`, and `remove`, running post-commit `service::summary::record_market` inside `create`, `update`, and `remove`; update `backend/src/routes/stocks.rs` (deleting its three private patch helpers) and `backend/src/routes/mod.rs` (`resolve_stock` delegates to `service::stocks::resolve`); verify `cargo test --test stocks` passes.
- [x] 1.2 Add inline service tests in `backend/src/service/stocks.rs` covering `create` (defaults, blank code validation, duplicate conflict, `price_updated_at` set/unset, records history), `update` (rename + conflict, `price_updated_at` stamp/clear/preserve, optional text/num merge, records history), `reorder` (valid full set, partial/duplicate/wrong-market rejected), `remove` (clean delete + records history, trade/dividend delete guard conflict, `NotFound`), and `resolve` (by id, by market+code, missing); verify `cargo test -p wealth-backend service::stocks` passes.

## 2. Enclose `record_market` in `service::trades`

- [x] 2.1 Fold post-commit `service::summary::record_market` into `service::trades::{create, update, remove}`, change `service::trades::remove` to load the trade first (`NotFound` when missing) and return `Result<(), ServiceError>`, remove all three `record_market` calls from `backend/src/routes/trades.rs` (slimming `remove` to a 1-line delegate), and narrow `service::summary::record_market` to `pub(crate)`; verify `cargo test --test trades` and `cargo test --test market_history` pass.
- [x] 2.2 Update existing `service::trades` `remove` tests for `Result<(), ServiceError>` and add inline tests verifying `create`, `update`, and `remove` record `market_history` directly through `service::trades` (plus `NotFound` on missing id); verify `cargo test -p wealth-backend service::trades` passes.

## 3. Verification

- [x] 3.1 Run `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `cargo fmt --check`, confirm zero `record_market` references remain in `backend/src/routes/`, and restart the detached `wealth-backend` server on `http://127.0.0.1:8787` verifying an API endpoint answers.

## Workflow follow-up

- Archive the change with `openspec-archive-change` once implementation and verification pass.
