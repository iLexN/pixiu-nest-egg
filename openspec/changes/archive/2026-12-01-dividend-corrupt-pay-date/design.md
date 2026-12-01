# Design

The bug is a provenance bug inside a shared helper: `derive_snapshots` sees
only a `&str`, so it cannot tell a request `pay_date` (→ `FieldError` /
`Validation` / 400) from a stored `pay_date` (→ `stored_date` / `Corrupt` /
409). The type boundary becomes the provenance boundary — the helper takes
a parsed date and the callers decide which parse produced it.

## Shape

```rust
async fn derive_snapshots(
    pool: &SqlitePool,
    stock_id: i64,
    as_of: chrono::NaiveDate,
) -> Result<(f64, f64), ServiceError> {
    let facts = dividends::dated_trade_facts(pool, stock_id).await?;
    Ok(holdings_snapshot(&facts, as_of))
}
```

Call sites parse at the boundary:

- `create`: `body.pay_date` is request input — `NaiveDate::parse_from_str`
  with the same `FieldError` on `pay_date` and the same message as today
  ("派息日 must be a calendar date in YYYY-MM-DD form"). The parse moves
  up next to the call; only when snapshots are actually derived is the
  parse needed, so it stays inside the `match` arm.
- `update` (inside the `patch.refresh_snapshots` arm):
  `match &patch.pay_date { Some(raw) => request-parse → Validation,`
  `None => store::stored_date("pay_date", &existing.pay_date) → Corrupt }`.

`stored_date` returns `StoreError::Corrupt`; `ServiceError::Store` carries
it; `From<ServiceError> for ApiError` maps it to `ApiError::Conflict` → 409.
The message is the shared `"stored pay_date {raw} is not valid"` — no new
strings.

## Error path check

- Request input, malformed → `ServiceError::Validation` → `ApiError::Validation` → 400 with `fields[0].field == "pay_date"` — identical to today.
- Stored, malformed → `StoreError::Corrupt` → `ServiceError::Store` → `ApiError::Conflict` → 409 — the flip this change exists for.
- Everything else (shares/cost derivation, validation order, transaction
  boundaries) untouched.

## Test

`service::dividends::tests` gains one test pinning both arms: a SQL-seeded
row with `pay_date = 'garbage'` → `update(refresh_snapshots: true)` returns
`ServiceError::Store(StoreError::Corrupt)`; the same row with
`pay_date: Some("garbage")` in the patch returns `Validation` naming
`pay_date`.
