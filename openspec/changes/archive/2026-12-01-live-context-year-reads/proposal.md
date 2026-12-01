# Proposal

## Why

`service::wealth::LiveContext` + `build_with_ctx` is the shared read seam for 總覽 and 預測, but the seam stops one level deep: `overview::build_with_ctx` calls `year_review::build(pool)`, which opens a **second** `MonthBook` (re-running `live_totals` → `totals_input`, ~16 queries) and calls `yearly::build` twice; each `yearly::build` calls `summary::build` — stocks/trades/dividends/history/seed-max loads — just to read `totals.market_value`, a figure `ctx.input` already carries. `yearly::freeze` repeats the same waste on the write path. `GET /api/overview` and `/api/export/analysis` each open the book twice and compute live totals twice per request.

## What Changes

- `LiveContext` retains the `Option<f64>` market values it currently unwraps to `0.0`: `open` computes `market_value_only(HK)` once, stores `hk_market_value: Option<f64>`, feeds it through `totals_input_with`, and exposes `ctx.market_value(market) -> Option<f64>` (US already retained in `reads`). `None` = unpriced market semantics preserved — `0.0` renders differently on the year table's live row.
- `service::yearly` gains `build_with(pool, market, market_value: Option<f64>)`; `build` delegates through `market_value_only`; `freeze` swaps `summary::build` → `market_value_only` (identical figure, skips history/seed/max loads).
- `service::year_review` gains `build_with_ctx(pool, &LiveContext)` using `ctx.book.year_summaries()`, `ctx.input.usd_hkd_rate`, and `ctx.market_value` for the two `yearly::build_with` calls; it keeps loading its own `records`/`bonds`/`deposits`/`transfers`/`last_salaries`. `build` delegates: `LiveContext::open` + `build_with_ctx`.
- `overview.rs` switches `year_review::build(pool)` → `build_with_ctx`; `export` inherits through `overview::build_with_ctx`.
- One implementation per response: standalone `build` entries delegate to the shared path — no parallel load logic.

## Capabilities

### New Capabilities

_(None — pure refactor; `.openspec.yaml` sets `skip_specs: true`.)_

### Modified Capabilities

_(None — all responses, HTTP contracts, and derived figures are byte-identical; only the load graph changes.)_

## Impact

- **Backend service**: `backend/src/service/wealth.rs` (retained `Option` + accessor), `backend/src/service/yearly.rs` (`build_with`, `market_value_only`), `backend/src/service/year_review.rs` (`build_with_ctx`), `backend/src/service/overview.rs` (call-site swap).
- **Query reduction per composed read**: `overview`/`export` drop the second `MonthBook` open + `live_totals` (~16 queries) and the two `summary::build` calls (~10 queries); standalone `year-review`/`yearly`/`freeze` also get cheaper via delegation.
- **Out of scope**: `months::read::detail` (different data shape — `MonthItem` rows vs facts — and a standalone endpoint), `summary::build` itself (only `live_market_value` was being consumed; `export`'s `summarize_market` call needs full stock rows and stays).
- **Frontend / OpenAPI / DB**: No changes.
