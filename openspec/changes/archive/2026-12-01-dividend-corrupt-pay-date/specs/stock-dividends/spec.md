# Spec Delta

## MODIFIED Requirements

### Requirement: Snapshot stability and refresh

Stored snapshots SHALL NOT change when trades are later added, edited, or deleted; the system SHALL offer an explicit snapshot refresh that re-derives both values from trades on or before the record's (possibly edited) pay_date. The refresh resolves the date against the request's `pay_date` when supplied (a malformed one is a validation error on `pay_date`) and otherwise against the stored `pay_date` — a stored value that fails to parse is a data problem, reported as 409 conflict, never a request error.

#### Scenario: Refresh re-derives snapshots

- **WHEN** trades before the pay_date change after a dividend was recorded
- **THEN** the stored snapshots stay unchanged until the user runs the snapshot refresh

#### Scenario: Corrupt stored pay_date on refresh

- **WHEN** a dividend's stored `pay_date` cannot be parsed and the user requests a snapshot refresh without supplying a new `pay_date`
- **THEN** the request fails with 409 conflict and nothing changes

#### Scenario: Malformed pay_date in the request stays a validation error

- **WHEN** the user requests a snapshot refresh while supplying a `pay_date` that is not a `YYYY-MM-DD` calendar date
- **THEN** the request fails with a validation error naming `pay_date` and nothing changes
