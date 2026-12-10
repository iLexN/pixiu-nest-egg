# Spec Delta

## ADDED Requirements

### Requirement: Year-scoped history read

The system SHALL expose MPF history rows only through a history read that requires a year and accepts an optional account. It SHALL return the matching rows, newest first, each with its account, date, contributions, balance, derived rate and net gain, and synthetic marker. The MPF overview read SHALL NOT include history rows.

#### Scenario: Rows of one year

- **WHEN** history holds rows dated `2025-12-31`, `2026-01-31`, and `2026-02-28`, and the history is read for year `2026`
- **THEN** exactly the `2026-02-28` and `2026-01-31` rows are returned, in that order

#### Scenario: Rows of one account

- **WHEN** two accounts each have rows in 2026 and the history is read for year `2026` and the first account
- **THEN** only the first account's 2026 rows are returned

#### Scenario: Year with no rows

- **WHEN** the history is read for a year that has no rows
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

### Requirement: History years list

The MPF overview read SHALL list the years available for the history read: every year that has at least one history row, plus the current year, distinct and sorted ascending.

#### Scenario: Years with data plus today

- **WHEN** history holds rows in 2025 and 2026 and today is in 2026
- **THEN** the overview lists years `2025, 2026`

#### Scenario: No history yet

- **WHEN** no history rows exist and today is in 2026
- **THEN** the overview lists year `2026` only

### Requirement: MPF history page

The MPF 記錄 page SHALL show history rows for one selected year and an account selection, with a year select listing the overview's history years and an account select offering `全部帳戶` plus each MPF account in display order. It SHALL open on the current year and 全部帳戶, reload rows when either selection changes, mark synthetic rows `月末補記`, offer a delete action per row, and show `沒有記錄` when no rows match.

#### Scenario: Opening the page

- **WHEN** the user opens MPF → 記錄 in 2026
- **THEN** the year select shows `2026`, the account select shows `全部帳戶`, and all accounts' 2026 rows are listed newest first

#### Scenario: Filtering by account

- **WHEN** the user selects one account in the account select
- **THEN** only that account's rows for the selected year are listed, and the 帳戶 column stays visible

#### Scenario: Empty selection

- **WHEN** the selected year and account have no history rows
- **THEN** the table shows `沒有記錄`

#### Scenario: Deleting a row from the history page

- **WHEN** the user deletes a history row on the 記錄 page
- **THEN** the row disappears from the list under the same selection, and the 總覽 page's last-month and max figures recompute without it on its next load

## MODIFIED Requirements

### Requirement: MPF overview page

The system SHALL present an MPF 總覽 page showing: the portfolio totals header (buy, now, rate, net gain, last-month and max rate and net gain); the per-account table with the same derived columns plus trustee and metadata; and a free-text note for the section. History rows SHALL be shown on the separate MPF 記錄 page, not on 總覽. Contributions and balance SHALL be editable in place from this page.

#### Scenario: Editing a balance from the page

- **WHEN** the user edits an account's 帳戶結存 on the MPF page and saves
- **THEN** the page shows the recomputed rate, last-month, and max figures after reload

#### Scenario: Section note

- **WHEN** the user saves a note on the MPF page
- **THEN** the note is persisted and shown on subsequent loads

#### Scenario: Deleting a stale history row

- **WHEN** the user deletes a history row that recorded a mistyped balance
- **THEN** derived last-month and max figures recompute without that row on next read

#### Scenario: No history on 總覽

- **WHEN** the user opens MPF → 總覽
- **THEN** no history table and no workbook reminder are shown

## REMOVED Requirements

### Requirement: Workbook reminder hint

**Reason**: The workbook is retired and `data/wealth.db` is the only source of truth, so the reminder that `Overview!B6` still reads the frozen `MPF` sheet is no longer true.
**Migration**: None. The 手動步驟提醒 card is removed from the MPF page with nothing to replace it.
