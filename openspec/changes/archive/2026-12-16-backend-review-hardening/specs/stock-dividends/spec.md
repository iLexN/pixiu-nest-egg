# Spec Delta

## MODIFIED Requirements

### Requirement: Dividend gross amount input

**Gross input.** When `gross_amount` is supplied, the system SHALL set `received_amount` = `gross_amount` − tax. The tax is the request's `withholding_tax` when supplied, otherwise the stored `withholding_tax`, otherwise 0. The request's `withholding_tax` SHALL be stored; `gross_amount` itself SHALL NOT be stored. On an already-received dividend, a gross + tax input that would change the net `received_amount` SHALL be rejected under the receipt-edit rule; one that recomputes to the unchanged net is accepted.

#### Scenario: Gross minus tax

- **WHEN** the user supplies `gross_amount` `50` and `withholding_tax` `15` on a pending dividend
- **THEN** the record stores `received_amount` `35` and `withholding_tax` `15`, and `gross_amount` itself is not stored

### Requirement: Dividend receipt reversal

**Reversal.** Clearing `received_amount` SHALL reverse the recorded credit on the account it went to, delete the `div:<id>` item in whichever month it sits together with any dismissal of that key, and clear `withholding_tax`.

**Receipt-edit rejection.** Updating a dividend so `received_amount` changes from one non-NULL value to a different non-NULL value — directly, or through a gross + tax input that recomputes the net — SHALL be rejected with a validation error naming `received_amount`, and nothing — neither the row, the credited account, nor the month item — SHALL change. Correcting a received amount is done by clearing the receipt first and then re-receiving. Re-submitting the same amount, or editing other fields of a received dividend while the amount stays unchanged, SHALL remain permitted.

#### Scenario: Clearing reverses the receipt

- **WHEN** the user clears `received_amount` on a received HK dividend
- **THEN** the credited cash account loses the amount, the `div:<id>` item is deleted, and `withholding_tax` is cleared

#### Scenario: Clearing after the pay date moved

- **WHEN** an HK dividend received with its `div:<id>` item in `2026-09` is updated in one request to a `pay_date` in `2026-10` with `received_amount` cleared
- **THEN** the credit is reversed and no `div:<id>` item remains in either month

#### Scenario: Direct amount edit on a received dividend is rejected

- **WHEN** the user patches a dividend received at `909.83` with `received_amount` `950`
- **THEN** the request is rejected with a validation error naming `received_amount`, the stored amount stays `909.83`, and neither the credited account nor the `div:<id>` item changes

#### Scenario: Gross edit changing the net of a received US dividend is rejected

- **WHEN** the user patches a US dividend received at net `8.93` with `gross_amount` `15` and `withholding_tax` `4`
- **THEN** the request is rejected with a validation error naming `received_amount` and nothing changes

#### Scenario: Unchanged amount and other fields stay editable

- **WHEN** the user patches a dividend received at `909.83` with `received_amount` `909.83` plus a new note, or with only a note or `pay_date` edit
- **THEN** the update succeeds and the credit and month item are undisturbed
