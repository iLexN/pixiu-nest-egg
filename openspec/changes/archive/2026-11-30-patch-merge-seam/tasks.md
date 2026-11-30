# Tasks

## 1. Dividends (`service::dividends::{create, update}`)

- [x] 1.1 Move `derive_snapshots`/`net_from_gross` into `service::dividends`, add `create(pool, &NewDividend) -> Result<Dividend, ServiceError>` (resolve + snapshot derivation + `validate_dividend` + `store::insert_dividend` + reload), and widen `update(pool, id, &DividendPatch) -> Result<Dividend, ServiceError>` to own the full merge (existing load → `NotFound`, `refresh_snapshots`, gross↔net + un-receive tax clearing, 現價 snapshot on 收訖, gross+received mutual exclusion → `Validation`) before the existing credit/reverse transaction; delete `DividendUpdate`; slim `routes/dividends.rs::{create, update}` to one-line delegates; verify `cargo test --test dividends` passes.
- [x] 1.2 Add/relocate inline tests in `service::dividends` covering the merge rules (snapshot derive/refresh/frozen, gross→net, tax cleared on un-receive, 現價 snapshot on 收訖, mutual-exclusion `Validation`) at the service seam; verify `cargo test -p wealth-backend service::dividends` passes.

## 2. Bonds + coupons (`service::bonds::{create, update, create_coupon, update_coupon}`)

- [x] 2.1 Add `create(pool, &NewBond) -> Result<Bond, ServiceError>`, `update(pool, id, &BondPatch)`, and `create_coupon(pool, &NewBondCoupon)` (bond existence → `NotFound`), widen `update_coupon(pool, id, &BondCouponPatch) -> Result<BondCoupon, ServiceError>` to own the `CouponUpdate` merge before the existing credit/reverse transaction; delete `CouponUpdate`; slim `routes/bonds.rs::{create, update, create_coupon, update_coupon}` to delegates; verify `cargo test --test bonds` and `cargo test --test receives` pass.
- [x] 2.2 Add/relocate inline tests in `service::bonds` covering coupon/bond merges and the repoint/existence `NotFound` paths; verify `cargo test -p wealth-backend service::bonds` passes.

## 3. Trades + deposits (`service::trades::update`, `service::deposits::update`)

- [x] 3.1 Widen `service::trades::update(pool, id, &TradePatch) -> Result<Trade, ServiceError>` to own resolve + market immutability (`Validation` on `stock_id`) + `input_mode` default + note trim + HkTotal/UsFee re-derivation before the existing settlement transaction; add `service::deposits::update(pool, id, &DepositPatch) -> Result<Deposit, ServiceError>` owning `rate_derived` NULL preservation + merges + `validate_deposit` + `store::update_deposit`; slim `routes/trades.rs::update` and `routes/deposits.rs::update` to delegates; verify `cargo test --test trades` and `cargo test --test deposits` pass.
- [x] 3.2 Add/relocate inline tests covering market immutability, `input_mode` defaulting, authoritative-figure re-derivation, and `rate_derived` preservation; verify `cargo test -p wealth-backend service::trades` and `cargo test -p wealth-backend service::deposits` pass.

## 4. Verification

- [x] 4.1 Run `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `cargo fmt --check`; confirm `routes/{dividends,bonds,trades,deposits}.rs` contain zero `store::`/`calc::`/`merge_` references in write handlers (reads like `store::load_one`/`summary` per existing convention may remain only where the service does not already reload); restart the detached `wealth-backend` on `http://127.0.0.1:8787` and verify API endpoints answer.

## Workflow follow-up

- Archive the change with `openspec-archive-change` once implementation and verification pass.
