# Tasks

## 1. `LiveContext` retains the market-value `Option`s

- [x] 1.1 In `service/wealth.rs`, make `LiveContext::open` call `market_value_only(HK)` once, store it as `hk_market_value: Option<f64>` on the context, and pass it into `totals_input_with` (which unwraps to `0.0` for `input.hk_market_value` as today); add `pub fn market_value(&self, market: Market) -> Option<f64>` returning `self.hk_market_value` / `self.reads.us_market_value`. Verify: `cargo test` passes — every existing `LiveContext` consumer is unchanged.
- [x] 1.2 Verify `totals_input` (the standalone entry) still produces the same `LiveTotalsInput` — `cargo test wealth` and the overview/forecast service tests pass.

## 2. `yearly` takes its live market value as input

- [x] 2.1 In `service/yearly.rs`, add `pub(crate) async fn build_with(pool, market, market_value: Option<f64>) -> Result<YearlyResponse, StoreError>` carrying the current trades/dividends/snapshots loads; make `build` delegate via `market_value_only(pool, market)` (dropping `summary::build` and its discarded history/seed/max loads). Verify: `cargo test yearly` passes with identical responses.
- [x] 2.2 Swap `freeze`'s `summary::build` call to `market_value_only` (identical `Option` figure). Verify: `freeze_snapshots_cost_and_live_market_value` still passes.

## 3. `year_review` joins the context

- [x] 3.1 In `service/year_review.rs`, add `pub async fn build_with_ctx(pool, ctx: &LiveContext) -> Result<YearReviewResponse, StoreError>` using `ctx.book.year_summaries()`, `ctx.input.usd_hkd_rate`, and `yearly::build_with(pool, market, ctx.market_value(market))` per market; it keeps its own `records`/`bonds`/`deposits`/`transfers`/`last_salaries` loads. Make `build` delegate: `LiveContext::open` + `build_with_ctx`. Verify: `cargo test year_review` passes — identical `years` output.
- [x] 3.2 In `service/overview.rs`, switch the `year_review::build(pool)` call to `build_with_ctx(pool, ctx)` (the `review.years` consumers — `invest_targets`, N4 lookup — are unchanged). Verify: overview service tests pass; `export::build` inherits the shared path with no edit.

## 4. Docs + full verification

- [x] 4.1 Check `docs/overview.md` and `docs/DATA_FLOW.md` for descriptions of the year-review/yearly load path; update any call-graph line that now misstates the reads. Verify: no doc claims `year_review`/`yearly` open their own `MonthBook`/`summary::build`.
- [x] 4.2 Run `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` — all green; `pnpm build`/`vue-tsc` untouched (no frontend changes).

## Workflow follow-up

- Archive the change after verification (`openspec archive` + delta-spec sync is a no-op here — `skip_specs: true`).
