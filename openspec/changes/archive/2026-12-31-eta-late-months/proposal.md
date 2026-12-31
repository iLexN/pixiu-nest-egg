# Proposal

## Why

`goals.eta_after_target` fires correctly but tells the reader only *that* a goal is late, not by how much: `1st 的預測日期 2029-03-21 已晚於目標日期 2028-12-31。` leaves the reader subtracting two dates by hand to size the problem. The row it names is also a bare `1st`, while 設定 labels that row's fields `1st 目標金額` and `1st 目標日期`, so the advice reads looser than the rest of the app. The 總覽 card keeps its shorter `1st`/`2nd`/`3rd`/`Final` row labels; `最終目標` is this advice line's own name for the row the card labels `Final`.

## What Changes

- The rule's `text` gains the lag in whole calendar months, rounded up: `1st 目標的預測日期 2029-03-21 已晚於目標日期 2028-12-31（遲 3 個月）。`
- Goal row labels become uniform: `1st 目標`, `2nd 目標`, `3rd 目標`, `最終目標` (today: `1st`, `2nd`, `3rd`, `Final Target`). `GoalEtaFacts::name` has no consumer other than this sentence, so the 總覽 card and 設定 are untouched.
- The 總覽 目標 card, the settings form, and every API shape stay as they are.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `assessment`: the `目標 rule — ETA later than 目標日期` requirement gains the late-by month count in the rule's `text`, plus a scenario pinning the round-up behaviour; its goal-naming sentence now matches the labels used elsewhere in the app.

## Impact

- `backend/src/calc/assessment.rs` — `eta_after_target` composes the parenthetical, and a new pure month-gap helper (ceiling on whole calendar months) with unit tests lives beside it.
- `backend/src/service/assessment.rs` — the four goal names handed to `GoalEtaFacts`, mapped from the 總覽 rows.
- `backend/src/calc/assessment.rs` and `backend/src/service/assessment.rs` tests that pin the exact sentence.
- No route, response shape, database, or frontend change; `frontend/src/api-types.ts` needs no regeneration.
