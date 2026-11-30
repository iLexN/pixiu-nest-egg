# Tasks

## 1. Backend removal

- [x] 1.1 Delete `backend/src/bin/import_prices.rs`; verify `cargo build --bins` compiles
- [x] 1.2 Remove the `upload_prices` handler and its `#[utoipa::path]` from `backend/src/routes/stocks.rs`, unregister it in `backend/src/routes/mod.rs`, and drop `("/api/stocks/prices", "post")` from `openapi_documents_every_api_operation`; verify that test passes
- [x] 1.3 In `backend/src/prices.rs` remove `parse` and `PriceUpload`, change `apply` to take `&[RawPriceEntry]` and return `ApplyOutcome`, update the `fetch_market_inner` call site, and rewrite the module header + the CLI comment; delete `parse_rejects_malformed_bodies` and rework the `apply_*` tests to build `RawPriceEntry` values directly; verify `cargo test prices` passes
- [x] 1.4 Verify `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` are clean

## 2. Frontend removal

- [x] 2.1 Remove `api.uploadPrices` from `frontend/src/api.ts` and the `匯入現價 JSON` button, hidden file input, `priceFileInput`, `uploadMessage`, `onPriceFile`, and `fmtPriceReport` import from `frontend/src/views/SummaryView.vue`
- [x] 2.2 Run `pnpm gen:api` to regenerate `frontend/src/api-types.ts` without `/api/stocks/prices`; verify `pnpm exec vue-tsc --noEmit` and `pnpm build` pass

## 3. Data file and docs

- [x] 3.1 Delete `current-price.json` from the repo root; verify it is gone and not referenced outside `openspec/changes/archive/`
- [x] 3.2 Update `docs/stocks.md`: remove the "Bulk-update 現價 from a price file" section, fix the `prices::apply` mention in the history paragraph, and reword the fetch section's "same pipeline as a price file" phrasing
- [x] 3.3 Update `README.md`: drop `import_prices` from the 工具 row and remove its command example
- [x] 3.4 Update `AGENTS.md`: remove the "Bulk price import" section and reword the layer-rules parenthetical that cites `import_prices` (the `ApiError` exception for `prices.rs` stays)
- [x] 3.5 Update `docs/adr/0001-local-single-user-scope.md`: remove the two `import_prices` mentions so stored prices come from manual entry or the Yahoo fetch
- [x] 3.6 Update `GLOSSARY.md`: fix the 現價 entry so its origins are manual entry or a user-triggered Yahoo fetch (it currently claims no market-data feed exists)

## 4. Verify

- [x] 4.1 Run the full gate: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, `cd frontend && pnpm build && pnpm exec vue-tsc --noEmit` — all clean
- [x] 4.2 Restart the backend per AGENTS.md (`lsof -ti :8787 | xargs kill`, then `nohup cargo run -p wealth-backend --bin wealth-backend`); verify `POST /api/stocks/prices` 404s, `POST /api/stocks/prices/fetch` is listed at `http://127.0.0.1:8787/scalar`, and a repo-wide grep for `import_prices`/`current-price`/`uploadPrices` hits only `openspec/changes/archive/`
