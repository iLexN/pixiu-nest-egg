# Share the routes/service parsing twins

## Why

Two helpers exist twice — once in `routes/mod.rs` for `ApiError`, once in
the service layer for `ServiceError` — because each layer dresses the same
logic in its own error type:

- `routes::resolve_stock` (`routes/mod.rs:146`) maps
  `service::stocks::resolve`'s `NotFound` to `ApiError::field`. That mapping
  — including the `stock_id` vs `code` field selection — is verbatim
  `service::stocks::resolve_field` (`service/stocks.rs:57`), and
  `From<ServiceError> for ApiError` already produces the identical
  `ApiError::Validation`. The route helper is a pure duplicate with a single
  caller (`trades::create`).
- `routes::parse_ym` (`routes/mod.rs:170`) and the private `parse_ym` in
  `service/forecast.rs:102` are the same `YYYY-MM`/`YYYY-MM-01` →
  `YYYY-MM-01` parser, same field `"ym"`, same message. The forecast copy's
  own doc admits it: "the route's `parse_ym`, at the service layer".

## What changes

- `trades::create` calls `service::stocks::resolve_field` directly and lets
  `From<ServiceError>` produce the `ApiError`; `routes::resolve_stock` is
  deleted.
- The strict month parse moves to `calc::parse_ym` returning
  `Result<NaiveDate, FieldError>` (beside `parse_month`/`first_of_month` in
  `calc/mod.rs`). `routes::parse_ym` and `service::forecast::parse_ym` each
  shrink to a one-line wrapper that dresses the `FieldError` in their
  layer's error type.

## Out of scope

- `service/dividends.rs:74` parses stored `pay_date` but reports
  `Validation` (400) where ADR-0005 wants `Corrupt` (409) — a behavior
  change, separate change.
- `months::write::upsert` calling `totals_input` + `calc::live_totals`
  where `wealth::live_totals` wraps both — separate candidate.
- No behavior change anywhere: same status codes, same error fields and
  messages, same responses. `skip_specs: true`.
