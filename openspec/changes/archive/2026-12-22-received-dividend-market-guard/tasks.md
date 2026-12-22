# Tasks

## 1. Received-dividend market guard

- [x] 1.1 Add the cross-market received-dividend `stock_id` validation in `backend/src/service/dividends.rs` and verify the new HK→US regression test fails without it and passes with it
- [x] 1.2 Verify the regression test also proves the stored row, HKD cash, and `div:<id>` month item are unchanged after the rejected repoint

## 2. Rollback coverage

- [x] 2.1 Extend `backend/tests/receives.rs::editing_the_amount_of_a_received_receipt_is_rejected` with direct row assertions that the coupon remains `1000.0` and the dividend remains `500.0`, then verify that test passes

## 3. Change-history correction

- [x] 3.1 Correct `openspec/changes/archive/2026-12-22-receipt-module/design.md` so `receive` returns `Result<(), ServiceError>`, and verify no other return-type line in that interface block is wrong

## 4. Integration verification

- [x] 4.1 Run `cargo test` and confirm it is green
- [x] 4.2 Run `cargo clippy --all-targets --all-features -- -D warnings` and `cargo fmt --check` and confirm both are clean
- [x] 4.3 Run `trail check` and restart the backend per AGENTS.md, confirming the API answers

## Workflow follow-up

- Archive the change after implementation, syncing the `stock-dividends` delta into the main spec.
- Suggest a one-line commit message after archiving.
