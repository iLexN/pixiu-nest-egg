# Spec Delta

## MODIFIED Requirements

### Requirement: Goals block

`GET /api/overview` SHALL return a `goals` block mirroring the sheet's `J10:M20` milestone tracker and `N13:P16` formula targets. Every derived figure is absent while its inputs are missing or its divisor is zero; the block never reports a derived figure the sheet would show as an error or a blank. `target_date` is the exception: it is stored user-entered goal metadata echoed on read, not a derivation.

#### Scenario: Sheet reproduction

- **WHEN** `current_invest` is `1495563.431`, the saving terms are `30013.27` (monthly saved), `326841.2233` (avg invested), `30400.14056` (money-master monthly), `26362.84273` (running saved) and `4480.899118` (running interest), `n4_rate` `0.03851965006`, the milestone targets `1550000`/`2500000`, budget `14900` with `1.07`/`30`, liquid assets `1951776.034`, salary `52700` with `0.7`, total assets `3579321.076`, and running total change `59918.15472`
- **THEN** `saving_year` ≈ `347656.233`, `saving_month` ≈ `28971.35275`, `passive_return_year` ≈ `57608.58002`, the 1st milestone reports `remain` ≈ `54436.56857` and `years` ≈ `0.1565815982`, the 2nd `remain` ≈ `1004436.569` and `years` ≈ `2.889166002`, `third.target` ≈ `5739480`, `third.remain` ≈ `3787703.966`, `third.years` ≈ `10.23358316`, `final_goal.target` ≈ `11492316.24`, `final_goal.remain` ≈ `7912995.166`, and `final_goal.years` ≈ `11.00528324`

#### Scenario: Constants echoed

- **WHEN** `goals.goal3_inflation` and `goals.goal3_years` are unset and `goals.final_replacement` is `0.6`
- **THEN** the block reports `goal3_inflation` `1.07`, `goal3_years` `30`, and `final_replacement` `0.6`

#### Scenario: Running averages echoed

- **WHEN** the stored month rows produce running averages `saved_avg` `26362.84` and `interest_avg` `4480.90`
- **THEN** the block carries `saved_avg` `26362.84` and `interest_avg` `4480.90`

#### Scenario: Milestone ETA

- **WHEN** a milestone reports `years` `0.4383561644`
- **THEN** `eta` is today + `round(365 × 0.4383561644)` days, `YYYY-MM-DD`

#### Scenario: Missing inputs

- **WHEN** the IBKR rate is unset so `current_invest` is absent
- **THEN** both milestones report absent `remain`/`years`/`eta`, `passive_return_*` is absent, and the formula goals still derive from their own inputs

#### Scenario: Goal reached

- **WHEN** a milestone's `target` is below `current_invest` (or any goal's `remain ≤ 0`)
- **THEN** `remain` still reports the negative figure while `years` and `eta` are absent, marking the goal reached

#### Scenario: Cleared milestone amount

- **WHEN** `goals.goal1_amount` is unset
- **THEN** the 1st milestone reports absent `target`/`remain`/`years`/`eta` while the 2nd milestone and formula goals are unaffected

## ADDED Requirements

### Requirement: Goal target date settings

The settings SHALL carry four optional target dates as `app_meta` keys: `goals.goal1_target_date`, `goals.goal2_target_date`, `goals.goal3_target_date`, and `goals.final_target_date`. `GET /api/settings` SHALL return them as stored (`null` while unset); `PATCH /api/settings` SHALL accept a valid `YYYY-MM-DD` date, including a past date, or `null` to clear. An absent field SHALL leave the stored value untouched; an invalid date SHALL be rejected with a field error and nothing written.

#### Scenario: Target dates round-trip

- **WHEN** the patch carries `goal1_target_date` `2027-06-30` and `final_target_date` `2045-12-31`
- **THEN** settings report those same values and the other target-date fields remain untouched

#### Scenario: Past date accepted

- **WHEN** the patch carries a target date before today
- **THEN** the date is stored rather than rejected

#### Scenario: Null clears a target date

- **WHEN** `goal1_target_date` was stored and the patch carries `null`
- **THEN** settings report `goal1_target_date` `null`

#### Scenario: Invalid date rejected

- **WHEN** the patch carries `goal2_target_date` `not-a-date` or an impossible calendar date
- **THEN** the request is rejected with a field error on `goal2_target_date` and nothing is written

### Requirement: Goal target dates in the goals block

Each milestone and formula goal row SHALL carry `target_date`, the row's stored fixed date in `YYYY-MM-DD` form, absent while unset. The date SHALL NOT affect target, remain, years, pace, or `eta`, and SHALL remain present even when the row's other figures are absent.

#### Scenario: Date independent of derived figures

- **WHEN** `goals.goal1_target_date` is stored but the 1st milestone cannot derive `remain`, `years`, or `eta`
- **THEN** the 1st milestone still reports `target_date` while those derived figures stay absent

#### Scenario: Date does not feed calculations

- **WHEN** the same goal inputs are read with and without a stored target date
- **THEN** target, remain, years, pace, and `eta` are unchanged; only `target_date` and its comparison flag differ

### Requirement: Goal forecast lateness comparison

Each milestone and formula goal row SHALL carry backend-computed `eta_after_target`: `true` only when both `eta` and `target_date` exist and `eta` is strictly after `target_date`; otherwise `false`.

#### Scenario: Forecast after target is late

- **WHEN** a row's `eta` is `2027-02-01` and its `target_date` is `2027-01-31`
- **THEN** `eta_after_target` is `true`

#### Scenario: Equal dates are not late

- **WHEN** a row's `eta` equals its `target_date`
- **THEN** `eta_after_target` is `false`

#### Scenario: Missing or reached forecast is not late

- **WHEN** a row has no `eta` because inputs are missing or the goal is reached
- **THEN** `eta_after_target` is `false` even when `target_date` is set

### Requirement: Corrupt stored goal target dates

A stored goal target date that is not a canonical `YYYY-MM-DD` calendar date SHALL surface as data corruption on `GET /api/overview` (409 conflict), never as a silently omitted, normalized, or substituted date.

#### Scenario: Corrupt stored date conflicts

- **WHEN** an `app_meta` goal target-date key contains a non-date value and the overview is requested
- **THEN** the request fails with 409 conflict rather than rendering the goals block without that date

### Requirement: 目標 card target and forecast dates

The 總覽 目標 card SHALL label its calculated date column **預測日期** and show a separate **目標日期** column after it. Each row SHALL render `target_date` or `—` independently of its derived figures. While `eta_after_target` is `true`, the 預測日期 cell SHALL use the existing negative/red style and carry a screen-reader-only `（遲於目標日期）` note; otherwise it SHALL render normally without that note or any extra visible late label.

#### Scenario: Card shows both dates

- **WHEN** a row reports `eta` `2027-02-01` and `target_date` `2027-01-31`
- **THEN** the row shows `2027-02-01` under 預測日期 and `2027-01-31` under 目標日期

#### Scenario: Late forecast highlighted accessibly

- **WHEN** a row's `eta_after_target` is `true`
- **THEN** its 預測日期 renders in the negative/red style and exposes `（遲於目標日期）` to screen readers, with no additional visible late label

#### Scenario: Equal or early forecast not highlighted

- **WHEN** a row's `eta_after_target` is `false`
- **THEN** its 預測日期 renders normally and carries no late-deadline note

#### Scenario: Target date survives missing figures

- **WHEN** a row has a stored target date but no target amount or derivable forecast
- **THEN** the 目標日期 cell still shows the stored date while unavailable figures render as `—` or the existing reached state

### Requirement: Overview settings captions

The 總覽 目標 and Money Master captions SHALL direct the user to the dedicated top-level 設定 page, not the retired 月結 → 設定 path.

#### Scenario: Captions use the current navigation

- **WHEN** the 總覽 page renders the 目標 and Money Master cards
- **THEN** their settings captions point to 設定 and do not mention 月結 → 設定
