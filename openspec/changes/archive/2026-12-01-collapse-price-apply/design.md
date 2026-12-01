# Design

## Context

`fetch_market(pool, market)` → `fetch_market_inner(pool, market, fetch)` (price source injected for tests) → `apply(pool, &[RawPriceEntry])` → `resolve` + `set_price` tx + `record_market`. The file-import producer was archived; the fetch path is the only caller. `fetch_market_inner` already loads the market's stocks (`load_stocks(pool, Some(market))`) and maps each `Stock` to a Yahoo symbol — `apply` then re-loads both markets' stocks and maps the symbol strings back.

`RawPriceEntry` is `pub(crate)` in `models/trades.rs` — never deserialized, never in the API surface. `PriceReport`/`PriceUpdate`/`InvalidPriceEntry` are serialized schemas rendered by `fmtPriceReport` ("找不到股票"/`無效項目`/`未更新`).

## Goals / Non-Goals

**Goals:**
- One producer, one path: fetch → validate price → `set_price(stock.id)` → `record_market` → report.
- Delete the symbol-resolution round trip and the duplicate stock loads.
- `PriceReport` content identical for every reachable outcome.

**Non-Goals:**
- Removing `unmatched`/`invalid` from `PriceReport` — that's an OpenAPI schema change + frontend regen + spec delta for zero user-visible gain.
- Moving `prices.rs` under `service/` or changing its `ApiError` surface (AGENTS names it as a permitted `ApiError` site).
- Yahoo protocol changes (`CHART_URL`, `pace`, `parse_chart_price`, `round_price`, `yahoo_symbol`, fx refresh) — all stay.

## Decisions

- **Inline the write loop into `fetch_market_inner`** rather than extract a named `write_prices` helper: the loop is ~15 lines with exactly one caller; naming it recreates the shallow seam. `fetch_market_inner` remains the single testable unit via the injected `fetch`.
- **Keep the positive-finite price guard at the fetch boundary**: after `round_price`, a non-finite/`<= 0` fetched price becomes an `invalid` entry ("price must be a positive number") — the one `invalid` case that can fire (a malformed Yahoo response), preserved as reported-not-fatal.
- **`not_updated` computed directly** from the fetched market's stock list minus applied ids — no other-market load, no post-filter. Failed/no-symbol stocks stay double-listed in `failed` and `not_updated`, and the `updated.is_empty() && !failed.is_empty()` → `not_updated.clear()` rule is preserved (pinned by `fetch_inner_reports_failures_and_scopes_not_updated`).
- **`record_market` keeps the ADR-0007 post-commit convention**, now a single call for the fetched market when `!updated.is_empty()` — the `[Hk, Us]` loop dies since entries can no longer name another market.
- **Tests migrate, not vanish**: `apply_resolves_reports_and_updates` and `apply_records_history_for_every_updated_market` are rewritten as `fetch_market_inner` tests asserting stored prices, history rows, `not_updated` scoping, and the bad-price `invalid` — the fetch injection seam already exists. `resolve`'s unit value dies with it (its `-`↔`.` normalization lived only to invert `yahoo_symbol`).

## Risks / Trade-offs

- [`resolve`'s `-`→`.`/`code`/`ticker` matching had user-facing value for hand-entered symbols] → file import was the only path that fed arbitrary symbols; fetch symbols are generated from stored stocks. Git history preserves the function if a second adapter ever returns.
- [`invalid`/`unmatched` fields become nearly-dead schema] → accepted: removing them costs a spec delta + frontend regen; keeping them costs nothing (empty lists don't render).
- [`not_updated` semantics drift] → the existing `fetch_inner_*` tests pin the scoping and double-listing rules; the collapsed implementation re-derives the same set without cross-market loads.
