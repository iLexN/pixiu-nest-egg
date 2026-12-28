# Tasks

## 1. trades

- [x] 1.1 `service/trades.rs`: change `create` to `create(pool, &NewTrade) -> Result<Trade, ServiceError>` — resolve the stock, default `input_mode`, `validate_trade`, write, reload. Delete the route's resolve/validate/default block. Verify `cargo test -p wealth-backend trades` passes.

## 2. deposits

- [x] 2.1 `service/deposits.rs`: `receive` resolves `interest.or(deposit.interest)` and returns `Deposit`; `create` and `convert_plan` return `Deposit`. Verify `cargo test -p wealth-backend deposits` passes.
- [x] 2.2 `routes/deposits.rs` + `routes/forecast.rs`: drop the in-route `store::load_one` reloads and default resolution; keep the shape checks. Verify `cargo test -p wealth-backend deposits` and the forecast convert test pass.

## 3. bonds + family

- [x] 3.1 `service/bonds.rs`: `receive` resolves `credit_amount.or(bond.principal)` and returns `Bond`. `service/family.rs`: `mark_received` resolves the `interest` default. Verify `cargo test -p wealth-backend bonds` and `family` pass.
- [x] 3.2 `routes/bonds.rs` + `routes/family.rs`: drop the in-route reload and default resolution; keep the shape checks. Verify `cargo test -p wealth-backend bonds` and `family` pass.

## 4. aia

- [x] 4.1 `service/aia.rs`: `create_event` returns `AiaEvent`. `routes/aia.rs`: drop the `store::load_event` reload. Verify `cargo test -p wealth-backend aia` passes.

## 5. Verify

- [x] 5.1 Run `cargo test`, `cargo clippy --all-targets --all-features -- -D warnings`, and `cargo fmt --check`, and verify all pass.

## Workflow follow-up

- Archive the change after review.
