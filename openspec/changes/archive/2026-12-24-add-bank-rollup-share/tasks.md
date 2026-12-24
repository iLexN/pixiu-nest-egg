# Tasks

## 1. Backend share

- [x] 1.1 Add `share: Option<f64>` (doc: Σ principal ÷ total active principal, absent when that total is 0) to `BankRollup` in `backend/src/calc/deposits.rs`, and set it in `bank_rollup` after grouping, from the groups' summed principal; verify `cargo test` passes
- [x] 1.2 Extend `bank_rollup_matches_the_workbook` to assert SC share ≈ 365,000 ÷ 445,000 and HS ≈ 80,000 ÷ 445,000, and add a test where every active principal is empty/0 and each share is `None`; verify `cargo test -p wealth-backend bank_rollup` passes
- [x] 1.3 Update the bank-rollup line in `docs/deposits.md` (Load the 定期 views) to mention each bank's principal share; verify the text reads correctly

## 2. Frontend 佔比 column

- [x] 2.1 Run `pnpm gen:api` in `frontend/` and verify `api-types.ts` `BankRollup` has `share`
- [x] 2.2 In `frontend/src/views/DepositsView.vue` 銀行分佈, add a last `<th scope="col" class="num">佔比</th>` and cell `fmtPercent(bank.share) || '—'`, and widen the empty-state `colspan` to 5; verify `pnpm build` and `pnpm exec vue-tsc --noEmit` pass

## 3. Integration

- [x] 3.1 Run `cargo clippy --all-targets --all-features -- -D warnings` and `cargo fmt --check`; verify both pass
- [x] 3.2 Restart the backend on :8787 and verify `GET /api/deposits/summary` returns SC share ≈ 0.55147 / HS ≈ 0.44853 and 定期 → 總覽 銀行分佈 shows `55.147%` / `44.853%`

## Workflow follow-up

- Archive the change after review, syncing the `time-deposits` delta into `openspec/specs/`.
