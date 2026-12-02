# Proposal

## Why

Credit-card debt is currently invisible to the app's cash figures: 半流動資金, 總數 and 流動資產 report HS + 渣打 as if the card balance did not exist, overstating net liquid cash. The user wants 活期 = HS + 渣打 + 信用卡 (e.g. −12000) so the totals reflect what is actually owed.

## What Changes

- `CashRole` gains a third value `card`: an HKD liability account (e.g. 信用卡). Card rows count in the live 活期 sum — every 活期 reader (半流動資金, 月初 snapshot fallback/recapture, forecast `start`, 年結, export) picks them up automatically.
- A card account MAY hold a negative user-entered `amount` (−12000 = 欠款). Bank and broker user-entered amounts stay non-negative. Movement/reversal adjustments can already push any account negative — unchanged.
- 存入活期 is bank-only for HKD: an HKD receipt's `account_id` must name a `bank` account, and the HKD `is_default_receipt` must be a `bank` account — neither a card nor IBKR HKD. USD receipts (US dividends → IBKR USD) are unchanged. The three receipt forms (定期, 債券, 派息) list only bank accounts for HKD.
- 活期調撥: the source stays `bank`-only; the destination may be `bank` or `card` — paying the card down is a move (records nothing, 活期 unchanged).
- Frontend: 設定 → 活期帳戶 role select and display gain 信用卡; the 調撥 destination list includes card rows. The existing `role === 'bank'` selects (扣自, IBKR 轉入 source) and the new bank-only 調撥 source exclude cards; the 存入活期 selects, which filtered by currency only, gain a bank-only filter for HKD.
- Schema: `cash_accounts.role` CHECK widens to `('bank','broker','card')` via table rebuild; no other column changes.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `cash-accounts`: the registry gains the `card` role (HKD liability, negative-allowed, never `is_default_receipt`); the 活期 definition becomes Σ bank + card rows; the move destination accepts bank or card.

## Impact

- **Backend**: `models/cash.rs` (enum), `store/cash_accounts.rs` (`bank_sum`), `service/cash_accounts.rs` (validation, move destination), `service/cash_movement.rs` (`require_hkd_bank` split), `service/overview.rs` (cash_rows filter), new migration.
- **API**: `CashRole` schema gains `"card"` — `frontend/api-types.ts` regenerated; no endpoint changes (`routes::tests::openapi_documents_every_api_operation` unaffected).
- **Frontend**: `SettingsView.vue` (role option, HKD forcing, default-receipt guard, 卡數以負數輸入 hint), `OverviewView.vue` (調撥 lists); other `role === 'bank'` filters unchanged.
- **Docs**: `GLOSSARY.md` (活期 redefined as netted bank + card; new 信用卡 term), `.agents/skills/wealth-api/references/glossary.md` sync, `docs/database.md`, `docs/overview.md`.
