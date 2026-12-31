# Design

## Context

See `proposal.md` — Why.

`calc::assessment::eta_after_target` already receives a `GoalEtaFacts` per goal row carrying `name`, `eta`, `target_date`, and the `eta_after_target` flag the 總覽 already computes; it filters on the flag and formats one sentence. `name` is read nowhere else in the backend, so changing it is contained to `service::assessment`'s four goal rows. `chrono` 0.4.45 is already a dependency of `calc/`, and `calc/` must stay free of sqlx and axum.

## Goals / Non-Goals

**Goals:**

- One sentence per late goal row that states the lag without the reader doing date arithmetic.
- The lag rule lives with the sentence, so the 總覽's `eta_after_target` flag and this rule cannot drift apart.

**Non-Goals:**

- Showing the lag on the 總覽 目標 card; its red style and sr-only `（遲於目標日期）` note stay as specified in `overview`.
- Putting the month count into the assessment's `figures` map — no client reads it, so it stays empty.
- Any change to the row names the card paints, or to 設定's field labels.

## Decisions

**Whole calendar months, computed with clamped month addition, then ceiled.** The whole-month count is the largest `n` where `target_date + n months` is on or before `eta`; when that lands exactly on `eta` the answer is `n`, otherwise `n + 1`. `NaiveDate::checked_add_months` already clamps a short month's end (2029-01-31 + 1 month = 2029-02-28), which is the reading a person expects at month ends, and the loop is bounded by the two dates' own span.

Rejected: dividing the day gap by 30.44 and taking the ceiling. It misreads exact anniversaries — 2028-12-31 → 2029-01-31 is 31 days, which ceilings to 2 months — and it invents a month length the app never stores. Rejected: floor, which understates every lag by up to 29 days and contradicts the spec's round-up requirement. Rejected: exact months plus leftover days (`2 個月 21 天`), which is longest and noisier for the one-month case the advice is usually about.

**The helper is a private `calc` function returning `u32`.** No `RulesInput` field and no `GoalEtaFacts` field is added: both dates are already present, so the lag is derived where it is printed. This keeps the 總覽 read model untouched and avoids a stored-or-computed question nobody has asked.

**The four advice names live in a `calc` enum.** `GoalName` (`One`/`Two`/`Three`/`Final`) renders `1st 目標`/`2nd 目標`/`3rd 目標`/`最終目標` through `Display`, so each literal exists once instead of as free text repeated across `calc` fixtures and `service`. `service::assessment::goal_eta_rows` maps the 總覽 rows to the variants, and swapping two of them now fails a test. `最終目標` is this advice's own name for the row the 總覽 card labels `Final`; the card and 設定 keep their shorter labels.

## Risks / Trade-offs

- Ceiling is coarse at the low end: a goal 1 month and 1 day late reads `遲 2 個月`, not `遲 1 個月`. Accepted — it never understates, and the exact-anniversary scenario in the spec keeps the common month-end case honest. If real data shows this reading too harsh, the same helper can switch to rounding at the half-month mark without touching the sentence shape, and that would be a spec change of its own.
- `checked_add_months` returns `None` only past year 262143; the rule's inputs are stored dates in the current decade, so that step is unreachable, but the helper should still return the count it reached rather than panic if given a wild pair.
- The service-level test (`service::assessment`'s `eta_after_target_fires_with_a_rate_and_a_goal_set`) asserts the sentence's shape only — its `1st 目標` prefix, the stored 目標日期, the `（遲 … 個月）。` tail, and a positive whole count — because 預測日期 derives from today, so an absolute date or month count there would fail on the next calendar day.

## Open Questions

None.
