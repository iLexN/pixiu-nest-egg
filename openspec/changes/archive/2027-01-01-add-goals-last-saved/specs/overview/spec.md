# Spec Delta

## ADDED Requirements

### Requirement: Goal settings last-saved stamp

The settings SHALL carry the 目標最後更新 stamp — the moment the 目標 settings were last saved — as a single settings entry in the app's audit timestamp form, local time with its numeric offset. The stamp SHALL be absent until a save records it.

#### Scenario: Saving the 目標 fields records the stamp

- **WHEN** `PATCH /api/settings` carries `goal1_amount` `1550000` and succeeds
- **THEN** the 目標最後更新 stamp is present and holds the request's save time as a local RFC 3339 timestamp with a numeric offset

#### Scenario: No stamp before the first save

- **WHEN** no 目標 save has been recorded
- **THEN** the stamp is absent

### Requirement: Every 目標 save renews the stamp

`PATCH /api/settings` SHALL overwrite the stamp with the save time whenever the request carries any 目標 field — the two amounts, the four target dates, or the three constants — whether or not the request changes a stored value.

#### Scenario: Unchanged save still renews the stamp

- **WHEN** `goal1_amount` is already `1550000` and the request again carries `goal1_amount` `1550000` with the other 目標 fields at their stored values
- **THEN** the stamp is overwritten with the new save time

#### Scenario: Clearing a value is a save

- **WHEN** the request carries `goal1_amount` `null`
- **THEN** the amount is cleared and the stamp is overwritten with the save time

### Requirement: Saves without 目標 fields leave the stamp untouched

A `PATCH /api/settings` request that carries no 目標 field SHALL leave the stamp untouched. A request rejected for an invalid 目標 value SHALL leave the stamp unchanged.

#### Scenario: Other settings leave the stamp untouched

- **WHEN** the stamp holds an earlier save time and the request carries only `salary`
- **THEN** the stamp still holds that earlier save time

#### Scenario: Rejected save records nothing

- **WHEN** the request carries a 目標 field with an invalid value, such as `goal3_years` `0`
- **THEN** the request is rejected with a field error and the stamp is unchanged

### Requirement: Last-saved stamp on the overview response

`GET /api/overview` SHALL return the 目標最後更新 stamp as `goals_last_saved`, the stored timestamp string, absent while no stamp is recorded. The stamp SHALL NOT affect any figure in the `goals` block.

#### Scenario: Stamp echoed

- **WHEN** the stamp holds `2026-12-23T14:05:12+08:00`
- **THEN** the overview response carries `goals_last_saved` `2026-12-23T14:05:12+08:00`

#### Scenario: Stamp absent

- **WHEN** no stamp is recorded
- **THEN** `goals_last_saved` is absent and every `goals` figure is derived exactly as before

### Requirement: 目標 card last-saved stamp

While the overview reports `goals_last_saved`, the 總覽 目標 card SHALL show `最後更新 YYYY-MM-DD HH:mm` — the stamp in local time, to the minute — as small muted text directly after the card title, in the same style as the IBKR card's account number. While the stamp is absent, the card SHALL show no last-saved text and no placeholder. The card SHALL NOT derive the stamp itself.

#### Scenario: Stamp shown after the title

- **WHEN** `goals_last_saved` is `2026-12-23T14:05:12+08:00` and the browser's time zone is UTC+8
- **THEN** the 目標 title is followed by small muted text reading `最後更新 2026-12-23 14:05`

#### Scenario: No stamp yet

- **WHEN** `goals_last_saved` is absent
- **THEN** the 目標 title stands alone, with no `最後更新` text and no `—`
