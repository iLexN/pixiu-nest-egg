# Proposal

## Why

The money half of 收訖 is re-implemented in four services:
`deposits::receive`, `bonds::receive`, `bonds::update_coupon`, and
`dividends::update`. Each one runs cash credit → stamp
`credited_account_id`/`credited_amount` → record the month-item candidate.
The two PATCH transitions also duplicate the no-in-place-amount-edit rule and
the `(before, after)` match, and their callers carry an ordering invariant:
unrecord must run before the stamp is cleared (learning `l-3c1501f6`). The
2026-12-22 audit hardening had to land the same money guard four times. The
architecture review (candidate 1) proposed deepening this into one module.

## What Changes

- New `service::receipt` module, keyed by
  `ReceiptKey { DepEnd, BondEnd, Coupon, Div }`, with three calls:
  `receive` (credit → stamp → record), `clear` (unrecord → clear the stamp),
  and `settle` (the PATCH before/after pair, including the
  no-in-place-amount-edit rule).
- Each domain service keeps load, merge, validation, and its guarded row
  write, then calls the Receipt module inside the same transaction.
- Principal `mark_received` (deposits, bonds) stops writing the credit
  columns. The Receipt module stamps them after the guarded write.
- `candidates::unrecord(DepEnd)` reverses the stored deposit credit, so
  `clear` is correct for every key. Nothing reaches this path today
  (ADR-0008: no un-receive).
- `cash_movement::reverse`/`refund` delegate to `shift`, so the
  deleted-account rule has one body.

Pure refactor. HTTP behavior is unchanged except for one precedence edge:
a PATCH that is both stale (a concurrent receipt change) and an amount edit
now answers 409 instead of 400. No spec pins this. Set `skip_specs: true`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None.

## Impact

- `backend/src/service/receipt.rs` (new), `service/{deposits,bonds,dividends,cash_movement}.rs`, `service/months/candidates.rs`
- `backend/src/store/{deposits,bonds}.rs`
- No migration, route, or OpenAPI change.
- Docs: GLOSSARY "Receipt module", ADR-0010 amendment, wiring notes in `docs/deposits.md` and `docs/investments.md`.
