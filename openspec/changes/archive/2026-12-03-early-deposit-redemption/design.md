# Design

## Context

`dep_end` (`backend/src/calc/candidates.rs`) pins the dep-end item to
`first_of_month(end_date)`, and the auto 利息 component, `derive_rate`, the
`end_year`/`end_month` rollups and the forecast all key off `end_date` too.
`deposits::receive` calls `mark_received` then `candidates::record(DepEnd)`
in one transaction, so `record` reads the already-updated row — an `end_date`
shortened inside `mark_received` is what the candidate sees. Family deposits
write no month item; their `end_date` is display-only. See proposal.md for
motivation.

## Goals / Non-Goals

**Goals:**

- Early 收訖 lands the dep-end item and the auto 利息 in the received month,
  without the user hand-editing `end_date`.
- The contract maturity survives as data, not just in the user's memory.
- Normal (on-time or late) receipts behave byte-for-byte as today.

**Non-Goals:**

- Bond early redemption (`bond-end` has the same latent gap; separate change).
- A dedicated early-redemption flag, status, or column on the deposit row —
  `received_at < original end_date` is recoverable from the note annotation.
- Validating `received_at` against `start_date` — a receipt before placement
  suppresses the derived rate (end not after start) and stays a data oddity,
  not a new error.

## Decisions

1. **Shorten `end_date` rather than teach the calc about `received_at`.**
   `end_date = min(end_date, received_at)` inside `mark_received` moves the
   whole event — dep-end item, 利息 component, derived-rate window, rollups,
   forecast — through existing plumbing. `SuggestionDeposit` doesn't even
   carry a `received_at` date today. The alternative (carry `received_at` into
   `SuggestionDeposit`, make `dep_end` and the interest component pick the
   received month when early) touches the calc layer, the event loaders and
   both spec capabilities for the same observable result — wider blast radius
   for no gain, since the shortened date *is* the truthful model of an
   early-ended deposit.

2. **`min()` rather than unconditional overwrite.** Setting
   `end_date := received_at` on every receipt would move a normal lag receipt
   (matures Mar 30, banked Apr 2) into April — rewriting the specified
   "back-fill the maturity month" behavior for every deposit. `min()` keeps
   that semantics; only early redemption, where the recorded maturity is
   genuinely wrong, is affected.

3. **Annotate the note field; no new column.** `提早贖回，原到期 YYYY-MM-DD`
   appended to `note1` (deposits) / `note` (family) preserves the contract
   date with zero schema churn. A column would cost a migration, a model
   field, codegen and UI surface for a fact needed only for audit. The
   annotation goes in `note1`, which habitually already carries the bank's
   rate schedule — the contract's own metadata stays together.

4. **Service computes, store writes.** `service::deposits::receive` computes
   the shortened date and the annotated note from the loaded deposit;
   `mark_received` just binds them in its UPDATE. Keeps the rule out of SQL
   and mirrors the family's simpler `mark_received` (same computation,
   `note` field).

## Risks / Trade-offs

- [Note grows on each early receipt — but receipt is irreversible (409 on
  re-receive), so it can only happen once per deposit] → no dedup logic
  needed.
- [A receive first attempted *before* this change could have already written
  a dep-end item into a future month row that existed at the time] →
  shortening happens inside the same UPDATE before `candidates::record`
  reads the row, so the item is only ever written to the received month;
  no cleanup path needed.
- [Derived rate over the shortened window now shows the *effective* rate of
  the early-redeemed deposit rather than the contract rate] → intended: it is
  the rate actually earned; the contract schedule stays in `note1`.

## Migration Plan

None — code-only change, no schema or data migration. Already-recorded
deposits are untouched; an early-redeemed deposit whose `end_date` was
hand-shortened before this change (e.g. SC-7573) is already in the target
end state and may optionally gain the note annotation by hand.
