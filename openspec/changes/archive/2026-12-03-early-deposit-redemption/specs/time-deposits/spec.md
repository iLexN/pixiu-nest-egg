# Spec Delta

## MODIFIED Requirements

### Requirement: Deposit 收訖
The system SHALL expose `POST /api/deposits/:id/receive`. It marks the deposit received at a date (default today) and MAY correct `interest` to the amount actually received.

It credits exactly `principal + interest` (not user-supplied) under the cash-accounts receipt crediting rule, with receipt currency `HKD`. The request carries `bank_in` (default true) and an optional `account_id` override; the 收訖 form preselects the account matching the deposit's bank when one exists.

When the 收訖日 is earlier than the stored `end_date` — 提早贖回 (early redemption) — the stored `end_date` SHALL shorten to the 收訖日, so the dep-end item, the auto 利息 component, the derived rate, the rollups and the forecast all land in the received month through the existing `end_date` plumbing. A 收訖日 at or after `end_date` SHALL leave `end_date` unchanged. When `end_date` is shortened, `note1` SHALL gain a `提早贖回，原到期 <original end_date>` annotation appended to any existing content, preserving the contract maturity.

The 收訖 form SHALL show a `提早贖回：到期日將改為收訖日` hint while the entered 收訖日 precedes the deposit's `end_date`, and none once it does not.

#### Scenario: One-click maturity

- **WHEN** the user 收訖's a deposit (principal `110000`, interest `993`, ending `2026-10-12`) choosing cash account `渣打`
- **THEN** the deposit is stored received, `渣打` gains `110993`, the `2026-10` month gains a `dep-end` adjustment item of `110993`, and the deposit leaves 未到期定期

#### Scenario: Corrected interest flows into the credit

- **WHEN** the user 收訖's a deposit (principal `110000`, stored interest `993`) entering 實收利息 `1000` and choosing cash account `渣打`
- **THEN** the stored interest becomes `1000`, `渣打` gains `111000`, and the `dep-end` item is `111000`

#### Scenario: Default account when none chosen

- **WHEN** the user 收訖's a deposit with no `account_id` and bank-in on, and HS is the HKD default
- **THEN** HS gains `principal + interest`

#### Scenario: Receipt without a bank-in

- **WHEN** the user 收訖's a deposit with `不存入` selected (`bank_in` false)
- **THEN** only `received_at` and the dep-end item are recorded — no cash account changes

#### Scenario: dep-end item skipped when already stored or monthless

- **WHEN** the deposit's end month already stores its `dep-end:<id>` item or has no month row
- **THEN** the credit and flag apply; the stored item is updated to principal + interest, or none is recorded when the month has no row

#### Scenario: Early redemption shortens end_date

- **WHEN** the user 收訖's a deposit (end_date `2027-03-01`, note1 holding a stepped-rate schedule) entering 收訖日 `2026-12-02`
- **THEN** the stored `end_date` becomes `2026-12-02`, `note1` keeps its schedule and gains `提早贖回，原到期 2027-03-01`, the `2026-12` month gains the `dep-end` item and counts the deposit's interest, and nothing is written to a `2027-03` month

#### Scenario: Early redemption with empty note1

- **WHEN** the user 收訖's early a deposit whose `note1` is empty
- **THEN** `note1` becomes just the `提早贖回，原到期 <original end_date>` annotation

#### Scenario: On-time or late receipt keeps end_date

- **WHEN** the user 收訖's a deposit entering a 收訖日 at or after its `end_date`
- **THEN** `end_date` and `note1` are unchanged and the `dep-end` item stays in the `end_date` month

#### Scenario: Form hints at early redemption

- **WHEN** the user enters a 收訖日 earlier than the deposit's `end_date` in the 收訖 form
- **THEN** the form shows `提早贖回：到期日將改為收訖日`, and hides it once the date is moved to `end_date` or later
