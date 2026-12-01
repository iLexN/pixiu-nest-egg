# Collapse ForecastInput.deposits into events.deposits

## Why

`calc::ForecastInput` receives the deposit list twice — once as
`input.deposits`, once inside `input.events.deposits` — and
`service::forecast` passes `&events.deposits` for both, so the two paths
are the same vec by construction. The field is a hypothetical seam: the
type permits a future caller to pass a `deposits` slice that disagrees
with `events.deposits`, and nothing would catch it. The finish/start rows
read only `deposits`; the 利息 math reads only `dividends`/`coupons`; all
three are fields of the one `InterestEvents` the input already borrows.

## What Changes

- Delete `ForecastInput.deposits`; the finishing/starting filters read
  `input.events.deposits`. Fold its doc ("buckets by `end_date`,
  regardless of received status") into the `events` field doc.
- `service::forecast` drops `deposits: &events.deposits` from the
  literal; `forecast_locked_anchor(&events.deposits, first)` already
  reads the same path — untouched.
- Test helpers `forecast_input`/`grid_for` drop the `deposits`
  parameter; the literals that passed a deposit vec fold it into their
  `InterestEvents`.

## Out of scope

- `forecast_locked_anchor(&[SuggestionDeposit], first)` stays a
  slice-taking helper — tests also call it directly.
- No behavior change anywhere: same grid, same cells.
  `skip_specs: true`.
