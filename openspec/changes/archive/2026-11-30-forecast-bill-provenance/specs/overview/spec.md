# Spec Delta

## ADDED Requirements

### Requirement: Forecast bill default provenance

Each forecast month SHALL carry `bill_from_default`: `true` exactly when the month's `bill` is the recurring quarter-month default (−`forecast.bill_amount` on a Jan/Apr/Jul/Oct month with no stored `bill` forecast items), `false` when stored `bill` items produce the month's `bill` or `bill` is absent.

#### Scenario: Default bill marks provenance

- **WHEN** `m` is Jan, Apr, Jul or Oct and no `bill` items exist
- **THEN** `bill` is −`forecast.bill_amount` and `bill_from_default` is `true`

#### Scenario: Stored bill replaces the default and its provenance

- **WHEN** `m` is a quarter month with one or more stored `bill` forecast items
- **THEN** `bill` is the items' Σ and `bill_from_default` is `false`

#### Scenario: Non-quarter month has no default

- **WHEN** `m` is not Jan, Apr, Jul or Oct and no `bill` items exist
- **THEN** `bill` is absent and `bill_from_default` is `false`

## MODIFIED Requirements

### Requirement: Forecast projection block

`GET /api/forecast` SHALL return a `months` array mirroring the sheet's `預測` grid `A20:H36`: seven entries for the current calendar month through current +6, each carrying `month` (`YYYY-MM-01`) and the sheet's rows as derived fields — `start`, `salary`, `spend`, `deposit_finish`, `interest`, `interest_components`, `bill`, `bill_from_default`, `cells`, `deposit_return`, `cash`, `locked`, `semi_liquid`, and `ref_check`.

#### Scenario: First column anchors on 月初

- **WHEN** the current month `2026-09` has `start_cash` `23746.72`, salary `52700`, `living_budget` `14900`, and no deposits, plans, bills or receipts in the month
- **THEN** month `2026-09` reports `start` `23746.72`, `salary` `52700`, `spend` `-14900`, and `cash` approximately `61546.72`

#### Scenario: Start falls back to live cash

- **WHEN** the current month has no stored `start_cash` and the `cash` manual rows total `32934.62`
- **THEN** the first month's `start` is `32934.62`

#### Scenario: Chained start

- **WHEN** month `2026-09` derives `cash` `61546.72`
- **THEN** month `2026-10` reports `start` `61546.72` regardless of `2026-10`'s own `start_cash`

#### Scenario: Deposit finish and interest

- **WHEN** deposits SC-9632 `110000` and SC-7006 `35000` end `2026-10-12` with interest `993` and `285`, and a `145`-HKD dividend pays in `2026-10`
- **THEN** `2026-10` reports `deposit_finish` `145000` and `interest` includes `993 + 285 + 1423` equivalents — `interest` totals `993 + 285 + 145` plus any coupons due that month

#### Scenario: Real deposit placed in the month

- **WHEN** deposit `9077` with `principal` `55000`, bank `SC`, `start_date` `2026-09-30` exists and the window starts at `2026-09`
- **THEN** the `2026-09` `sc_deposit` cell lists it in `placements` and its `cash` is `55000` lower than it would be without the deposit

#### Scenario: Quarter month bill

- **WHEN** `forecast.bill_amount` is `2158` and the window covers `2027-01`
- **THEN** `2027-01` reports `bill` `-2158` and `2027-02` reports no `bill`
