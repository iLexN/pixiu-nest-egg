---
title: "收訖's credit stamp is written after the guarded receive, by one receipt module"
author: ILexN
date: 2026-12-22
branch: main
id: l-11e58bb3
scope: repo
status: active
src: agent
touches:
  - GLOSSARY.md
  - backend/src/service/bonds.rs
  - backend/src/service/cash_movement.rs
  - backend/src/service/deposits.rs
  - backend/src/service/dividends.rs
  - backend/src/service/mod.rs
  - backend/src/service/months/candidates.rs
  - backend/src/store/bonds.rs
  - backend/src/store/deposits.rs
  - docs/adr/0010-cash-movement-semantics.md
---

## Decided
- All four credited receivables (定期 principal, 債券 principal, 票面息, 派息) share one sequence: the domain's guarded row write first (0 rows → Conflict, before any money moves), then the receipt module credits the account, stamps credited_account_id/credited_amount, and records the month-item Candidate. Clearing runs unrecord (reverse + retire) before nulling the stamp; that order now lives in one place instead of every caller.
- Principal mark_received no longer writes the credit columns, so principals and PATCH rows follow the same order. This is safe only because everything runs in one transaction.
- unrecord(DepEnd) now reverses the stored deposit credit like BondEnd. No endpoint un-receives a deposit (ADR-0008), but without this a clear on a deposit would null the stamp and leave the cash banked.

## Tried and ruled out
- A pure transition check before the transaction plus a separate apply call: two calls, and the caller still threads the result through.
- Growing the candidates registry with receive/clear: puts cash crediting in the months module and accepts DepStart/Ibkr keys that aren't receipts.

## Watch out
- The amount-edit rejection on PATCH now runs after the guarded write (rollback undoes it). A request that is both stale and an amount edit answers 409, not 400.
- The bond-end Candidate reads credited_amount, so the stamp must land before record. receipt::receive does it in that order.

In the code: backend/src/service/receipt.rs (ReceiptKey, BankInTarget, receive/clear/settle), service/months/candidates.rs unrecord DepEnd arm, store/deposits.rs set_credit/credit, store/bonds.rs set_bond_credit. Change: openspec receipt-module.
