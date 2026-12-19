# Proposal

## Why

A Rust review of the backend found two reachable-panic bugs (MPF history year overflow, yearly snapshot upsert race), a corruption-hiding date fallback in MPF, an OpenAPI/runtime mismatch in the error shape, a silent money inconsistency when a received coupon or dividend amount is edited directly, and internal hardening gaps (dead helpers, runtime-only candidate-key invariants, manual SQL-safety assertions). These are correctness and contract issues in a finance tracker where `data/wealth.db` is the only source of truth.

## What Changes

- **BREAKING (API behavior)**: Editing `received_amount` on an already-received bond coupon or dividend from one non-NULL value to a different non-NULL value is rejected with a validation error naming `received_amount`; the user clears the receipt first and re-receives. (Previously the row stored the new amount while the bank credit and month item silently kept the old one.)
- MPF history reads surface a corrupt stored `recorded_on` as a conflict error instead of silently rewriting it to the account creation date or dropping the row from the year list.
- MPF history reads for extreme years (e.g. `i32::MAX`) return an empty list instead of panicking on integer overflow.
- The error response body always carries `fields` (empty array when there are none), matching the generated OpenAPI contract.
- Internal, no behavior change: yearly snapshot upserts return the written row atomically (no upsert-then-reload race); dead `patch::merge`/`merge_opt` helpers removed; writable month-candidate keys become a distinct type so the read-only-key `unreachable!` arms disappear; SQL composition in the store layer uses a compile-time-static fragment helper and `QueryBuilder` instead of per-site `AssertSqlSafe` assertions.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `bonds`: coupon receipt editing rule — direct amount edits on a received coupon are rejected.
- `stock-dividends`: dividend receipt editing rule — direct amount edits (including `gross_amount` edits that recompute the net) on a received dividend are rejected.
- `mpf-accounts`: corrupt `recorded_on` surfaces as a conflict error; extreme years return an empty list.
- `api-docs`: the shared error response shape always carries `fields`.

## Impact

- Backend: `service/bonds.rs`, `service/dividends.rs`, `service/yearly.rs`, `service/mpf.rs`, `service/months/candidates.rs`, `store/mpf.rs`, `store/yearly.rs`, `store/mod.rs` plus the SQL-composition migration across `store/*.rs`, `models/mpf.rs`, `error.rs`, `patch.rs`.
- Dependencies: chrono gains the `serde` feature, utoipa gains the `chrono` feature.
- Frontend: `pnpm gen:api` regenerated types (no manual edits; wire formats unchanged).
- No schema migration; no endpoint changes; existing data unaffected.
