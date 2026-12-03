---
title: too_many_arguments is forbidden workspace-wide; functions over 7 params take a params struct
author: ILexN
date: 2026-12-03
branch: main
id: l-8b8dd31a
scope: repo
status: active
src: agent
touches:
  - Cargo.toml
  - backend/src/calc/overview.rs
  - backend/src/service/aia.rs
  - backend/src/service/cash_accounts.rs
  - backend/src/service/months/book.rs
  - backend/src/service/months/write.rs
  - backend/src/service/mpf.rs
  - backend/src/service/overview.rs
  - backend/src/service/stocks.rs
  - backend/src/service/year_review.rs
---

## Decided
`too_many_arguments = "forbid"` in `[workspace.lints.clippy]` — the repo's first forbid-level lint (the others are warn-level editor-parity). forbid was chosen over deny because `-D warnings`/deny can be suppressed by an item-level `#[allow]` — exactly how the 14 allows existed; forbid makes the attribute itself a compile error (E0453). The convention the lint now enforces: a function over 7 params takes a named params struct defined beside it — `*Fields` in `store/` (insert/update pairs share one struct of the writable columns; pair-specific scalars like market/sort_order/id stay regular args), `*Input` in `calc/` (pre-existing convention: `MoneyMasterInput`, `LiveTotalsInput`).

## Tried and ruled out
- `deny` or relying on `-D warnings` in CI: both still permit `#[allow]` on the item, which is what created the problem.
- Reusing `models::New*` request bodies as store params: they're the API contract and mismatch store needs (resolved vs optional fields; update paths carry derived/audit fields like `price_updated_at`/`now`/`prev_*` that `New*` lacks).
- Owned `String` fields in the structs: forces clones and consumes values callers still need (e.g. aia's `now` is reused after the insert). Borrowed `&'a str`/`Option<&'a str>` fields with `.as_deref()` at call sites instead.

## Watch out
- `forbid` has no escape hatch — not even in tests or for a quick spike; a function that legitimately needs >7 params must take a struct.
- The archived change is `openspec/changes/archive/2026-12-03-params-structs/`.
- In the code: `StockFields`/`MonthFields`/`MonthItemFields`/`MpfAccountFields`/`CashAccountFields`/`AiaEventFields`/`YearReviewFields` (store), `LiquidityTiersInput` (calc/overview.rs), forbid entry at `Cargo.toml:15`.
