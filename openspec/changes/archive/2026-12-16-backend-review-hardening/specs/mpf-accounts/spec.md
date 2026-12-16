# Spec Delta

## ADDED Requirements

### Requirement: Stored history date integrity

A history row whose stored `recorded_on` is not a valid `YYYY-MM-DD` date is data corruption. Any read that loads it — the year-scoped history read or the overview derivation — SHALL surface a conflict error rather than silently substituting another date or silently dropping the row.

#### Scenario: Corrupt row fails the history read

- **WHEN** a history row's stored `recorded_on` is corrupt and the history is read for its year
- **THEN** the read fails with a conflict error instead of returning rows with a substituted date

#### Scenario: Corrupt row fails the overview

- **WHEN** a history row's stored `recorded_on` is corrupt and the MPF overview is read
- **THEN** the read fails with a conflict error instead of deriving figures with a substituted date or omitting the row's year from the years list

## MODIFIED Requirements

### Requirement: Year-scoped history read

The system SHALL expose MPF history rows only through a history read that requires a year and accepts an optional account. It SHALL return the matching rows, newest first, each with its account, date, contributions, balance, derived rate and net gain, and synthetic marker. The MPF overview read SHALL NOT include history rows. Any integer year SHALL be answered with the matching rows or an empty list — no year value SHALL fail the read.

#### Scenario: Rows of one year

- **WHEN** history holds rows dated `2025-12-31`, `2026-01-31`, and `2026-02-28`, and the history is read for year `2026`
- **THEN** exactly the `2026-02-28` and `2026-01-31` rows are returned, in that order

#### Scenario: Rows of one account

- **WHEN** two accounts each have rows in 2026 and the history is read for year `2026` and the first account
- **THEN** only the first account's 2026 rows are returned

#### Scenario: Year with no rows

- **WHEN** the history is read for a year that has no rows
- **THEN** an empty list is returned, not an error

#### Scenario: Extreme year

- **WHEN** the history is read for the largest representable integer year
- **THEN** an empty list is returned, not an error

#### Scenario: Missing or malformed year

- **WHEN** the history is read with no year, or with a year that is not an integer
- **THEN** the request is rejected with a 400 and no rows are returned

#### Scenario: Unknown account

- **WHEN** the history is read with an account id that names no MPF account
- **THEN** the request is rejected as not found

#### Scenario: Overview without history

- **WHEN** the MPF overview is read
- **THEN** it carries accounts, totals, and note but no history rows, and its last-month and max figures are still derived from all history
