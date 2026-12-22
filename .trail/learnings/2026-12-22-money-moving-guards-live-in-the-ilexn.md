---
title: "Money-moving guards live in the UPDATE's WHERE clause, never in a re-read"
author: ILexN
date: 2026-12-22
branch: main
id: l-e395719f
scope: repo
status: active
src: agent
touches:
  - backend/src/prices.rs
  - backend/src/routes/bonds.rs
  - backend/src/routes/deposits.rs
  - backend/src/routes/mod.rs
  - backend/src/service/bonds.rs
  - backend/src/service/deposits.rs
  - backend/src/service/dividends.rs
  - backend/src/service/settings.rs
  - backend/src/service/stocks.rs
  - backend/src/store/bonds.rs
---

## Decided
- For state transitions that move money (receive/收訖), the already-done check must be part of the atomic write itself: the UPDATE carries the guard in its WHERE clause and returns `rows_affected`; zero rows means a concurrent write won, the service returns `Err(Conflict)`, and the transaction rollback undoes the credit automatically.
- Irreversible transitions (bond/deposit principal receive) guard with `AND received_at IS NULL`. PATCH transitions (coupon/dividend) guard with optimistic concurrency on the value the decision was based on: `AND received_amount IS ?` bound to the pre-transaction value — SQLite `IS` is NULL-safe equality, so one predicate covers both NULL and non-NULL.
- The pre-transaction guards stay as cheap fast paths but are no longer load-bearing.

## Tried and ruled out
- Re-reading the row inside the transaction: correctness then depends on SQLite journal-mode locking subtleties (rollback-journal SHARED-lock serialization vs WAL snapshot rules, `SQLITE_BUSY` deadlock outcomes). Behavior must not rest on locking internals, especially since the DB here runs the default rollback-journal mode, not WAL.

## Watch out
- In the code: `store/bonds.rs` `mark_received`/`update_coupon`, `store/deposits.rs` `mark_received`, `store/dividends.rs` `update_dividend` — each returns `rows_affected` and the service maps 0 to `Err(Conflict)`. New money-moving writes should follow the same shape.
- The un-receive direction needs no guard: the reversal reads the stored credit inside the same transaction, so a concurrent reversal already reads nothing and no-ops.

## Why
Two overlapping receive requests both passed the pre-transaction guard and each credited the cash account — silent double money in the one source of truth. Introduced in change `2026-12-22-audit-hardening`.
