# Tasks

## 1. Schema and model

- [x] 1.1 Add `backend/migrations/NNNN_cash_account_card_role.sql` rebuilding `cash_accounts` with `role IN ('bank','broker','card')` (0029-style: INSERT … SELECT preserving ids, `is_default_receipt`, `sort_order`, `updated_at`; recreate `idx_cash_accounts_default` and `idx_cash_accounts_broker`; restore `sqlite_sequence`). Verify `cargo test` passes (tests run migrations on memory DBs).
- [x] 1.2 Add `CashRole::Card` (`"card"`) to `backend/src/models/cash.rs` (`as_str` + `parse`) and verify the crate compiles.
- [x] 1.3 Update `docs/database.md` for the widened `role` CHECK — verify the cash_accounts description names all three roles.

## 2. Backend logic

- [x] 2.1 In `store/cash_accounts.rs` widen `bank_sum` to `WHERE role IN ('bank','card')`; add a test asserting a card row at −12000 drops the sum by 12000.
- [x] 2.2 In `service/cash_accounts.rs` `validate`: `role != Broker ⇒ HKD`; reject `amount < 0` unless `role == Card`; reject `role == Card && is_default_receipt`. Tests: negative card accepted on create and patch; negative bank and negative broker rejected on `amount`; card default rejected.
- [x] 2.3 In `service/cash_movement.rs` split `require_hkd_bank` into the bank-only check (unchanged for `debit_bank`) and a bank-or-card variant; in `service/cash_accounts.rs` `bank_move` use the variant for the destination. Tests: move to card lifts its negative amount and keeps the sum; card as move source rejected on `from_account_id`.
- [x] 2.4 In `service/overview.rs` include `CashRole::Card` in the `semi_liquid.cash_rows` filter so the card row displays. Verify via an overview summary test or the 半流動資金 listing.
- [x] 2.5 HKD 存入活期 is bank-only: `cash_movement::choose` rejects an HKD receipt `account_id` that is not a `bank` account (400 on `account_id`); `cash_accounts::validate` rejects `is_default_receipt` on an HKD non-`bank` account (card or broker). Tests: card and IBKR HKD targets rejected on HKD receipts with nothing changed; USD receipt onto IBKR USD still credits; HKD broker default rejected.
- [x] 2.6 Run `cargo test` and `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` — all clean.

## 3. Frontend

- [x] 3.1 Regenerate types (`cd frontend && pnpm gen:api`) so `CashRole` gains `"card"`; verify `api-types.ts` diffs only in the enum.
- [x] 3.2 `SettingsView.vue`: role select gains 信用卡, HKD forced for `card` like `bank`, `is_default_receipt` disabled/hidden for `card`, role display maps card → 信用卡, and the amount field hints 卡數以負數輸入 for card drafts. Verify `pnpm exec vue-tsc --noEmit`.
- [x] 3.3 `OverviewView.vue` 調撥: source list filters `role === 'bank'`; destination keeps all `cash_rows` (card included). Verify `pnpm exec vue-tsc --noEmit` and `pnpm build`.
- [x] 3.4 Receipt forms (`DepositReceiveForm.vue`, `BondsView.vue`, `DividendReceiveForm.vue`): HKD account lists filter `role === 'bank'`; the USD list (US dividends) is unchanged. `SettingsView.vue`: 預設收款 disabled for HKD non-bank drafts. Verify `pnpm exec vue-tsc --noEmit` and `pnpm build`.

## 4. Terminology and docs

- [x] 4.1 `GLOSSARY.md`: redefine 活期 as the non-broker HKD cash accounts (bank deposits + card liabilities) netted; add 信用卡 under Cash & accounts; note the pay-in-full-on-payday workflow keeps 月初 measurements unaffected. Verify wording stays implementation-free.
- [x] 4.2 Sync `.agents/skills/wealth-api/references/glossary.md` with the changed terms (working rule) — verify no stale 活期 definition remains.
- [x] 4.3 `docs/overview.md` + `docs/DATA_FLOW.md`: note the 半流動資金 cash rows include card liabilities and the 調撥 destination may be a card — verify the flows read correctly.

## 5. Live verification

- [x] 5.1 Restart the backend (`lsof -ti :8787 | xargs kill`; `nohup cargo run -p wealth-backend --bin wealth-backend > /tmp/wealth-backend.log 2>&1 < /dev/null & disown`) and confirm the API answers — the live `data/wealth.db` migrates cleanly.
- [x] 5.2 Create 信用卡 via 設定 → 活期帳戶 (類型=信用卡, −12000): confirm 200, the row lists in 半流動資金, 活期/總數/流動資產 drop by 12000, the card is absent from 扣自/存入活期/轉入/調撥-source lists, and a 調撥 HS→信用卡 succeeds (card → 0).

## Workflow follow-up

- Archive the change after review (`openspec archive`), syncing the delta into `openspec/specs/cash-accounts/` per the standing "Sync now" answer.
