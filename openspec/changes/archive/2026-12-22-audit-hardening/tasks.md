# Tasks

## 1. Atomic receive guard

- [x] 1.1 `store/bonds.rs` `mark_received`: append `AND received_at IS NULL`, return `rows_affected`; `service/bonds.rs` `receive` maps 0 → `Err(Conflict)`
- [x] 1.2 `store/deposits.rs` `mark_received`: same shape; `service/deposits.rs` `receive` maps 0 → `Err(Conflict)`
- [x] 1.3 `store/bonds.rs` `update_coupon`: append `AND received_amount IS ?` bound to the pre-tx value, return `rows_affected`; `service/bonds.rs` `update_coupon` maps 0 → `Err(Conflict)` (watch the workspace-forbidden `too_many_arguments` 7-param limit)
- [x] 1.4 `store/dividends.rs` `update_dividend`: same shape; `service/dividends.rs` `update` maps 0 → `Err(Conflict)`
- [x] 1.5 Store-level unit tests: a second guarded write returns 0 rows
- [x] 1.6 Integration tests in `backend/tests/receives.rs`: second receive → 409 with the cash account unchanged (deposits, dividends; pin `received_at` in fixtures)

## 2. Sign validation on receive inputs

- [x] 2.1 `routes/bonds.rs` receive: reject negative `credit_amount` naming `credit_amount`
- [x] 2.2 `routes/deposits.rs` receive: reject negative corrected `interest` naming `interest`
- [x] 2.3 Integration tests: negative input → 400, nothing written, account unchanged

## 3. 現價 validation

- [x] 3.1 `service/stocks.rs` create + update: reject negative `manual_price`
- [x] 3.2 `frontend/src/views/SummaryView.vue`: drop `allow-negative` on the 現價 cell
- [x] 3.3 Tests: negative price rejected on create and update, nothing stored

## 4. Small atomicity fixes

- [x] 4.1 `store/months.rs` `set_pool_rate` becomes executor-generic; `service/settings.rs` `update` wraps apply + pool rate in one transaction
- [x] 4.2 `prices.rs`: move the `fx::set` write inside the price transaction

## 5. Verification

- [x] 5.1 `cargo test` green
- [x] 5.2 `cargo clippy --all-targets --all-features -- -D warnings` clean
- [x] 5.3 `cargo fmt --check` clean
- [x] 5.4 `cd frontend && pnpm build && pnpm exec vue-tsc --noEmit` clean
- [x] 5.5 `trail check` before commit; restart the running backend after
