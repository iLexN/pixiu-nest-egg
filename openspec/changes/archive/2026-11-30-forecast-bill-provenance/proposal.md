# Proposal

## Why

`service::export::build` opens `service::wealth::LiveContext` twice — once inside `overview::build` and once inside `forecast::build` — duplicating the multi-query context load on every Analysis export. Separately, `export::export_months` re-infers whether a month's `bill` figure came from the recurring quarterly 差餉 default by checking that the Bill cell's `plan_items` is empty — a rule `calc::forecast` already owns (`BILL_QUARTER_MONTHS` + the stored-items-replace-default override), so the provenance is computed downstream from its effects instead of emitted at the source.

## What Changes

- `export::build` opens `LiveContext` once and calls new `overview::build_with_ctx(&ctx)` / `forecast::build_with_ctx(&ctx)` variants; each `build(pool)` stays as a thin `open + build_with_ctx` wrapper (the `ibkr_block(&LiveContext)` precedent).
- `calc::ForecastMonth` gains `pub bill_from_default: bool`, set where `forecast_grid` applies the quarter-month default — `true` only when `bill` is −`forecast.bill_amount` with no stored `bill` items in that month. `export_months` reads it instead of re-inferring; it is serialized in `GET /api/forecast`'s `months[]` (additive field).
- Regenerate `frontend/src/api-types.ts` (`pnpm gen:api` + `pnpm build`).

## Capabilities

### New Capabilities

_(None.)_

### Modified Capabilities

- `overview`: the `GET /api/forecast` month object carries a new `bill_from_default` field marking whether `bill` is the recurring quarterly default rather than stored Bill items (see `specs/overview/spec.md`).

## Impact

- **Backend service**: `backend/src/service/overview.rs` (`build_with_ctx`), `backend/src/service/forecast.rs` (`build_with_ctx`), `backend/src/service/export.rs` (single `LiveContext::open`, `export_months` reads `bill_from_default`).
- **Backend calc**: `backend/src/calc/forecast.rs` (`ForecastMonth.bill_from_default`).
- **Frontend**: regenerated `api-types.ts` only — no component changes.
- **Specs**: delta on `overview` (MODIFIED requirements on the forecast-month fields and the bill row rule).
