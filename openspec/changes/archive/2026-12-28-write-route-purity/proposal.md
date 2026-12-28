# Proposal

## Why

ADR-0005 says domain validation travels with the workflow and shape
validation stays in routes — but several write handlers still do domain work
in-route, and several `service` write functions return only an `i64`/`()`,
forcing the route to reach into `store` to reload the row. The architecture
review (candidate 4, the write half) proposed finishing the write seam so
routes become pure "parse → call `service` → return", the complement of the
list-read convention just recorded in ADR-0005.

## What Changes

Move domain logic into `service` and make the affected `service` write
functions return the reloaded row:

- `trades::create`: `service::trades::create(pool, &NewTrade)` resolves the
  stock, defaults `input_mode`, validates, writes, and returns `Trade`. The
  route's `resolve_field`/`validate_trade`/`input_mode` block is deleted.
- `deposits::receive`: `service::deposits::receive` resolves the `interest`
  default (`interest.or(deposit.interest)`) and returns `Deposit`.
- `bonds::receive`: `service::bonds::receive` resolves the `credit_amount`
  default (`credit_amount.or(bond.principal)`) and returns `Bond`.
- `family::receive`: `service::family::mark_received` resolves the `interest`
  default (it already returns `FamilyDeposit`).
- `deposits::create`, `deposits::convert_plan`, `aia::create_event` return the
  reloaded row (`Deposit`, `Deposit`, `AiaEvent`) instead of `i64`.

The route keeps shape validation (date parse, non-negative/finite range
checks); the default-resolution moves into `service`.

Pure refactor. HTTP behavior is unchanged (the resolved defaults and returned
rows are identical). Set `skip_specs: true`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None.

## Impact

- `backend/src/service/{trades,deposits,bonds,family,aia}.rs`
- `backend/src/routes/{trades,deposits,bonds,family,forecast,aia}.rs`
- Inline tests in those modules.
- No migration, route path, OpenAPI shape, or frontend change.
