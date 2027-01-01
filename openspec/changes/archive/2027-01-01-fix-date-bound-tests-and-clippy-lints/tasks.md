# Tasks

## 1. Date-bound tests

- [x] 1.1 Make `service::mpf::tests::overview_lists_history_years_plus_today` in `backend/src/service/mpf.rs` independent of the current date — derive the expected years from the crate's `today()` (or seed history relative to it) instead of hardcoding `[2025, 2026]`. Verify the test passes and no expected value in it depends on the year the test happens to run in.
- [x] 1.2 Make `service::forecast::tests::no_cash_accounts_still_anchor_the_forecast_at_zero` in `backend/src/service/forecast.rs` independent of the current month — keep its premise (no cash accounts still anchors the forecast) while accounting for the synthesized quarterly 差餉 when the first forecast month is a quarter month, using the production constants rather than duplicated numbers or an injected fixed date where the builder offers one. Verify the test passes and its expectations hold for both a quarter month and a non-quarter month as the first forecast month.
- [x] 1.3 Make `service::assessment::tests::every_rate_independent_rule_fires_with_the_envelope` in `backend/src/service/assessment.rs` independent of the current year — seed whatever the current-year-dependent rules need (such as the 投資目標 row for the current year) using `today()` rather than fixed years. Verify the test passes and every listed rule fires.

## 2. Clippy lints

- [x] 2.1 Fix the seven `unnecessary_lazy_evaluations` lints in `backend/src/calc/` — `aia.rs:113`, `deposits.rs:303`, `mpf.rs:77`, `overview.rs:288`, `yearly.rs:120`, `yearly.rs:126`, `yearly.rs:127` — by replacing `bool::then(|| value)` with `then_some(value)` and `Option::or_else(|| None)` with `or(None)`, changing no behavior. Verify `cargo clippy --all-targets --all-features -- -D warnings` passes and the surrounding tests still pass.

## 3. Verification

- [x] 3.1 Run `cargo test`, `cargo clippy --all-targets --all-features -- -D warnings` and `cargo fmt --check` and verify all pass, on the default time zone and again with `TZ=Pacific/Pago_Pago` and `TZ=Pacific/Kiritimati` so the suite runs under at least two different local dates that straddle a month or year boundary.
