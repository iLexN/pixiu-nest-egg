# Proposal

## Why

A received dividend can currently be repointed to a stock in the other market while its amount is unchanged. The receipt transition then has nothing to settle, so the original currency credit and any HK `div:<id>` month item remain attached to a dividend whose market now says they should not exist.

## What Changes

- **BREAKING for previously accepted inconsistent input:** `PATCH /api/dividends/:id` rejects a `stock_id` change that moves a received dividend across markets, with a validation error naming `stock_id`. The user clears 實收派息 first, then repoints and re-receives.
- Strengthen the receipt rollback regression test so it proves the coupon and dividend rows themselves keep their original received amounts after rejected amount edits.
- Correct the archived receipt-module design's `receive` return type so the change history matches the implementation.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `stock-dividends`: a received dividend's market cannot be changed through `stock_id` until its receipt is cleared.

## Impact

- `backend/src/service/dividends.rs` — validation guard and service regression test.
- `backend/tests/receives.rs` — row-level rollback assertions.
- `openspec/changes/archive/2026-12-22-receipt-module/design.md` — one-line interface correction.
- No schema, frontend, or OpenAPI type changes.
