# Spec Delta

## ADDED Requirements

### Requirement: Bond receive credit amount validation

`POST /api/bonds/:id/receive` SHALL reject a negative `credit_amount` with a validation error naming `credit_amount`, and nothing SHALL change — the bond stays unreceived, no cash account moves, and no month item is recorded.

#### Scenario: Negative credited amount rejected

- **WHEN** the user 收訖's a bond supplying `credit_amount` `-99500`
- **THEN** the request is rejected with a validation error naming `credit_amount`, the bond stays unreceived, and no cash account or month item changes

#### Scenario: Zero credited amount accepted

- **WHEN** the user 收訖's a bond supplying `credit_amount` `0`
- **THEN** the receipt applies: the bond is stored received and the cash account is unchanged
