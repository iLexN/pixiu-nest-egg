---
title: Receipt rows cannot change market before their credit is cleared
author: ILexN
date: 2026-12-22
branch: main
id: l-1244acfe
scope: repo
status: active
src: agent
touches:
  - backend/src/service/dividends.rs
  - backend/src/service/receipt.rs
---

## Decided
- A dividend carrying `received_amount` keeps its market until the receipt is cleared. `service::receipt::settle` sees only the before/after amounts, so a cross-market `stock_id` repoint with an unchanged amount is a no-op while the row's market changes; reject it in `service::dividends::update` before the transaction starts.
- Even a patch that clears `received_amount` in the same request is rejected. Reversal and identity mutation stay separate transitions: clear 實收派息, then repoint and re-receive.
- This mirrors the trade market guard, but for dividends it is conditional on being received: pending dividends have no stamped cash credit to reverse.

## Tried and ruled out
- Passing old and new market into the receipt module and moving the money automatically: the module would need domain identity it does not otherwise use, and silently transferring between HKD and USD accounts is not the user's intent.
- Allowing a combined clear-and-repoint: correctness then depends on the exact ordering of every future receipt-rule change, rather than on one explicit state transition per request.

## Watch out
- The guard compares the resolved target market with `existing.market` immediately after stock resolution. Same-market repoints and pending dividends remain allowed.
- In the code: `backend/src/service/dividends.rs` `update`; the amount-only transition is `backend/src/service/receipt.rs` `settle`. Change: openspec `received-dividend-market-guard`.
