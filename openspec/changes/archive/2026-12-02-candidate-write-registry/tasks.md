# Tasks

## 1. Registry module

- [x] `service/months/candidates.rs`: `record` + `unrecord` per design.md; `pub(crate) mod candidates` registered in `service/months.rs` (or `months/mod.rs`).
- [x] `store/bonds.rs`: `coupon_ids_for_bond` for the `bonds::delete` loop; remove `coupon_credits_for_bond` if it loses its only caller.

## 2. Record call sites

- [x] `service/deposits.rs`: `place` → `record(&DepStart(id))`; `receive` → `record(&DepEnd(id))`.
- [x] `service/bonds.rs`: `receive` → `record(&BondEnd(id))`; `update_coupon` receive arm → `record(&Coupon(id))`.
- [x] `service/dividends.rs`: `update` receive arm → `record(&Div(id))`.
- [x] `service/ibkr.rs`: `create` → `record(&Ibkr(id))`.

## 3. Unrecord call sites

- [x] `service/deposits.rs`: `delete` → `unrecord(&DepStart(id), &now)`.
- [x] `service/bonds.rs`: `delete_coupon` → `unrecord(&Coupon(id), &now)`; `delete` → `unrecord(&BondEnd(id), &now)` + per-coupon `unrecord(&Coupon(cid), &now)`; `update_coupon` clear arm → `unrecord(&Coupon(id), &now)` (keep `set_coupon_credit(None)`).
- [x] `service/dividends.rs`: `update` clear arm → `unrecord(&Div(id), &now)` (keep `set_credit(None)`); `delete` → `unrecord(&Div(id), &now)`.
- [x] `service/ibkr.rs`: `delete_transfer` → `unrecord(&Ibkr(id), &now)` (keep `load_transfer` for the row read).

## 4. Verify

- [x] `cargo test` green; `cargo clippy --all-targets -- -D warnings`; `cargo fmt --check`.
- [x] `rg 'record_candidate|retire_candidate' backend/src/service` — only `months/candidates.rs` and `months/write.rs` (the UI accept/dismiss path).
