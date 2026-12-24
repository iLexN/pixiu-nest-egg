# Proposal

## Why

The 定期 → 總覽 銀行分佈 table shows each bank's 合計, 利息 and 定期, but not how the active principal splits between banks. Today the user works out SC 55.15% / HS 44.85% by hand to see bank concentration.

## What Changes

- The bank rollup in `GET /api/deposits/summary` gains a `share` per bank: the bank's Σ principal ÷ the total active principal, unrounded. It is absent when the total active principal is 0.
- 銀行分佈 gains a last column 佔比 (銀行 | 合計 | 利息 | 定期 | 佔比) showing the share as a percentage to 3 decimals, `—` when absent.

Non-goals: a totals row (always 100%), and a share of 合計.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `time-deposits`: adds a "Bank rollup share" requirement — each bank group of the bank rollup reports its share of the total active principal, shown as 佔比 in 銀行分佈.

## Impact

- Backend: `calc::deposits::BankRollup` (new `share: Option<f64>`) and `bank_rollup`; OpenAPI schema `BankRollup`.
- Frontend: regenerated `api-types.ts`; `DepositsView.vue` 銀行分佈 table.
- Docs: `docs/deposits.md` load-flow note on bank rollups.
- Additive API field; no migration, no breaking change.
