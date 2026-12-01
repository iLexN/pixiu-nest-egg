---
title: "zhuan-wei-dingqi shares service::deposits::convert_plan — dep-start item and huoqi debit confirmed"
author: ILexN
date: 2026-12-01
branch: main
id: l-c0c5b1e9
scope: repo
status: active
replaces: l-2bfe6f02
src: agent
touches:
  - backend/src/service/deposits.rs
  - backend/src/routes/forecast.rs
  - backend/src/service/months.rs
---

## Verified (2026-12-01)
The earlier bypass is fixed and holding: POST /api/forecast-items/{id}/convert routes through `service::deposits::convert_plan`, which shares the placement path with `create` — insert, optional 活期 debit (`debit_account_id`, no server default), and the start month's `dep-start:<id>` item. Delete reverses the debit and removes the item; tests pin all three arms (item recorded + plan deleted, debit applied, overdraft keeps the plan).

## Watch out (still true)
- A month showing a dep-start 建議 for a new deposit means it was inserted through store::deposits::insert_deposit directly, not through the service. Check for new callers bypassing service::deposits.
- The forecast anchors on the current month's start_cash (月初). Only while that is unset does a 活期 debit double count with the placement.
- File drift in the old learning's touches list: backend/src/models/overview.rs no longer exists.
