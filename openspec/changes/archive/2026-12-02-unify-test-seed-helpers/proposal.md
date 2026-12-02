# Proposal

## Why

The same test-fixture vocabulary is copied across ~13 `#[cfg(test)]` modules and `tests/common`: `seed_bank` in 7 files, `seed_month` in 5, `account_amount`/`this_month`/`seed_matured_unreceived` in 3, `seed_item`/`seed_dismissal`/`key_rows`/`suggestion_of`/`add_buy`/`seed_stock`/`item_count`/`history_rows`/`set_cash`-style broker helpers in 2–5, each with its own hard-coded INSERT column list. Schema changes to a seeded table (migration 0037's cash_accounts CHECK rebuild, the card-role change) force an edit in every copy; a stale copy silently drifts the fixture, not the code.

## What Changes

- New `backend/src/test_support.rs`, a `#[doc(hidden)] pub mod` compiled always so both inline `#[cfg(test)]` modules and `tests/` binaries can reach it. One signature per fixture concept; raw SQL stays, written once.
- Name collisions resolved by concept: `seed_matured_unreceived` → `seed_matured_deposit` / `seed_matured_bond`; the broker-cash helpers read `set_broker_cash` / `broker_cash_amount` / `broker_id`.
- Delete the local copies in `service/{deposits,bonds,dividends,trades,stocks,ibkr,summary,cash_movement,cash_accounts,yearly}`, `store/{months,ibkr,cash_accounts}`, `routes/{forecast,bonds,trades,overview}` test modules; each imports `crate::test_support::*`.
- `tests/common/mod.rs` drops `seed_cash`/`cash_amount`/`history_rows`/`history_count`/`ym_add`, re-exports `wealth_backend::test_support::*`, and call sites switch to the shared names (`seed_cash` → `seed_bank` with an explicit `is_default`).
- `service::months` re-exports `book::load_events` unconditionally (it is already a production `pub(crate)` fn used by `read.rs`; the `#[cfg(test)]` gate only hid it from `test_support`).
- Per-domain builders stay local: `new_*`/`body`/`validated`/`parity_*`/`empty_patch`/`forecast_input`, migration fixtures in `db.rs`, and one-off stored shapes (`seed_legacy_trade`, `routes/trades`' fixed-value `seed_trade`).

## Capabilities

### New Capabilities

_(None — pure refactor; `.openspec.yaml` sets `skip_specs: true`.)_

### Modified Capabilities

_(None — no runtime behavior, API, or spec-level behavior changes.)_

## Impact

- **New**: `backend/src/test_support.rs`; `pub mod test_support` in `backend/src/lib.rs`.
- **Test-only edits**: `service/` ×10 files, `store/` ×3, `routes/` ×4, `prices.rs`, `backend/tests/` (common + call sites in `deposits`, `months`, `receives`, `market_history`, `forecast`).
- **Production code**: one line — `#[cfg(test)]` removed from `service/months.rs`'s `pub(crate) use book::load_events`.
- **Frontend / API / DB / docs**: no changes.
