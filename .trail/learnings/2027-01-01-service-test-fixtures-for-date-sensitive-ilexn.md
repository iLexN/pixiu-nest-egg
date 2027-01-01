---
title: "Service test fixtures for date-sensitive rules take their dates from the clock, not from literals"
author: ILexN
date: 2027-01-01
branch: main
id: l-7708cf30
scope: repo
status: active
src: agent
touches:
  - ".agents/skills/wealth-api/references/glossary.md"
  - GLOSSARY.md
  - backend/src/calc/aia.rs
  - backend/src/calc/deposits.rs
  - backend/src/calc/mpf.rs
  - backend/src/calc/overview.rs
  - backend/src/calc/yearly.rs
  - backend/src/routes/settings.rs
  - backend/src/service/assessment.rs
  - backend/src/service/forecast.rs
---

## Decided
A service test fixture that feeds a year- or month-sensitive rule takes its dates from the clock (`today()`, `this_month()`), never from a date literal. Reason: a literal only holds while the clock stays inside its range, and nothing marks the fixture when the clock leaves it.

## Tried and ruled out
Hardcoded fixture dates (rows in fixed years, a fixed maturity). Cause for rejection: they pass only while the clock stays inside their range. Swapping in another fixed date, duplicating production constants in the test, or adding a clock seam to production code were all rejected.

## Watch out
- Three mechanisms make a literal fixture fail silently once the clock moves: `history_years` always adds the current year; January is a 差餉 quarter month, so the first forecast column carries the default 差餉; and `goals.invest_target_pace` reads only the current year's 投資目標 row.
- A year-review row exists only for a year that has a month row or a year-review record. A rule keyed on the current year goes quiet when the fixture lacks that year, with no error.
- Relative shapes that work: history rows in `today.year() - 2` and `- 1`; the first forecast month's 差餉 from `calc::BILL_QUARTER_MONTHS` and `DEFAULT_BILL_AMOUNT`; the previous year's heavy buy and the current year's buys, with month rows ending on the current month; an active bond's maturity and coupon at `today + N` days.
- Near a month or year boundary, run the suite under two zones, for example `TZ=Pacific/Pago_Pago` and `TZ=Pacific/Kiritimati`, so both sides of the boundary are exercised.
- A fixture's own clock read and the code's can straddle midnight. Every fixture using relative dates has this property; there is no clock seam.
- Newer clippy versions flag `unnecessary_lazy_evaluations` in `calc/` (`bool::then(|| …)` becomes `then_some(…)`, `or_else(|| …)` becomes `or(…)`). The eager f64 division in `then_some` cannot panic, so behavior is unchanged.
- To compare a copy of `HEAD` with the working tree, give the copy its own `CARGO_TARGET_DIR`. Sharing one lets cargo reuse the working tree's test binary, which makes it look as if `HEAD` contains the working tree's tests.
