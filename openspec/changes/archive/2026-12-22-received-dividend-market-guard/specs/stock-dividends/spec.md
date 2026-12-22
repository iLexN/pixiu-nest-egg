# Spec Delta

## ADDED Requirements

### Requirement: Received dividend market immutability

While `received_amount` is non-NULL, an update whose `stock_id` would move the dividend to the other market SHALL be rejected with a validation error naming `stock_id`; neither the row, the credited account, nor the month item SHALL change. Correction is done by clearing 實收派息 first, then repointing and re-receiving.

#### Scenario: Cross-market repoint of a received dividend is rejected

- **WHEN** the user patches an HK dividend received at `909.83` with the `stock_id` of a US stock
- **THEN** the request is rejected with a validation error naming `stock_id`, the stored row remains an HK dividend received at `909.83`, and neither the credited HKD account nor the `div:<id>` month item changes

#### Scenario: Clearing in the same request does not bypass the guard

- **WHEN** one patch both supplies a cross-market `stock_id` and clears `received_amount` on a received dividend
- **THEN** the request is rejected with a validation error naming `stock_id` and nothing changes; the user clears the receipt in a separate request first
