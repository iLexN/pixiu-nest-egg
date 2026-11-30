# Spec Delta

## ADDED Requirements

### Requirement: Deleting a dividend reverses its receipt

Deleting a dividend via `DELETE /api/dividends/:id` SHALL remain permitted regardless of status and SHALL, in one transaction, reverse any recorded credit on the account it went to (skipping a deleted account) and retire the `div:<id>` item in whichever month it sits together with any dismissal of that key before removing the row.

#### Scenario: Deleting a received HK dividend reverses credit and retires item

- **WHEN** a received HK dividend that credited `HS` `909.83` and recorded a `div:<id>` item is deleted via `DELETE /api/dividends/:id`
- **THEN** `HS` loses `909.83`, the `div:<id>` item and any dismissal of that key are removed, and the dividend is deleted

#### Scenario: Deleting a received US dividend reverses IBKR USD credit

- **WHEN** a received US dividend that credited the IBKR USD broker account `8.93` is deleted via `DELETE /api/dividends/:id`
- **THEN** the IBKR USD broker account loses `8.93` and the dividend is deleted

#### Scenario: Deleting a dividend whose credited account was removed still succeeds

- **WHEN** a received HK dividend whose credited cash account was later deleted is deleted via `DELETE /api/dividends/:id`
- **THEN** no cash account changes, the `div:<id>` item and any dismissal are removed, and the dividend is deleted

#### Scenario: Deleting an unreceived dividend retires accepted or dismissed candidate

- **WHEN** an unreceived HK dividend with an accepted `div:<id>` month item or dismissal tombstone is deleted
- **THEN** the month item and dismissal are removed and no cash account changes
