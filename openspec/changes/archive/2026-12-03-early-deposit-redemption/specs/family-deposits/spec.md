# Spec Delta

## MODIFIED Requirements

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
