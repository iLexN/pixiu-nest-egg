---
title: "年結's 支出 and 生活平均支出 colour YoY in opposite ways on purpose"
author: ILexN
date: 2026-12-31
branch: main
touches:
  - GLOSSARY.md
  - frontend/src/format.ts
  - frontend/src/views/MonthStatView.vue
  - frontend/src/views/YearReviewView.vue
  - openspec/specs/year-in-review/spec.md
  - openspec/changes/archive/2026-12-31-invert-year-review-spend-yoy-colours/.openspec.yaml
  - openspec/changes/archive/2026-12-31-invert-year-review-spend-yoy-colours/proposal.md
  - openspec/changes/archive/2026-12-31-invert-year-review-spend-yoy-colours/specs/year-in-review/spec.md
  - openspec/changes/archive/2026-12-31-invert-year-review-spend-yoy-colours/tasks.md
---

Decided why 年結's two adjacent cost rows use different colour rules: 支出 uses a strict sign (any rise is red) while 生活平均支出 allows a 2% band before red, matching the ±2% inflation tolerance already spec'd for 月結's 生活按年 column. The user chose this split explicitly; it is not an oversight to 'fix' by unifying the two rows.

Ruled out: strict sign for both (a 0.1% living-spend rise would read as alarming), and the 2% band for both (支出 is a whole-year total the user wants read plainly).

Watch out: the direction of good is domain vocabulary, not CSS taste. The 支出型指標 term in GLOSSARY.md and the colour clause in openspec/specs/year-in-review/spec.md are the source of truth; frontend/src/format.ts's costClass(value, tolerance = 0) encodes both variants through the tolerance argument.
