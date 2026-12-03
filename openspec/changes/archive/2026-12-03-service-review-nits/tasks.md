# Tasks

## 1. Service cleanup

- [x] 1.1 `service/mpf.rs`: add `account_fields() -> mpf::MpfAccountFields<'static>` helper in `mod tests` beside `balance_patch`; replace the two identical `MpfAccountFields` literals with `&account_fields()`.
- [x] 1.2 `service/overview.rs`: add `LiquidityTiersInput` to `use crate::calc::{...}`; call `liquidity_tiers(&LiquidityTiersInput {...})`.
- [x] 1.3 `service/months/write.rs`: insert branch — `let note = patch.note.as_ref().and_then(|note| note.as_deref());` and field shorthand `note,`.

## 2. Verification

- [x] 2.1 Run `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`; restart the detached `wealth-backend` on `http://127.0.0.1:8787` and confirm the API answers.

## Workflow follow-up

- Archive the change with `openspec-archive-change` once implementation and verification pass.
