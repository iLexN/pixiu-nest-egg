# Proposal

## Why

The 年結 page colours every YoY delta with one rule: positive green, negative red. That is right for the five figures where a rise is the gain (`總數+`, 開心 Pool 收入, 平均回報, invested, 收入), but backwards for the two cost figures — 2026's 支出 of −8.602% (spent less) renders red, and 生活平均支出 of +2.239% (spent more) renders green. A reader scanning the 帳目 group is told the year went badly when it went well.

The app already knows the opposite rule for the same concept: 月結's 生活按年 column is spec'd as green below zero and red above +2%, an inflation tolerance. Only the 年結 page ignores it, so today two pages disagree about the same question.

## What Changes

- 年結's `支出` YoY is coloured by strict sign: below zero green (spent less — favourable), above zero red, zero uncoloured.
- 年結's `生活平均支出` YoY is coloured with the app's existing ±2% tolerance: below zero green, above +2% red, `0…+2%` uncoloured.
- The other five YoY rows keep today's higher-is-better colouring; nothing else on the page changes.
- The colour-direction rule is written into the year-in-review spec, worded like the 月結 page's existing clause, so the two pages read as one convention rather than two ad-hoc ones.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `year-in-review`: the **Year review page** requirement gains the YoY colour rule for its two cost rows (strict sign for 支出, ±2% tolerance for 生活平均支出).

## Impact

- `frontend/src/format.ts` — one shared delta-colouring helper taking a tolerance, so the strict and tolerance variants come from the same place.
- `frontend/src/views/YearReviewView.vue` — a per-row direction flag on the metric definition.
- `frontend/src/views/MonthStatView.vue` — its private `yoyClass` is replaced by the shared helper at the same 2% tolerance; identical output.
- `GLOSSARY.md` — one term naming the cost-metric direction.
- No backend, API, schema, or calculation change: the ratios are already correct, only their colour is wrong.
