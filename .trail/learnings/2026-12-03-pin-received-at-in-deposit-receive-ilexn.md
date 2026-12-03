---
title: Pin received_at in deposit receive test fixtures
author: ILexN
date: 2026-12-03
branch: main
id: l-5fcc842e
scope: repo
status: active
src: agent
touches:
  - GLOSSARY.md
  - backend/src/routes/deposits.rs
  - backend/src/service/deposits.rs
  - backend/src/service/family.rs
  - backend/src/store/deposits.rs
  - backend/src/store/family.rs
  - backend/tests/receives.rs
  - docs/deposits.md
  - frontend/src/components/DepositReceiveForm.vue
  - frontend/src/views/FamilyDepositsView.vue
---

## Watch out
A receive call that omits `received_at` defaults it to the date the test runs on, so pairing that with a far-future fixture `end_date` (e.g. 2099) exercises early redemption instead of a plain receipt: `end_date` is stored as the received date and the dep-end item lands in the received month, not the fixture's end month. When a test intends an on-time or late receipt, send `received_at` explicitly at or after the fixture `end_date`.

In the code:
- `service::deposits::receive` stores `end_date = min(end_date, received_at)` and appends `提早贖回，原到期 <old end_date>` to note1 when the received date precedes the contract date; family `mark_received` mirrors it on `note`.
- Examples of pinned fixtures: `routes::deposits::tests::corrected_interest_flows_into_the_cash_credit`, `backend/tests/receives.rs::deposit_receive_credits_cash_and_records_the_month_item`.
