# Tasks

## 1. Collapse the apply pipeline

- [x] 1.1 In `backend/src/prices.rs`, fold the price write into `fetch_market_inner`: collect `(stock, rounded_price)` pairs, skip non-finite/non-positive prices into `invalid`, then one transaction of `store::stocks::set_price` per pair, commit, and `record_market(pool, market)` once when anything applied. Verify: `cargo test prices` passes with the fetch tests unchanged.
- [x] 1.2 Compute `not_updated` directly as the fetched market's stocks without an applied update (fetch-failed stocks stay listed, all-failed → cleared, same rules as today). Verify: `fetch_inner_reports_failures_and_scopes_not_updated` still passes.
- [x] 1.3 Delete `apply`, `resolve`, `ApplyOutcome`, `models::trades::RawPriceEntry`, and their imports; rewrite the module doc for the direct pipeline. Verify: `cargo build` clean, `rg 'RawPriceEntry|ApplyOutcome'` returns nothing.

## 2. Tests

- [x] 2.1 Rewrite `apply_resolves_reports_and_updates` and `apply_records_history_for_every_updated_market` as `fetch_market_inner` tests covering stored prices, `market_history` rows, the bad-price `invalid` entry, and `not_updated` scoping. Verify: `cargo test prices` green with equivalent assertions.

## 3. Verify + restart

- [x] 3.1 `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` — all green; `pnpm build`/`vue-tsc` untouched (no frontend changes). Restart the backend per AGENTS and confirm `POST /api/stocks/prices/fetch` answers on the live DB.

## Workflow follow-up

- Archive the change after verification (`openspec archive`; `skip_specs: true` — no delta sync).
