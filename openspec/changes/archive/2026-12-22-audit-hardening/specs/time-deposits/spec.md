# Spec Delta

## ADDED Requirements

### Requirement: Deposit receive interest validation

`POST /api/deposits/:id/receive` SHALL reject a negative corrected `interest` with a validation error naming `interest`, and nothing SHALL change — the deposit stays unreceived, no cash account moves, and no month item is recorded.

#### Scenario: Negative corrected interest rejected

- **WHEN** the user 收訖's a deposit entering 實收利息 `-993`
- **THEN** the request is rejected with a validation error naming `interest`, the deposit stays unreceived, and no cash account or month item changes
