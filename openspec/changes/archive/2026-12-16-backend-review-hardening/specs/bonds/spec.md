# Spec Delta

## MODIFIED Requirements

### Requirement: Coupon receipt reversal and editability

Clearing `received_amount` SHALL reverse the recorded credit on the account it went to and delete the `coupon:<id>` item in whichever month it sits, together with any dismissal of that key. A coupon SHALL be editable and deletable regardless of status, with one exception: updating a coupon so `received_amount` changes from one non-NULL value to a different non-NULL value SHALL be rejected with a validation error naming `received_amount`, and nothing — neither the row, the credited account, nor the month item — SHALL change. Correcting a received amount is done by clearing the receipt first and then re-receiving. Re-submitting the same amount, or editing other fields of a received coupon while the amount stays unchanged, SHALL remain permitted.

#### Scenario: Clearing reverses the credit

- **WHEN** the user clears `received_amount` on a received coupon
- **THEN** the cash account that was credited loses the amount and the `coupon:<id>` item is deleted

#### Scenario: Clearing after the pay date moved

- **WHEN** a coupon received with its `coupon:<id>` item in `2026-10` is updated in one request to `pay_date` `2026-11-15` with `received_amount` cleared
- **THEN** the credit is reversed and no `coupon:<id>` item remains in `2026-10` or `2026-11`

#### Scenario: Direct amount edit on a received coupon is rejected

- **WHEN** the user patches a coupon received at `1000` with `received_amount` `1200`
- **THEN** the request is rejected with a validation error naming `received_amount`, the stored amount stays `1000`, and neither the credited account nor the `coupon:<id>` item changes

#### Scenario: Unchanged amount and other fields stay editable

- **WHEN** the user patches a coupon received at `1000` with `received_amount` `1000` plus a new note, or with only a note edit
- **THEN** the update succeeds and the credit and month item are undisturbed
