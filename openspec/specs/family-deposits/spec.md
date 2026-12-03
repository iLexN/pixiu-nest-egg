# family-deposits Specification

## Purpose

Tracks time deposits (定期) the user holds on behalf of family members — mum, dad, Irene — as pure records with the same registry and 收訖 lifecycle as the user's own 定期, replacing the workbook's `Mum` and `Dad` sheets while keeping that money entirely outside the user's own totals, cash rows, and monthly ledger.

## Requirements

### Requirement: Family deposit registry

The system SHALL maintain a list of family deposit records separate from the user's own deposits, each carrying a required `holder` (free text naming the family member, e.g. `媽媽`, `爸爸`, `Irene`), an optional `label` (the bank reference, e.g. `SC-9179`), an optional `bank` code, and optional `principal`.

#### Scenario: Recording a family deposit

- **WHEN** the user records a family deposit with holder `爸爸`, label `SC-9024`, principal 300000, start_date `2026-07-20`, end_date `2026-08-31`, interest 920.29, and note `01 Jul 2026 to 31 Aug 2026: 2.60%`
- **THEN** the deposit is stored and appears in the family deposit list under 爸爸

#### Scenario: Filter by holder

- **WHEN** the user lists family deposits for holder `媽媽`
- **THEN** only 媽媽's deposits are returned, earliest end date first

#### Scenario: Editing a family deposit

- **WHEN** the user changes a family deposit's end_date, interest, or note
- **THEN** the stored record is updated and the holder's summary reflects the change on next read

#### Scenario: Deleting a family deposit

- **WHEN** the user deletes a family deposit
- **THEN** it no longer appears in any list or holder summary

### Requirement: Family deposit date, interest and note fields

Each family deposit record SHALL also carry optional `interest` (利息 paid), an optional `start_date` (`YYYY-MM-DD`), a required `end_date` (`YYYY-MM-DD`), and an optional free-text `note` (where the bank's stepped-rate schedule is kept). There SHALL be no numeric rate field.

#### Scenario: Stepped-rate schedule lives in the note

- **WHEN** the user records a family deposit with note `01 Jul 2026 to 31 Aug 2026: 2.60%`
- **THEN** the record stores `start_date`, `end_date`, `interest` and the note, with no numeric rate field

### Requirement: Family deposit list operations

The system SHALL support creating, listing (filterable by holder, by received status, and by end year, ordered by end date), editing, and deleting family deposit records, and SHALL preserve each record's position via a stable `sort_order`.

#### Scenario: Listing filters

- **WHEN** family deposits exist under several holders
- **THEN** the list can be filtered by holder, by received status, and by end year, ordered by end date

### Requirement: Family deposit validation

The system SHALL validate family deposit input before storing it: `holder` MUST be non-empty after trimming; `end_date` MUST be a calendar date in `YYYY-MM-DD` form; `start_date` MUST be a calendar date in `YYYY-MM-DD` form when present; `principal` and `interest` MUST NOT be negative when present; and at least one of `label`, `principal`, or `interest` MUST be present.

#### Scenario: Missing holder

- **WHEN** the user submits a family deposit with a blank holder
- **THEN** the system rejects it with a validation error naming the holder field, and stores nothing

#### Scenario: Malformed end date

- **WHEN** the user submits a family deposit with end_date `2026/13/45`
- **THEN** the system rejects it with a validation error naming the date field, and stores nothing

#### Scenario: Negative amount

- **WHEN** the user submits a family deposit with principal `-5000`
- **THEN** the system rejects it with a validation error naming the principal field

### Requirement: Derived family deposit fields

The system SHALL compute, on read and never store: `total = COALESCE(principal, 0) + COALESCE(interest, 0)`; `status` = `End` once 收訖 (`received_at` set), otherwise active — a deposit stays active past its `end_date` until receipt is confirmed; and `end_month`/`end_year` taken from `end_date`.

#### Scenario: End date reached but unreceived

- **WHEN** a family deposit's end_date is today or in the past and it is not 收訖
- **THEN** its status is active and it is flagged 已到期未收 in the holder's upcoming list

#### Scenario: Received deposit

- **WHEN** a family deposit has `received_at` set
- **THEN** its status is `End` and it leaves the upcoming list

### Requirement: Family deposit 收訖

Each family deposit SHALL carry a `received_at` date (NULL while unreceived). A receive action SHALL mark it received at a date (default today) and may correct `interest` to the amount paid; re-receiving SHALL return 409. Receipt SHALL NOT be reversible, and SHALL NOT credit any `manual_assets` row, create or delete a Month Stat item, or produce a suggestion. Create and edit SHALL NOT auto-mark past end dates received.

When the 收訖日 is earlier than the stored `end_date` — 提早贖回 (early redemption) — the stored `end_date` SHALL shorten to the 收訖日 and `note` SHALL gain a `提早贖回，原到期 <original end_date>` annotation appended to any existing content. A 收訖日 at or after `end_date` SHALL leave `end_date` and `note` unchanged.

The 收訖 form SHALL show a `提早贖回：到期日將改為收訖日` hint while the entered 收訖日 precedes the deposit's `end_date`, and none once it does not.

#### Scenario: Confirm receipt with corrected interest

- **WHEN** the user 收訖's 爸爸's SC-9024 with interest `920.29`
- **THEN** the deposit is stored received, its interest is `920.29`, it leaves 爸爸's upcoming list, and no cash row or month item changes

#### Scenario: Receiving twice

- **WHEN** the user 收訖's a family deposit that is already received
- **THEN** the system responds 409 and nothing changes

#### Scenario: Early redemption shortens end_date

- **WHEN** the user 收訖's a family deposit (end_date `2027-03-01`) entering 收訖日 `2026-12-02`
- **THEN** the stored `end_date` becomes `2026-12-02` and `note` gains `提早贖回，原到期 2027-03-01`

#### Scenario: On-time or late receipt keeps end_date

- **WHEN** the user 收訖's a family deposit entering a 收訖日 at or after its `end_date`
- **THEN** `end_date` and `note` are unchanged

#### Scenario: Form hints at early redemption

- **WHEN** the user enters a 收訖日 earlier than the family deposit's `end_date` in the 收訖 form
- **THEN** the form shows `提早贖回：到期日將改為收訖日`, and hides it once the date is moved to `end_date` or later

### Requirement: Per-holder note

The system SHALL keep one optional free-text note per holder (e.g. Mum's AIA 人壽保險 / 危疾保險 policy lines), updatable through a dedicated action where an empty or `null` value clears it. The note SHALL be returned with the holder's summary and SHALL persist even when the holder currently has no deposits.

#### Scenario: Saving a holder note

- **WHEN** the user sets 媽媽's note to `AIA 人壽保險 B027033487 / 危疾保險`
- **THEN** the summary for 媽媽 returns that note on the next read

#### Scenario: Note survives an empty registry

- **WHEN** 媽媽 has a note and the user deletes her last deposit
- **THEN** 媽媽 still appears in the summary with her note and no deposits

#### Scenario: Clearing a note

- **WHEN** the user submits `null` for 爸爸's note
- **THEN** the summary no longer returns a note for 爸爸

### Requirement: Per-holder summary and history

The system SHALL present a summary grouped by holder — every holder that has deposits or a note — each with its note, its unreceived deposits, and its active principal (Σ principal over the holder's deposits that are not 收訖, whatever their `end_date` — a matured-but-unreceived deposit keeps counting until receipt is confirmed).

#### Scenario: Active principal per holder

- **WHEN** 媽媽 has one unreceived deposit of 100000 ending in the future and five received ones
- **THEN** 媽媽's active principal is 100000 and only the unreceived deposit is in her upcoming list

#### Scenario: Matured deposit counts until 收訖

- **WHEN** 媽媽's deposit SC-9179 of 100000 ended `2026-10-13`, today is `2026-10-13`, and it is not 收訖
- **THEN** 媽媽's active principal still includes 100000 and the deposit is flagged 已到期未收; after 收訖 her active principal drops by 100000

#### Scenario: History by year

- **WHEN** the user selects year 2026
- **THEN** the family deposits ending in 2026 are listed with their holder, interest, and total

### Requirement: Holder block and single upcoming table

The page SHALL show one compact block per holder (name, active principal, note) and a **single** 未到期定期 table across all holders — every unreceived deposit ordered by end date (flagging 已到期未收 where past due) with a 持有人 column plus label, bank, principal, interest, total, start_date, end_date, and note; there SHALL NOT be a separate upcoming table per holder. No per-month rollup table is shown per holder.

#### Scenario: One upcoming table for all holders

- **WHEN** two holders each have an unreceived deposit
- **THEN** the page shows one 未到期定期 table listing both deposits with a 持有人 column, and no per-holder table

### Requirement: Family deposit year filter

The page SHALL also offer a year filter, defaulting to the current year, listing deposits ending in that year.

#### Scenario: Year filter

- **WHEN** the page opens with deposits ending in the current and the next year
- **THEN** the year filter defaults to the current year and lists only that year's deposits

### Requirement: Isolation from the user's own figures

Family deposits SHALL NOT be counted in any figure derived from the user's own deposits: the 定期 summary (active principal, month/bank/year rollups), Overview 已定期 / 半流動資金 / 總數 / 流動資產, Month Stat 利息, `interest_auto`, and deposit suggestions, and the 年結 回顧 定期 figures.

#### Scenario: User figures unchanged

- **WHEN** a family deposit of 300000 with interest 920.29 is created and later 收訖'd
- **THEN** the 定期 summary active principal, the Overview 總數 and 流動資產, and the month's `interest_auto` are identical to their values before the family deposit existed

### Requirement: Display formatting and date entry

Family deposit display SHALL follow the app's conventions: money to 2 decimal places, stored values never rounded. Every `start_date` and `end_date` entry field SHALL present and accept `YYYY-MM-DD` with a calendar picker, and `start_date` SHALL default to today when creating a deposit.

#### Scenario: ISO date entry

- **WHEN** the user opens the 新增 form for a family deposit
- **THEN** the date fields show and accept `YYYY-MM-DD` and start_date is prefilled with today

#### Scenario: Holder picked from a list

- **WHEN** the user opens the 新增 form while 爸爸 already has deposits
- **THEN** the 持有人 field is a dropdown listing 媽媽, 爸爸, Irene (and any other existing holder) plus 其他, and choosing 其他 reveals a text field for a new name

### Requirement: Holder selection list

The `holder` field in the 新增/編輯 form SHALL be a selection list — the default family members 媽媽, 爸爸, Irene plus every holder already present in the data — with an 其他 choice that reveals a text field for a new name; the user SHALL NOT have to type an existing holder's name.

#### Scenario: Holder options offered

- **WHEN** the user opens the 新增 form for a family deposit
- **THEN** the holder field offers 媽媽, 爸爸, Irene and every stored holder, plus an 其他 choice revealing a text field

### Requirement: Adding an upcoming family deposit to Google Calendar

Each row of the 未到期定期 table SHALL offer a 加到日曆 action in its row menu, listed before 編輯. Choosing it SHALL open Google Calendar's new-event editor in a new browser tab, pre-filled with an all-day event on the deposit's end_date. The app SHALL NOT store anything for this action; the user saves the event in Google Calendar. Rows of the year-filtered history table SHALL NOT offer the action.

#### Scenario: Opening the calendar editor

- **WHEN** the user chooses 加到日曆 on an upcoming family deposit with end_date `2027-02-10`
- **THEN** a new tab opens Google Calendar's new-event editor with an all-day event on 2027-02-10 (start `20270210`, exclusive end `20270211`), and no family deposit data changes

#### Scenario: Year-end maturity

- **WHEN** the user chooses 加到日曆 on an upcoming family deposit with end_date `2026-12-31`
- **THEN** the event is all-day on 2026-12-31 with exclusive end `20270101`

#### Scenario: Overdue deposits keep the action

- **WHEN** an unreceived family deposit is past its end_date and shows 已到期未收
- **THEN** its 未到期定期 row still offers 加到日曆

#### Scenario: History rows have no action

- **WHEN** the user opens the row menu of a deposit in the year-filtered history table
- **THEN** the menu does not offer 加到日曆

### Requirement: Family deposit calendar routing

A family deposit whose holder is exactly `Irene` SHALL open the editor on the user's default Google calendar. Every other family deposit SHALL pre-select the calendar named by the `calendar_private_id` setting (see the time-deposits Private calendar setting). While that setting is empty, every family deposit SHALL open on the default calendar.

#### Scenario: Irene goes to the default calendar

- **WHEN** `calendar_private_id` is `7a2rh1um3kbuelitfesq7aggko@group.calendar.google.com` and the user adds an upcoming deposit of holder `Irene` to the calendar
- **THEN** the editor opens without a calendar pre-selection, on the default calendar

#### Scenario: Other holders go to the Private calendar

- **WHEN** `calendar_private_id` is `7a2rh1um3kbuelitfesq7aggko@group.calendar.google.com` and the user adds an upcoming deposit of holder `媽媽` to the calendar
- **THEN** the editor opens with that calendar pre-selected (`src=7a2rh1um3kbuelitfesq7aggko@group.calendar.google.com`)

#### Scenario: No Private calendar set

- **WHEN** `calendar_private_id` is unset and the user adds an upcoming deposit of holder `媽媽` to the calendar
- **THEN** the editor opens on the default calendar

### Requirement: Family deposit calendar event title

The event title SHALL be `定期: 持有人 - 編號 - 銀行`: the prefix `定期: `, then the holder as stored, the label, and the bank's name only (`恒生` for `HS`, `渣打` for `SC`, any other code as itself). Each empty part SHALL be dropped together with its ` - ` separator.

#### Scenario: Full title

- **WHEN** the user adds holder `Irene`, label `HS-0090`, bank `HS` to the calendar
- **THEN** the event title is `定期: Irene - HS-0090 - 恒生`

#### Scenario: Missing parts are dropped

- **WHEN** the user adds a deposit of holder `媽媽` with bank `SC` and no label to the calendar
- **THEN** the event title is `定期: 媽媽 - 渣打`

### Requirement: Family deposit calendar event details

The event details SHALL hold one `label: value` line per field, in this order: 持有人, 到期日, 編號, 銀行, 本金, 利息, 合計, 開始日. Values SHALL use the page's display formatting: money to 2 decimal places with thousands separators, bank as `name (code)`. A field with no value SHALL have no line. The note SHALL NOT be included.

#### Scenario: Full details

- **WHEN** the user adds holder `Irene`, label `HS-0090`, bank `HS`, principal `10000`, interest `28.11`, start_date `2026-11-10`, end_date `2027-02-10` to the calendar
- **THEN** the event details are exactly these lines:
  `持有人: Irene`
  `到期日: 2027-02-10`
  `編號: HS-0090`
  `銀行: 恒生 (HS)`
  `本金: 10,000.00`
  `利息: 28.11`
  `合計: 10,028.11`
  `開始日: 2026-11-10`

#### Scenario: Empty fields are left out

- **WHEN** the user adds a family deposit with no start_date and no bank to the calendar
- **THEN** the details have no `開始日:` line and no `銀行:` line, and the remaining lines keep their order
