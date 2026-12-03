# Proposal

## Why

Code review of `2c08217` (params-structs refactor) flagged three small standards nits in `service/`: a duplicated `MpfAccountFields` literal across two tests, a fully-qualified `crate::calc::LiquidityTiersInput` where the function is already imported, and a `patch.note.clone().flatten()` that clones an `Option<String>` only to feed a borrowed field. All are mechanical cleanups inside the change's own churn surface.

## What Changes

- `service/mpf.rs` tests: extract the twice-repeated `mpf::MpfAccountFields` literal into an `account_fields()` helper beside `balance_patch` (still spells out every field — no `Default`).
- `service/overview.rs`: import `LiquidityTiersInput` via the existing `use crate::calc::{...}` and drop the fully-qualified path at the call site.
- `service/months/write.rs`: replace `patch.note.clone().flatten()` + `note.as_deref()` with `patch.note.as_ref().and_then(|note| note.as_deref())` — the update branch's `merge_text` clone stays (its signature consumes `Option<Option<String>>`).

## Capabilities

### New Capabilities

_(None — pure cleanup; `.openspec.yaml` sets `skip_specs: true`.)_

### Modified Capabilities

_(None — zero behavior drift.)_

## Impact

- `backend/src/service/{mpf,overview,months/write}.rs` — three small edits.
- Frontend / OpenAPI / DB / specs / docs: no changes.
