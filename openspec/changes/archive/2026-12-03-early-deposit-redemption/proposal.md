# Proposal

## Why

The 收訖 flow assumes receipt ≈ maturity: the `dep-end:<id>` month item and the
auto 利息 component are both pinned to the `end_date` month. When a deposit is
redeemed *early* — 提早贖回 — that month is in the future, so the adjustment and
the interest land nowhere visible (and nothing at all is written when the future
month row does not exist yet). The user then hand-edits `end_date` to the
withdrawal date, which works only by accident and erases the contract maturity
from the record.

## What Changes

- On deposit 收訖, `end_date` shortens to `min(end_date, received_at)`: an early
  receipt pulls the dep-end item, the auto 利息 component, the derived-rate
  window, the rollups and the forecast into the received month through the
  existing `end_date` plumbing. On-time and late receipts keep the contract
  date and the existing maturity-month back-fill unchanged.
- When the date is shortened, `note1` gains a `提早贖回，原到期 YYYY-MM-DD`
  annotation preserving the original maturity. Family deposits annotate their
  single `note` field the same way.
- The same `min()` rule applies to family deposit 收訖 for consistency
  (display-only there — family receipts write no month item).
- Both 收訖 dialogs show a `提早贖回：到期日將改為收訖日` hint when the chosen
  收訖日 precedes the deposit's `end_date`.
- New glossary term 提早贖回; `docs/deposits.md` updated.

## Capabilities

### New Capabilities

_(None.)_

### Modified Capabilities

- `time-deposits`: the Deposit 收訖 requirement gains early-redemption behavior
  — `end_date` shortens to the 收訖日 when earlier, and `note1` is annotated with
  the original maturity; the 收訖 form hints when the date entered precedes the
  recorded 到期日.
- `family-deposits`: the Family deposit 收訖 requirement gains the same
  `min(end_date, received_at)` shortening and `note` annotation; the 收訖 form
  hints the same way.

### Deliberately out of scope

- **Bonds**: `bond-end` has the same latent gap (item pinned to the maturity
  month), but bonds already carry `credited_amount`, `maturity_date` is more
  contractual, and early bond redemption has not occurred in the data. A
  separate change can revisit it if it ever does.
- **month-stat**: no delta — shortening `end_date` preserves its end-month
  anchoring automatically.

## Impact

- **Backend**: `service/deposits.rs::receive` computes the shortened date and
  the annotation; `store/deposits.rs::mark_received` and
  `store/family.rs::mark_received` extend their UPDATE with `end_date` and the
  note field. `service/family.rs::mark_received` mirrors the rule.
- **Frontend**: `components/DepositReceiveForm.vue` and
  `views/FamilyDepositsView.vue` 收訖 dialogs add the early-redemption hint. No
  API or model changes — no codegen needed.
- **Docs**: `docs/deposits.md` receive flow, `GLOSSARY.md` 提早贖回 term.
- **Data**: no migration; no repair needed for existing rows.
