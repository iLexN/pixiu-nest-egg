# Tasks

## 1. 派息 delete seam (`service::dividends::delete`)

- [x] 1.1 Change `store::dividends::delete_dividend` to accept `&mut sqlx::SqliteConnection` (removing the pool-taking version), add `service::dividends::delete(pool, id) -> Result<(), StoreError>` to atomically reverse recorded credit via `cash_movement::reverse`, retire `CandidateKey::Div(id)` via `months::retire_candidate`, and delete the row, and route `routes::dividends::remove` through it; verify `cargo test -p wealth-backend dividends` passes.
- [x] 1.2 Add service tests in `backend/src/service/dividends.rs` covering received HK delete (reverses HKD credit + retires `div:<id>` + dismissal), received US delete (reverses IBKR USD credit), unreceived delete (retires accepted/dismissed `div:<id>`), deleted-account tolerance, and `NotFound` on missing id, plus update `docs/stocks.md` to document `DELETE /api/dividends/:id` reversal/retirement (and fix the stale `service::receipts` reference); verify `cargo test -p wealth-backend service::dividends` passes.

## 2. 票面息 and 債券 delete seams (`service::bonds::delete_coupon`, `service::bonds::delete`)

- [x] 2.1 Add `store::bonds::bond_credit(&mut tx, id)` and `store::bonds::coupon_credits_for_bond(&mut tx, bond_id)`, make `store::bonds::delete_coupon` and `store::bonds::delete_with_coupons` `&mut sqlx::SqliteConnection`-only (dropping the pool-taking wrappers), implement `service::bonds::delete_coupon` and `service::bonds::delete` to reverse recorded credits and retire `CandidateKey::Coupon` / `CandidateKey::BondEnd` in one transaction, and route `routes::bonds::remove_coupon` and `routes::bonds::remove` through them; verify `cargo test -p wealth-backend bonds` passes.
- [x] 2.2 Add service tests in `backend/src/service/bonds.rs` covering received/unreceived coupon delete, received bond + mixed received/unreceived child coupons cascade delete, deleted-account tolerance, and `NotFound` on missing bond/coupon ids, plus HTTP delete tests in `backend/tests/` and update `docs/investments.md` to document `DELETE /api/bonds/:id` and `DELETE /api/coupons/:id` reversal/retirement; verify `cargo test -p wealth-backend service::bonds` and `cargo test --test receives` pass.

## 3. Verification

- [x] 3.1 Run `cargo test`, `cargo clippy --all-targets -- -D warnings`, and `cargo fmt --check`, and restart the detached `wealth-backend` server on `http://127.0.0.1:8787` confirming `/api/health` (or an API endpoint) answers.

## Workflow follow-up

- Archive the change with `openspec-archive-change` (syncing delta specs into `openspec/specs/`) once implementation and verification pass.
