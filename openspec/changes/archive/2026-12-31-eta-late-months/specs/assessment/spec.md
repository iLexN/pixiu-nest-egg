# Spec Delta

## MODIFIED Requirements

### Requirement: 目標 rule — ETA later than 目標日期

Rule `goals.eta_after_target` SHALL fire at 需行動 for each goal row whose `eta_after_target` is true, its `text` naming the goal (`1st 目標`, `2nd 目標`, `3rd 目標`, or `最終目標`), its 預測日期, its 目標日期, and how late it is in whole calendar months with any part-month rounded up.

#### Scenario: A goal behind schedule

- **WHEN** a milestone's `eta` falls after its stored `target_date`
- **THEN** `goals.eta_after_target` fires at 需行動 naming that goal and both dates

#### Scenario: A part-month rounds up

- **WHEN** the 1st 目標's `eta` is 2029-03-21 and its `target_date` is 2028-12-31, a lag of 2 months 21 days
- **THEN** the `text` reads `1st 目標的預測日期 2029-03-21 已晚於目標日期 2028-12-31（遲 3 個月）。`

#### Scenario: A lag of exactly whole months does not inflate

- **WHEN** a goal's `eta` is exactly 2 calendar months after its `target_date`
- **THEN** the `text` reports 遲 2 個月

#### Scenario: A lag shorter than a month

- **WHEN** a goal's `eta` is 5 days after its `target_date`
- **THEN** the `text` reports 遲 1 個月

#### Scenario: All on schedule

- **WHEN** no goal row's `eta` is after its `target_date`
- **THEN** `goals.eta_after_target` does not fire
