# Design

Both twins are *error-type twins*: identical logic specialized to `ApiError`
vs `ServiceError`. The seam is "decide once, dress the error per layer" —
`From<ServiceError> for ApiError` (`error.rs:39`) already encodes the exact
HTTP mapping each duplicate hand-rolls.

## `resolve_stock`: delete, don't consolidate

`service::stocks::resolve_field` already does the NotFound → field-error
mapping (`stock_id` when an id was supplied, `code` when a market+code pair
was, else `stock_id`) and wraps the rest in `ServiceError::Store`. Routing
through it from `trades::create` produces byte-identical responses:

- `ServiceError::Validation(fields)` → `ApiError::Validation(fields)` — same
  400, same field, same message.
- `ServiceError::Store(err)` → `ApiError::from(err)` — same as today's
  `other => ApiError::from(other)` arm.

So `routes::resolve_stock` and its doc die; `routes/trades.rs` drops the
import and calls `crate::service::stocks::resolve_field(...).await?`.
Nothing new is written.

## `parse_ym`: hoist the core, keep one-line wrappers

`calc::parse_ym` lands in `calc/mod.rs` beside `parse_month` (the lenient
private variant) and `first_of_month` — the pure layer's existing month-key
corner, already imported by both routes and services:

```rust
/// `YYYY-MM` or `YYYY-MM-01` normalised to `YYYY-MM-01`; `Err` carries the
/// shared `ym` field error each layer wraps in its own error type.
pub fn parse_ym(ym: &str) -> Result<chrono::NaiveDate, FieldError>
```

- `routes::parse_ym` becomes one line:
  `calc::parse_ym(ym).map_err(|e| ApiError::Validation(vec![e]))`. The
  signature and the six `routes/months.rs` call sites are unchanged.
- `service::forecast`'s private `parse_ym` becomes one line:
  `calc::parse_ym(ym).map_err(|e| ServiceError::Validation(vec![e]))` —
  `create_item` keeps its `ym` field error.
- `validate_return_month` keeps discarding the inner error and substituting
  its own `return_month` field/message — same as today.

The wrappers stay because the error dressing *is* the layer boundary;
inlining the `map_err` at every call site would spread the dressing instead
of the logic.

## Preserved semantics

- Same accepted inputs (`YYYY-MM` and `YYYY-MM-01`), same rejections
  (anything else, non-first-of-month), same normalized output.
- Same error field (`ym`) and message (`month must be in YYYY-MM form`) on
  both layers; `return_month` errors unchanged.
- Trade create keeps its 400-on-unknown-stock contract (`stock_id`/`code`
  field selection identical).
