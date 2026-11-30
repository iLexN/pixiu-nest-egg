# Proposal

## Why

The user-triggered Yahoo Finance fetch (`更新現價`, shipped in `2026-11-26-fetch-live-prices`) has replaced the JSON price-file workflow — the fetch now covers every stock the file used to carry, and the file path is unused. Keeping it means maintaining a dead button, a dead endpoint, and a dead CLI. The fetch change's design anticipated this: "the manual path stays intact (it may be retired later as a separate change)." This is that change.

## What Changes

- Remove the `匯入現價 JSON` file-picker button and upload handling from `SummaryView.vue`.
- **BREAKING**: Remove `POST /api/stocks/prices` (the `upload_prices` route) — the endpoint has no remaining caller.
- Remove the `import_prices` CLI bin (`backend/src/bin/import_prices.rs`).
- Remove `prices::parse` and the `PriceUpload` struct; `prices::apply` becomes a private `&[RawPriceEntry] -> ApplyOutcome` (its only caller, `fetch_market_inner`, already builds entries itself and composes the public `PriceReport`).
- Delete the repo-root `current-price.json` input file.
- Update docs (`docs/stocks.md`, `README.md`, `AGENTS.md`, `docs/adr/0001-local-single-user-scope.md`) and `GLOSSARY.md` (the 現價 entry still claims no market-data feed exists).

No bulk-import fallback is kept: per-stock manual 現價 entry is the fallback when a fetch fails, and the feature remains recoverable from git history.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `stock-portfolio-summary`: remove the "Bulk 現價 update from a price file", "Price-file symbol resolution", and "Price-file upload report" requirements; drop price-file upload from the 現價 origins in "Manually entered market data"; reword "Yahoo Finance price fetch" and the bulk-update history scenario so they no longer reference a price file.

## Impact

- `backend/src/prices.rs` — loses `parse`/`PriceUpload`; `apply` signature changes; fetch path and `record_market` writes unchanged.
- `backend/src/routes/stocks.rs`, `backend/src/routes/mod.rs` — route and OpenAPI pin-list entry removed.
- `frontend/src/views/SummaryView.vue`, `frontend/src/api.ts`, regenerated `frontend/src/api-types.ts`.
- `current-price.json` deleted.
- `manual_price`/`price_updated_at` columns, `PriceReport` and friends, and `fmtPriceReport` are untouched — the fetch path still uses them.
