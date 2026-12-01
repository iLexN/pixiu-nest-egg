# Design

One type, one path. `InterestEvents` already carries `deposits`;
`ForecastInput` borrowing `&'a InterestEvents` makes a second deposits
parameter redundant.

## The merge

- `ForecastInput` loses `pub deposits: &'a [SuggestionDeposit]`; `events`
  absorbs the doc line about the finish row's `end_date` bucketing.
- Inside `forecast_grid`, `input.deposits` → `input.events.deposits` at
  the finishing and starting filters — the field's only two reads.
- `service/forecast.rs` drops the `deposits:` line from the
  `ForecastInput` literal — the only production construction site.

## Tests

- `forecast_input(deposits, events, items)` → `forecast_input(events,
  items)`; `grid_for` follows the same shape.
- Sites passing `&[]` drop the arg; sites passing `&deposits` fold the
  vec into the `InterestEvents` literal
  (`InterestEvents { deposits, ..Default::default() }`).

## Preserved semantics

Same deposits vec, same loops, same cells — the field was always
`events.deposits` at the only production call site.
