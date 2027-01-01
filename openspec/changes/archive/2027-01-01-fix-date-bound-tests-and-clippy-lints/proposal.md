# Proposal

## Why

The backend verification set is red for reasons unrelated to any feature work. Three unit tests hardcode dates that stopped holding on 2027-01-01, and the installed clippy (1.101.0, with no toolchain pin in the repo) reports seven new `unnecessary_lazy_evaluations` lints in `backend/src/calc/`. `cargo test` and `cargo clippy --all-targets --all-features -- -D warnings` gate every change — including `add-goals-last-saved` — so they must pass again.

## What Changes

- Make three date-bound tests pass on any current date:
  - `service::mpf::tests::overview_lists_history_years_plus_today` hardcodes the years `[2025, 2026]` and fails once the current year is 2027.
  - `service::forecast::tests::no_cash_accounts_still_anchor_the_forecast_at_zero` assumes the first forecast month carries no 差餉 and fails in January, a quarter month.
  - `service::assessment::tests::every_rate_independent_rule_fires_with_the_envelope` seeds rows for fixed years, so a rule that needs the current year's row does not fire.
- Apply the seven mechanical clippy fixes in `backend/src/calc/` — `bool::then(|| …)` to `then_some(…)` and `Option::or_else(|| None)` to `or(None)` — with no behavior change.
- No behavior change: `skip_specs: true`.

## Capabilities

None — test and lint fixes with no specified behavior change; `skip_specs: true` is set.

## Impact

- Lint-only edits in `backend/src/calc/aia.rs`, `deposits.rs`, `mpf.rs`, `overview.rs` and `yearly.rs`; test edits in `backend/src/service/mpf.rs`, `forecast.rs` and `assessment.rs`.
- No API, schema, spec, doc or frontend change.
