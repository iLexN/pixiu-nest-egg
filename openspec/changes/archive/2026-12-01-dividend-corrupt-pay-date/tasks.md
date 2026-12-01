# Tasks

## 1. Signature change

- [x] 1.1 `service/dividends.rs`: `derive_snapshots` takes `as_of: chrono::NaiveDate` and drops its parse/validation block. Verify: `cargo build` shows the two call sites as the only errors.

## 2. Provenance-boundary parses

- [x] 2.1 `create`: parse `body.pay_date` at the snapshot-derivation arm — malformed → `ServiceError::Validation` with `FieldError::new("pay_date", "派息日 must be a calendar date in YYYY-MM-DD form")` (unchanged field/message). Verify: `cargo build` clean.
- [x] 2.2 `update`: inside `patch.refresh_snapshots`, `match &patch.pay_date` — `Some` parses like 2.1; `None` parses `existing.pay_date` via `crate::store::stored_date` (`Corrupt` → `ServiceError::Store`). Verify: `cargo build` clean.

## 3. Test

- [x] 3.1 Add `service::dividends::tests` test: SQL-seed a dividend with `pay_date = 'garbage'`; `update(refresh_snapshots: true)` → `Store(Corrupt)`; `update(refresh_snapshots: true, pay_date: Some("garbage"))` → `Validation` naming `pay_date`. Verify: `cargo test dividends` green.

## 4. Verify + restart

- [x] 4.1 `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` — all green. Restart the backend per AGENTS and confirm `GET /api/dividends/summary` answers on the live DB (the corrupt path can't be exercised against real data — covered by the test).

## Workflow follow-up

- Archive the change after verification (`openspec archive`; delta spec `stock-dividends` syncs to main specs).
