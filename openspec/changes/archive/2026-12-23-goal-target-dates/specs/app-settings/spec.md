# Spec Delta

## ADDED Requirements

### Requirement: 目標 target date inputs

The 目標 section SHALL edit four optional target dates — `goal1_target_date`, `goal2_target_date`, `goal3_target_date`, and `final_target_date` — beside the existing goal fields. Each date field SHALL use the app's standard `YYYY-MM-DD` date input, initialize from the stored setting, and patch `null` when saved blank.

#### Scenario: Form offers the four dates

- **WHEN** the user opens the 目標 edit form
- **THEN** it offers 1st, 2nd, 3rd, and Final 目標日期 fields initialized from their stored values

#### Scenario: Saving sends only the section fields

- **WHEN** the user enters 1st 目標日期 `2027-06-30` and saves the 目標 section
- **THEN** `PATCH /api/settings` carries `goal1_target_date` `2027-06-30` with the other 目標 section fields and no unrelated settings fields

#### Scenario: Blank clears a date

- **WHEN** a stored target date is blanked in the form and saved
- **THEN** its field is patched to `null`

### Requirement: 目標 target date summary

While at least one target date is set, the 目標 section's read-only summary SHALL show the four dates or `—` so stored deadlines are visible without opening the form. While none are set, the section SHALL NOT gain a persistent all-empty target-date summary line.

#### Scenario: Stored dates visible

- **WHEN** 1st and Final target dates are stored
- **THEN** the section summary shows those dates and `—` for the unset 2nd and 3rd dates without opening the form

#### Scenario: No dates stays compact

- **WHEN** no target dates are stored
- **THEN** the section keeps its existing compact summary without an all-empty target-date line
