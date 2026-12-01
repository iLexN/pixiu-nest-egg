# Proposal

## Why

`prices.rs` still carries the two-adapter `apply` pipeline built for file import + Yahoo fetch — but file import was removed (`2026-11-30-remove-price-file-import`), leaving one producer. The remaining machinery is a hypothetical seam: `fetch_market_inner` maps `Stock → yahoo_symbol → RawPriceEntry`, then `apply` re-loads **both** markets' stock lists (queries the caller already paid) and re-resolves each symbol string back to the same stock. `unmatched`/`invalid` can only fire when the module's own normalization disagrees with itself, and `not_updated` is computed across both markets then filtered back to one. Deletion test: removing the resolution layer concentrates nothing — it just disappears.

## What Changes

- `fetch_market_inner` applies fetched prices directly by `stock.id`: collect `(stock, price)` pairs → one transaction of `set_price` → `record_market(market)` once if anything applied.
- Delete `apply`, `resolve`, `ApplyOutcome`, the second `load_stocks` pair, the per-market record loop, and the compute-then-filter `not_updated`; delete `models::trades::RawPriceEntry` (`pub(crate)`, internal-only).
- `PriceReport` schema unchanged: `unmatched` stays (always `[]`), `invalid` keeps the non-positive/non-finite fetched-price guard (the only `invalid` path that can fire), `not_updated` = stocks in the fetched market without a successful update (including fetch-failed ones, matching today's `failed`∩`not_updated` overlap), the all-failed → `not_updated.clear()` rule stays, `fx` unchanged.
- `prices.rs` stays a top-level module returning `ApiError` (the AGENTS layer rule names it explicitly); module doc rewritten for the direct pipeline.
- The two `apply_*` tests become `fetch_market_inner` tests covering the same behaviors (stored price, history rows, `not_updated` scoping, the bad-price `invalid`).

## Capabilities

### New Capabilities

_(None — pure refactor; `.openspec.yaml` sets `skip_specs: true`.)_

### Modified Capabilities

_(None — the `POST /api/stocks/prices/fetch` report content is unchanged for every reachable outcome.)_

## Impact

- **Backend**: `backend/src/prices.rs` (~120 lines of resolution machinery removed), `backend/src/models/trades.rs` (`RawPriceEntry` deleted). `RawPriceEntry`/`InvalidPriceEntry` imports shrink.
- **Queries per fetch**: drops the second `load_stocks` pair (2 queries) plus the wasted other-market scan.
- **Frontend / OpenAPI / DB**: No changes — `PriceReport` keeps `unmatched`/`invalid` fields (always empty/absent-from-render), so `pnpm gen:api` and `fmtPriceReport` are untouched.
