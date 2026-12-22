# Spec Delta

## ADDED Requirements

### Requirement: 現價 input validation

A manually entered 現價 SHALL be rejected with a validation error when negative, on both stock creation and update; nothing SHALL be stored. Zero SHALL remain accepted and follows the no-現價 exclusion from market-value totals. PE, EPS, high52 and low52 stay sign-free — negative earnings are legitimate.

#### Scenario: Negative price rejected on update

- **WHEN** the user enters 現價 `-140` for `匯豐`
- **THEN** the request is rejected with a validation error and the stored price is unchanged

#### Scenario: Negative price rejected on create

- **WHEN** the user creates a stock with 現價 `-1`
- **THEN** the request is rejected with a validation error and no stock is stored
