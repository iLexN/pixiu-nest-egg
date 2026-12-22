# Tasks

## 1. Store

- [x] 1.1 `store/deposits.rs`: `mark_received` drops `credit` from `MarkReceived` and the credit columns from its UPDATE (keeps `AND received_at IS NULL`). Add `set_credit(conn, id, Option<Credit>)` and `credit(conn, id) -> Option<Credit>`.
- [x] 1.2 `store/bonds.rs`: `mark_received` drops `credit` and the credit columns. Add `set_bond_credit(conn, id, Option<Credit>)`.

## 2. Shared money rules

- [x] 2.1 `service/cash_movement.rs`: `reverse`/`refund` delegate to `shift`.
- [x] 2.2 `service/months/candidates.rs`: the `unrecord(DepEnd)` arm reverses `deposits::credit`. Update the module doc to point at `service::receipt`.

## 3. Receipt module

- [x] 3.1 New `service/receipt.rs` (+ `pub mod receipt;`): `ReceiptKey`, `BankInTarget`, `receive`, `clear`, `settle`, and private per-key stamp dispatch.
- [x] 3.2 Rewire `deposits::receive`, `bonds::receive`, `bonds::update_coupon`, and `dividends::update` to call it. Delete the duplicated blocks.

## 4. Tests

- [x] 4.1 Interface tests in `receipt.rs`: receive credits + stamps + records; receive → clear restores everything (all four keys); clear with the account gone still retires; settle rejects an amount edit and accepts a resubmission; settle None→None is a no-op.
- [x] 4.2 Delete `bonds::tests::editing_the_amount_of_a_received_coupon_is_rejected` and `dividends::tests::editing_the_amount_of_a_received_dividend_is_rejected`. `backend/tests/receives.rs` stays unchanged.

## 5. Docs

- [x] 5.1 GLOSSARY "Receipt module" entry, ADR-0010 amendment, wiring notes in `docs/deposits.md` and `docs/investments.md`, and a trail learning.

## 6. Verify + restart

- [x] 6.1 `cargo test`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo fmt --check`, `trail check`. Restart the backend per AGENTS and confirm the API answers.
