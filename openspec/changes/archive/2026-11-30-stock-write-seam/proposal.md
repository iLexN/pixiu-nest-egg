# Proposal

## Why

股票 is the only domain without a write module in `backend/src/service/`: `routes/stocks.rs` currently owns code trimming, per-market uniqueness, `price_updated_at` timestamping, reorder completeness validation, trade/dividend delete guards, and its own private copy of `crate::patch`. Meanwhile `service::summary::record_market` is an opt-in post-commit call repeated across six route handlers (`routes/stocks.rs` ×3, `routes/trades.rs` ×3), making ADR-0007 (history recorded on write) convention rather than structure.

## What Changes

- Add `backend/src/service/stocks.rs` (`create`, `update`, `reorder`, `remove`, plus `resolve` moved from `service::trades::resolve_stock`) owning every 股票 write invariant and reusing `crate::patch`.
- Fold post-commit `service::summary::record_market` inside `service::stocks::{create, update, remove}` and `service::trades::{create, update, remove}` so HTTP adapters in `routes/` never call `record_market` directly.
- Change `service::trades::remove` to return `Result<(), ServiceError>` (`NotFound` when missing) so it loads the trade's `market` and records history itself instead of making `routes/trades.rs::remove` pre-load `market`.
- Narrow `service::summary::record_market` to `pub(crate)` (called by `service::stocks`, `service::trades`, and `crate::prices::apply`).
- Delete the three private patch helpers (`trimmed`, `patched_optional`, `patched_trimmed`) from `routes/stocks.rs` and slim `routes/stocks.rs` and `routes/trades.rs` to thin HTTP adapters.
- Keep `backend/src/prices.rs` in place and leave non-stock PATCH-merge extractions (`routes/trades.rs::update`, `routes/dividends.rs::update`, etc.) for a separate change.

## Capabilities

### New Capabilities

_(None — pure refactor; `.openspec.yaml` sets `skip_specs: true`.)_

### Modified Capabilities

_(None — all HTTP contracts, status codes, responses, and `market_history` semantics remain unchanged.)_

## Impact

- **Backend service**: new `backend/src/service/stocks.rs` (wired in `backend/src/service/mod.rs`), `backend/src/service/trades.rs` (`resolve_stock` moved out, `create`/`update`/`remove` record history, `remove` returns `Result<(), ServiceError>`), `backend/src/service/summary.rs` (`record_market` narrowed to `pub(crate)`).
- **Backend routes**: `backend/src/routes/stocks.rs`, `backend/src/routes/trades.rs`, `backend/src/routes/mod.rs` (`resolve_stock` delegates to `service::stocks::resolve`).
- **Frontend / OpenAPI / DB**: No changes.
