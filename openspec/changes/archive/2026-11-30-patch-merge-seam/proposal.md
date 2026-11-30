# Proposal

## Why

Domain PATCH-merge logic lives in HTTP adapters above shallow service interfaces: `routes/dividends.rs::update` (~75 lines) owns stock resolution, `refresh_snapshots` re-derivation, gross↔net tax resolution, un-receive tax clearing, and 現價 snapshotting on 收訖; `routes/trades.rs::update` (~55 lines) owns market immutability, `input_mode` defaulting, and the HkTotal/UsFee authoritative-figure re-derivation; `routes/deposits.rs::update` owns `rate_derived` NULL preservation. `service::dividends::update` and `service::bonds::update_coupon` only accept pre-merged `DividendUpdate`/`CouponUpdate` structs, so the merge is unreachable except through HTTP. Three handlers skip `service/` entirely: `routes/deposits.rs::update` and `routes/bonds.rs::{create, update}` call `store::` directly, and `routes/dividends.rs::create` + `routes/bonds.rs::create_coupon` compose `calc::validate_*` + `store::insert_*` in the adapter.

## What Changes

- Give every write in the dividends, bonds (bond + coupons), trades, and deposits resources a `service::X::{create, update}(pool, [id,] &Input) -> Result<Row, ServiceError>` signature — the service loads `existing` (`NotFound`), performs the merge + domain rules + `calc::validate_*`, runs the write/transaction, and returns the reloaded row.
- Move behind the seam: dividend stock resolution (`service::stocks::resolve`), snapshot derivation/refresh, gross↔net tax resolution + un-receive tax clearing, 現價 snapshot on 收訖; coupon parent-bond existence + merges; trade market immutability + `input_mode` defaulting + note trim + HkTotal/UsFee re-derivation; deposit `rate_derived` preservation; bond field merges.
- Delete the shallow `service::dividends::DividendUpdate` and `service::bonds::CouponUpdate` structs; routes collapse to one-line delegates.
- New service functions: `service::dividends::create`, `service::bonds::{create, update, create_coupon}`, `service::deposits::update`; widened: `service::dividends::update`, `service::bonds::update_coupon`, `service::trades::update`.
- `routes/` keeps only extraction, `#[utoipa::path]` annotations, and `Json`/`StatusCode` wrapping — zero `store::`, `calc::`, or `merge_*` references for these resources.

## Capabilities

### New Capabilities

_(None — pure refactor; `.openspec.yaml` sets `skip_specs: true`.)_

### Modified Capabilities

_(None — all HTTP contracts, status codes, validation messages, and OpenAPI schemas remain unchanged.)_

## Impact

- **Backend service**: `backend/src/service/dividends.rs`, `backend/src/service/bonds.rs`, `backend/src/service/trades.rs`, `backend/src/service/deposits.rs` (new `update`).
- **Backend routes**: `backend/src/routes/dividends.rs`, `backend/src/routes/bonds.rs`, `backend/src/routes/trades.rs`, `backend/src/routes/deposits.rs` slimmed to thin adapters; helpers that move (`derive_snapshots`, `net_from_gross`) relocate to `service/`.
- **Out of scope**: `family`, `aia`, `forecast`, `fx`, `yearly`, `months` route→`store::` write bypasses — recorded as a follow-up candidate.
- **Frontend / OpenAPI / DB**: No changes.
