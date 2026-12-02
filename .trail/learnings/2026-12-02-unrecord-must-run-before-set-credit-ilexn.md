---
title: unrecord must run before set_credit(None)
author: ILexN
date: 2026-12-02
branch: main
id: l-3c1501f6
scope: repo
status: active
src: agent
touches:
  - backend/src/service/bonds.rs
  - backend/src/service/deposits.rs
  - backend/src/service/dividends.rs
  - backend/src/service/ibkr.rs
  - backend/src/service/months.rs
  - backend/src/store/bonds.rs
---

## Watch out
In dividends::update and bonds::update_coupon's un-receive arm, `months::candidates::unrecord` must run BEFORE `set_credit`/`set_coupon_credit(None)`: unrecord loads the stored credit columns to reverse them, and the stamp clear nulls those same columns. Clearing first makes reverse a silent no-op — the cash stays banked. (Caught by dividend_us_receipt_with_withholding_tax: expected usd_cash 0, got 8.93.)
