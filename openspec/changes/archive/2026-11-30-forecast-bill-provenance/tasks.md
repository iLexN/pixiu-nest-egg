# Tasks

## 1. Emit `bill_from_default` from `calc::forecast`

- [x] 1.1 Add `pub bill_from_default: bool` to `calc::ForecastMonth`, set it in `forecast_grid`/`ForecastMonthDerived` exactly when `bill` is −`bill_amount` on a `BILL_QUARTER_MONTHS` month with no stored `bill` items; update any struct literals/tests that construct `ForecastMonth`; add a unit test covering quarter-month-without-items (`true`), quarter-month-with-stored-items (`false`), and non-quarter month (`false`); verify `cargo test -p wealth-backend calc::forecast` passes.

## 2. Share `LiveContext` in the Analysis export

- [x] 2.1 Split `service::overview::build` and `service::forecast::build` into `build(pool)` (open `LiveContext` + delegate) and `build_with_ctx(pool, &LiveContext)`; make `service::export::build` open `LiveContext` once and call both `*_with_ctx` variants; verify `cargo test -p wealth-backend service::{overview,forecast,export}` passes.

## 3. Consume provenance in `export_months`

- [x] 3.1 Replace `export_months`' `plan_items.is_empty()` inference with `month.bill_from_default`; keep the stored-Bill-item plan lines and the synthesized `差餉` entry behavior identical; verify the existing `service::export` tests (synthesized 差餉, stored-bill replacement) still pass unmodified.

## 4. Verification

- [x] 4.1 Run `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `cargo fmt --check`; run `cd frontend && pnpm gen:api && pnpm build` (regenerates `api-types.ts` with `bill_from_default`; vue-tsc is the drift check); restart the detached `wealth-backend` on `http://127.0.0.1:8787` and verify `GET /api/forecast` returns `bill_from_default` in each month and `GET /api/export/analysis` answers.

## Workflow follow-up

- Archive the change with `openspec-archive-change` once implementation and verification pass.
