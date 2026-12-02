# Proposal

## Why

The 收訖 and reversal choreography re-implements the same two knowledge
mappings in ~6 sites each across `service/{deposits,bonds,dividends,ibkr}`:

- **Record side** — `reload stored event → calc builder → record_candidate`:
  `deposits::place` (dep-start), `deposits::receive` (dep-end),
  `bonds::receive` (bond-end), `bonds::update_coupon` (coupon),
  `dividends::update` (div), `ibkr::create` (ibkr). Each site hand-picks its
  store event loader and `calc::candidates` builder — knowledge the
  suggestion read path (`book::load_events`) already centralizes once.
- **Reversal side** — `load stored money ref → reverse verb → retire_candidate`:
  `deposits::delete` (`refund`), `bonds::delete[_coupon]` (`reverse`),
  `dividends::{delete,update}` clear-arm (`reverse`), `ibkr::delete_transfer`
  (`shift`-pair). Three different verbs over three different stored-ref
  shapes, chosen per key at every call site.

A new domain (or a new candidate key) today means editing the enum in
`calc`, the bulk event loader, *and* every write site that could touch the
key — the mapping is scattered, not owned.

## What Changes

- New `backend/src/service/months/candidates.rs` — the write-side twin of
  `book::load_events`. Two `pub(crate)` fns returning
  `Result<(), StoreError>`:
  - `record(conn, &CandidateKey)` — match → store event loader → calc
    builder → `store::months::record_candidate`.
  - `unrecord(conn, &CandidateKey, now)` — match → load stored money ref →
    `reverse`/`refund`/`shift`-pair → `store::months::retire_candidate`.
- Call sites collapse to one line each; the per-domain transaction
  skeleton (load → guard → credit → stamp → commit) stays local where the
  differences live.
- `DepEnd` un-records as retire-only (received deposits can't be deleted —
  no reversal exists); `Trade`/`AiaPay`/`PoolInput` arms are
  `unreachable!` — suggestion-read keys never hit the write path.

## Capabilities

### New Capabilities

_(None — pure refactor; `.openspec.yaml` sets `skip_specs: true`.)_

### Modified Capabilities

_(None — no runtime behavior, API, or spec-level behavior changes.)_

## Impact

- **New**: `backend/src/service/months/candidates.rs` (+ `pub(crate) mod
  candidates` in `service/months.rs` or `service/months/mod.rs`).
- **Production edits**: `service/{deposits,bonds,dividends,ibkr}.rs` —
  ~12 call sites; possibly a `coupon_ids_for_bond` lookup in
  `store/bonds.rs` for the `bonds::delete` loop.
- **Behavior**: identical — same queries, same order, same transaction
  boundaries.
