# Design

## Context

See proposal.md — Why. ADR-0005 already splits shape validation (routes) from
domain validation (service). The write handlers below still carry domain logic,
and the `service` write functions that return `i64`/`()` push the reload into
the route.

## Goals / Non-Goals

**Goals:**
- Write routes touch neither `store` nor domain logic: parse → `service` →
  return.

**Non-Goals:**
- The list-read convention (already amended into ADR-0005) is untouched.
- Shape checks (date parse, non-negative/finite ranges) stay in routes per
  ADR-0005.

## Decisions

- **Return the row, not the id.** `trades::create`, `deposits::create`,
  `deposits::convert_plan`, `aia::create_event` change from `i64` to the
  reloaded row (`Trade`/`Deposit`/`AiaEvent`); `deposits::receive` and
  `bonds::receive` change from `()` to `Deposit`/`Bond`. This mirrors
  `stocks::create`/`bonds::create`/`dividends::create`, which already return
  the row. The route's `store::load_one`/`load_bond`/`load_event` reloads are
  deleted.
- **Default resolution moves into service.** The `service` `receive` functions
  already load the row for their `received_at.is_some()` guard, so they resolve
  the default there: `interest.or(deposit.interest)`,
  `credit_amount.or(bond.principal)`. The route passes the raw `Option<f64>`.
- **Shape checks stay in the route.** The `non_negative`/`finite` range checks
  remain route-side (ADR-0005), applied to the raw user value before it is
  handed to `service`. A check-only helper (`finite_or`/`non_negative_or`
  without the default) keeps that tidy where the default no longer belongs to
  the route.
- **`trades::create` takes `&NewTrade`.** Validation and stock resolution move
  in, so `create` and `update` now validate in the same layer — closing the
  split where `create` validated in-route but `update` in-service.

## Risks / Trade-offs

- `service::trades::create` becomes a larger function (resolve + validate +
  write). → It mirrors `dividends::create`'s shape; the route shrinks to a
  one-liner.
- The `interest`/`credit_amount` default moves, so the route no longer reads
  the stored row. → The service already reads it for the guard, so no extra
  query.
- Inline route tests that seeded state for the old in-route logic must move to
  the service tests. → `backend/tests/` (the HTTP contract net) stays
  unchanged as the behavior guard.
