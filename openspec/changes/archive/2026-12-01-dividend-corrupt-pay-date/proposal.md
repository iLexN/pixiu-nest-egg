# Report a corrupt stored `pay_date` as 409, not 400

## Why

ADR-0005's amendment draws the line explicitly: stored `YYYY-MM-DD` columns
parse through `store::stored_date` and a failed parse is `Corrupt` (409),
never a request error — while request-input dates validate to `FieldError`.
Every stored-date parse in the codebase follows it except one:

`service::dividends::derive_snapshots` parses `pay_date` itself and always
reports `Validation` (400). Its two callers hand it different provenance:

- `create` passes `body.pay_date` — request input; `Validation` is correct.
- `update` with `refresh_snapshots` passes
  `patch.pay_date.unwrap_or(existing.pay_date)` — the patch arm is request
  input (correct), but the `existing.pay_date` arm is stored data and must
  be `Corrupt` (409).

The helper can't pick the right error because the provenance is lost by the
time it sees the string.

## What changes

- `derive_snapshots` takes a `chrono::NaiveDate` and stops owning the parse.
- `create` and the `patch.pay_date` arm of `update` parse the request string
  to the same `FieldError`/`Validation` as today (same field, same message).
- The `existing.pay_date` arm parses through `store::stored_date` →
  `Corrupt` → `ServiceError::Store` → `ApiError::Conflict` → 409, with the
  shared `"stored pay_date {raw} is not valid"` message.

## Impact

- `PATCH /api/dividends/{id}` with `refresh_snapshots` on a row whose stored
  `pay_date` is malformed: 400 validation → 409 conflict. Every other path
  is byte-identical.
- Delta spec: `stock-dividends` — MODIFIED "Snapshot stability and
  refresh".
