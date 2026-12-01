# Design

## Context

`service::wealth::LiveContext` (`open` → `totals_input_with` + `calc::live_totals` + `Settings::load` + `MonthBook::open_with_live`) is the shared read context for 總覽 and 預測. The context's `input` carries `hk_market_value: f64` / `us_market_value: f64` / `usd_hkd_rate: Option<f64>`; its `book` is a `MonthBook` opened with the caller's live totals.

`MonthBook::open` and `open_with_live` produce identical books: `live` is only consumed through the same two gates — a NULL `total_assets`/`liquid_assets` fill at `month >= live_from`, and the live `tail` gated to a last row in the current month. So a ctx-opened book equals an `open`-opened book, making `ctx.book.year_summaries()` a drop-in for `year_review`'s own `MonthBook::open(...)`.

Two `Option` subtleties drive the interface shapes below:

- `yearly_rows` takes `live_market_value: Option<f64>` — `None` (no priced stocks) and `0.0` render differently on the year table's live row. `ctx.input.hk_market_value` is already `unwrap_or(0.0)` — the `Option` is lost there. `ctx.reads.us_market_value` retains it (`IbkrReads` preserves Options for verbatim IBKR-block reporting).
- `store::fx::usd_rate` and `LiveTotalsInput.usd_hkd_rate` are the same `Option<f64>` type — `year_review` can consume `ctx.input.usd_hkd_rate` verbatim.

## Goals / Non-Goals

**Goals:**
- Nested page reads join `LiveContext` instead of re-opening the world: one `MonthBook` open, one `live_totals`, one `summarize_market` per market per request.
- One implementation per response — standalone `build` entries delegate to the shared path; no parallel load logic to drift.
- `Option` fidelity: unpriced-market `None` semantics preserved end-to-end.

**Non-Goals:**
- `months::read::detail` (single-month read, different data shape — full `MonthItem` rows vs `MonthItemFacts` — and no caller ctx to share).
- `summary::build` / `export`'s `summarize_market` call for stock rows — genuinely needed, unrelated loads.
- Any response, schema, or derived-figure change.

## Decisions

- **`LiveContext` stores `hk_market_value: Option<f64>` and exposes `market_value(market)`** — rather than widening `IbkrReads` (it is specifically "the reads the IBKR block reports"; HK market value isn't one) or passing `f64` and losing `None`. `open` calls `market_value_only(HK)` once, hands the `Option` into `totals_input_with` (which unwraps for `input`) and stores it on the context; `market_value(Us)` reads `reads.us_market_value`. The context still pays exactly one `summarize_market` per market.
- **`yearly::build_with(pool, market, market_value: Option<f64>)`** — a parameter, not `&LiveContext`. `yearly`'s interface stays "trades + dividends + snapshots + a live value"; coupling it to `wealth` would make the context part of a seam it doesn't need. `build` delegates via `market_value_only` (the exact `Option` `summary::build`'s `totals.market_value` carried); `freeze` makes the same swap. Alternative considered: keep `summary::build` inside `yearly` — rejected, it loads history + seed marks + last_month/max that are all discarded.
- **`year_review::build_with_ctx(pool, &LiveContext)`** — mirrors the `overview`/`forecast` convention over a narrower param bundle; the call site reads uniformly and the context is the established seam. It supplies `ctx.book.year_summaries()`, `ctx.input.usd_hkd_rate`, and `ctx.market_value(Hk)`/`(Us)` to `yearly::build_with`; its own `records`/`bonds`/`deposits`/`transfers`/`last_salaries` loads stay (not ctx material — no other consumer).
- **Standalone `build` = `LiveContext::open` + `build_with_ctx`** — one implementation. Cost: `/api/year-review` loads `settings` + live totals it doesn't consume (~4 queries) — still net-cheaper than today's book + `live_totals` + 2×`summary::build`.
- **`overview.rs` call site**: `year_review::build(pool)` → `build_with_ctx(pool, ctx)`; `review.years` is used twice (`invest_targets`, the N4 `income_value_rate` lookup) so the full `YearReviewResponse` is returned unchanged. `export::build` inherits via `overview::build_with_ctx`.

## Risks / Trade-offs

- [A stored `None` HK market value silently becoming `0.0` inside `yearly_rows`] → `market_value(market)` returns the retained `Option`; `totals_input_with` is the only place that unwraps.
- [`open_with_live` applies `Some(totals)` unconditionally where `MonthBook::open` gated it] → verified same output: `live` only reaches stat rows via `month >= live_from` NULL-fill and `tail` via current-last-row — both are exactly the `wants_live` conditions.
- [Standalone `year-review`/`yearly` routes paying for a context they partially use] → accepted: uniform seam, still fewer total queries than today.
- [Response drift between standalone and nested paths] → eliminated by construction: `build` delegates, so there is one implementation to test.
