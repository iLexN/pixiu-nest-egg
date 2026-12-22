# Design

## Context

ADR-0010 already routes all cash through `service::cash_movement`, and the
month-item side through `service::months::candidates::{record, unrecord}`.
The reversal half of 收訖 is centralized in `unrecord`. The forward half
(credit → stamp → record) and the PATCH state machine are still per-domain.

## Goals / Non-Goals

**Goals:**
- One module owns credit → stamp → record, unrecord → clear, and the
  no-in-place-amount-edit rule for credited receivables.
- Callers no longer carry the unrecord-before-clear ordering.

**Non-Goals:**
- PATCH field merging stays per-domain (ADR-0011).
- 家人 deposits stay record-only and outside the module.
- No endpoint changes. Coupon and dividend 收訖 stays a PATCH of
  `received_amount` (ADR-0008).

## Decisions

- **Seam.** Domain service: load → merge → validate → tx → guarded row
  write (0 rows → `Conflict`) → Receipt call → commit. The guarded write
  stays per-domain because its predicate differs: `received_at IS NULL` for
  principals, `received_amount IS ?` for PATCH rows.
- **Interface.**
  - `receive(conn, key, amount, &BankInTarget, now) -> Result<Option<Credit>, ServiceError>`
  - `clear(conn, key, now) -> Result<(), StoreError>`
  - `settle(conn, key, before, after, &BankInTarget, now) -> Result<(), ServiceError>`
  - `BankInTarget { currency, bank_in, account_id }` bundles the credit
    choice, which keeps the functions under the forbidden
    `too_many_arguments` limit.
- **Narrow key.** `ReceiptKey` has only credited receivables, so `DepStart`
  and `Ibkr` are unrepresentable. `From<ReceiptKey> for WriteCandidateKey`
  feeds `candidates`.
- **Stamp moves out of principal `mark_received`.** All four keys get the
  same sequence (guarded write, then stamp). This is safe because
  everything runs in one transaction: a lost race returns 0 rows and the
  rollback undoes nothing new.
- **`unrecord(DepEnd)` reverses.** Without this, `clear(DepEnd)` would null
  the stamp and leave the cash banked. It's unreachable today, and making it
  correct closes the trap.
- **Labels come from the key.** Coupon → 實收利息, Div → 實收派息, used in the
  amount-edit `Validation` message on `received_amount`.
- Alternative considered: a pure `transition(before, after)` check before
  the transaction plus `apply(tx, …)`. Rejected because it's two calls and
  the caller still threads the result through.

## Risks / Trade-offs

- The amount-edit rejection now runs after the guarded write, and rollback
  undoes it. A request that is both stale and an amount edit returns 409
  instead of 400.
- Tests: the receipt interface tests replace the two per-domain
  `editing_the_amount_of_a_received_*` service tests.
  `backend/tests/receives.rs` stays unchanged as the HTTP contract net.
