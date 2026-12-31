# Tasks

## 1. Month-gap helper in `calc`

- [x] 1.1 Add a private helper in `backend/src/calc/assessment.rs` that returns the whole calendar months a late goal runs past its 目標日期, using clamped month addition and rounding any part-month up; verify through the sentence test (2028-12-31 → 2029-03-21 = 3, a clamped exact anniversary = 2, a 5-day overshoot = 1) and the helper-only cases: 2029-01-31 → 2029-02-28 = 1, a non-clamped anniversary 2026-12-31 → 2027-01-31 = 1, and the `NaiveDate::MAX` step returning the count it reached without a panic.
- [x] 1.2 Confirm `cargo test -p wealth-backend calc::assessment` passes with the new helper tests and no existing rule test changed.

## 2. Sentence and goal labels

- [x] 2.1 Compose the lag into `eta_after_target`'s `text` as a trailing full-width parenthetical, and verify `calc::assessment`'s `eta_after_target_fires_per_late_goal` asserts the full new sentence `1st 目標的預測日期 2028-01-15 已晚於目標日期 2026-12-31（遲 13 個月）。` (12 months 15 days, rounded up).
- [x] 2.2 Carry the four goal names as a `calc` `GoalName` enum (`1st 目標`, `2nd 目標`, `3rd 目標`, `最終目標`) assigned by `service::assessment`'s `goal_eta_rows`, and verify `eta_after_target_fires_with_a_rate_and_a_goal_set` asserts the sentence's shape — prefix, 目標日期, `（遲 … 個月）。` tail, a positive whole count — rather than absolute dates or month counts, because its 預測日期 derives from today; `goal_eta_rows_name_each_goal_the_advice_does` pins the four rows' variants.
- [x] 2.3 Update `docs/assessment.md` to note that this rule cites the goal by its advice-line `GoalName` (its own names, not the 總覽 card's short row labels) and closes with the rounded-up month count, and verify the table row and the sentence-composition paragraph read true against the code.

## 3. Integration checks

- [x] 3.1 Run `cargo test`, `cargo clippy --all-targets --all-features -- -D warnings`, and `cargo fmt --check`, and verify all pass.
- [x] 3.2 Run `openspec validate eta-late-months --strict` and verify the delta spec and artifacts validate.

## Workflow follow-up

- Restart the running backend on `127.0.0.1:8787` so the 評估 page shows the new sentence against the live `data/wealth.db`.
- Archive with `openspec-archive-change`, syncing the `assessment` delta into `openspec/specs/assessment/spec.md`.
