# Spec Delta

## ADDED Requirements

### Requirement: Deleting a coupon reverses its receipt

Deleting a coupon via `DELETE /api/coupons/:id` SHALL remain permitted regardless of status and SHALL, in one transaction, reverse any recorded credit on the account it went to (skipping a deleted account) and retire the `coupon:<id>` item in whichever month it sits together with any dismissal of that key before removing the row.

#### Scenario: Deleting a received coupon reverses credit and retires item

- **WHEN** a received coupon that credited `HS` `1000` and recorded a `coupon:<id>` item is deleted via `DELETE /api/coupons/:id`
- **THEN** `HS` loses `1000`, the `coupon:<id>` item and any dismissal of that key are removed, and the coupon is deleted

#### Scenario: Deleting a coupon whose credited account was removed still succeeds

- **WHEN** a received coupon whose credited cash account was later deleted is deleted via `DELETE /api/coupons/:id`
- **THEN** no cash account changes, the `coupon:<id>` item and any dismissal are removed, and the coupon is deleted

#### Scenario: Deleting an unreceived coupon retires accepted or dismissed candidate

- **WHEN** an unreceived coupon with an accepted `coupon:<id>` month item or dismissal tombstone is deleted
- **THEN** the month item and dismissal are removed and no cash account changes

## MODIFIED Requirements

### Requirement: Deleting a bond removes its coupons

`DELETE /api/bonds/:id` SHALL remain permitted regardless of receipt status and SHALL, in one transaction, reverse the bond's recorded principal credit and every child coupon's recorded credit (skipping any deleted cash account), retire the `bond-end:<id>` item and every child `coupon:<cid>` item in whichever month they sit together with their dismissals, and remove the bond and all of its coupon records.

#### Scenario: Delete cascades

- **WHEN** a matured bond with six coupon records is deleted
- **THEN** the bond and all six coupons are gone and the API returns them no more

#### Scenario: Deleting a received bond with received coupons reverses credits and retires items

- **WHEN** a bond whose principal credited `HS` `50000` (with a `bond-end:<id>` item) and whose child coupon credited `HS` `1000` (with a `coupon:<cid>` item) is deleted
- **THEN** `HS` loses `51000`, both `bond-end:<id>` and `coupon:<cid>` items and any dismissals for them are removed, and the bond and coupons are deleted

#### Scenario: Deleting a bond whose credited account was removed still succeeds

- **WHEN** a received bond whose credited cash account was later deleted is deleted via `DELETE /api/bonds/:id`
- **THEN** no cash account changes, the `bond-end:<id>` and child `coupon:<cid>` items and dismissals are removed, and the bond and coupons are deleted

#### Scenario: Deleting an unreceived bond retires accepted or dismissed candidates

- **WHEN** an unreceived bond with an accepted or dismissed `bond-end:<id>` or child `coupon:<cid>` entry is deleted
- **THEN** those month items and dismissals are removed together with the bond and its coupons
