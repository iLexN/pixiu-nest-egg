# Use `wealth::live_totals` in month upsert's create path

## Why

`months::write::upsert`'s create arm open-codes what `service::wealth`
already wraps:

```rust
let live = crate::calc::live_totals(&crate::service::wealth::totals_input(pool).await?);
```

`wealth::live_totals(pool)` is exactly `totals_input` + `calc::live_totals`.
The recapture arm in the same function is *not* a duplicate — it needs
`input.cash_sum` for the 月初 re-snapshot, so `totals_input` is the right
call there. Only the create arm collapses.

## What changes

One line: `let live = crate::service::wealth::live_totals(pool).await?;`.
Pure refactor — `skip_specs: true`.
