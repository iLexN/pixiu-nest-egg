# Stock Dividends Specification

## Purpose

Tracks per-stock dividend events (派息) — an expected amount derived from a point-in-time holdings snapshot, later confirmed by the amount that actually arrives — replacing the J–O columns of the trade sheets so yields on cost and on market price are computed without hand-typed denominators.

## Requirements

### Requirement: Dividend registry

The system SHALL maintain a list of dividend records, each tied to a registered stock and carrying a required `pay_date` (`YYYY-MM-DD`, the sheet's K column), an optional `per_share` (announced 每股派息), `shares_held` and `buy_cost` snapshots, an `estimated_amount` (預期派息), an optional `received_amount` (實收派息, the net amount actually credited) and `received_price`, an optional `withholding_tax` (Tax withheld from the gross 派息), and an optional free-text `note`.

#### Scenario: Recording an expected dividend
- **WHEN** the user records a dividend for 中國銀行 with pay_date `2026-09-30` and per_share `0.25`
- **THEN** the record is stored and appears in the dividend list as pending

#### Scenario: Editing a dividend
- **WHEN** the user changes a dividend's pay_date or per_share
- **THEN** the stored record is updated and list/summary views reflect the change on next read

#### Scenario: Deleting a dividend
- **WHEN** the user deletes a dividend record
- **THEN** it no longer appears in any list or aggregate

#### Scenario: Existing records carry no tax
- **WHEN** dividend records created before withholding tax was tracked, or imported from the workbook, are read
- **THEN** their withholding_tax is empty and their received_amount is unchanged

### Requirement: Dividend record operations

The system SHALL support creating, listing, editing, and deleting dividend records.

#### Scenario: Dividend records round-trip

- **WHEN** the user creates, lists, edits, and deletes dividend records
- **THEN** each operation succeeds against a registered stock

### Requirement: Point-in-time snapshots

On creation the system SHALL derive `shares_held` (Σ BUY 股數 − Σ SELL 股數) and `buy_cost` (Σ BUY total, consistent with 總買入成本) from the stock's trades with `trade_date` on or before the `pay_date`, and store them on the record. Callers MAY supply explicit snapshot values to override the derivation.

#### Scenario: Snapshot at creation
- **WHEN** a dividend is recorded for a stock whose trades up to the pay_date sum to 68000 shares held and 208746.64 buy cost
- **THEN** the record stores shares_held 68000 and buy_cost 208746.64

#### Scenario: Later buys do not rewrite history
- **WHEN** a new BUY trade for the same stock is recorded after the dividend exists
- **THEN** the dividend's stored shares_held and buy_cost are unchanged

#### Scenario: Snapshot refresh after a date edit
- **WHEN** the user edits a dividend's pay_date and requests a snapshot refresh
- **THEN** shares_held and buy_cost are re-derived from trades on or before the new pay_date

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

### Requirement: Dividend validation

The system SHALL validate dividend input before storing it: `pay_date` MUST be a calendar date in `YYYY-MM-DD` form; `per_share`, `estimated_amount`, `received_amount`, `received_price`, `withholding_tax`, and a supplied `gross_amount` MUST be finite and non-negative when present; and a new record MUST carry at least one of `per_share` or `estimated_amount`. The referenced stock MUST exist.

#### Scenario: Malformed pay date
- **WHEN** the user submits a dividend with pay_date `2026/13/45`
- **THEN** the system rejects it with a validation error naming the date field, and stores nothing

#### Scenario: Nothing to estimate
- **WHEN** the user submits a dividend with neither per_share nor estimated_amount
- **THEN** the system rejects it with a validation error, and stores nothing

#### Scenario: Unknown stock
- **WHEN** the user submits a dividend for a stock code that is not registered in the given market
- **THEN** the system rejects it with a validation error naming the code

#### Scenario: Tax larger than gross
- **WHEN** the user 收訖 a dividend with gross_amount `10` and withholding_tax `12`
- **THEN** the system rejects it with a validation error naming withholding_tax, and stores nothing

#### Scenario: Gross and net together
- **WHEN** an update supplies both gross_amount and received_amount
- **THEN** the system rejects it with a validation error naming gross_amount, and stores nothing

#### Scenario: Tax on a pending dividend
- **WHEN** an update sets withholding_tax on a dividend that stays without a received_amount
- **THEN** the system rejects it with a validation error naming withholding_tax, and stores nothing

### Requirement: Withholding tax and gross constraints

`withholding_tax` MUST NOT exceed the supplied `gross_amount`, and MUST NOT be present on a record that has no `received_amount` after the update. A single update MUST NOT supply both `gross_amount` and `received_amount`.

#### Scenario: Gross and tax together rejected

- **WHEN** the user patches a dividend with both `gross_amount` and `received_amount`
- **THEN** the update is rejected

### Requirement: Derived dividend fields

The system SHALL compute on read, never store: `status` (`RECEIVED` once `received_amount` is present, otherwise `PENDING`); the effective `amount` (`received_amount` when present, otherwise `estimated_amount`); `yield_on_cost` = amount ÷ buy_cost when buy_cost is positive (the sheet's `rate` column).

#### Scenario: Pending yield on cost
- **WHEN** a pending dividend has estimated_amount 17000 and buy_cost 208746.64
- **THEN** its yield_on_cost is 17000 ÷ 208746.64 ≈ 0.0814 and its status is PENDING

#### Scenario: Received yield on price
- **WHEN** a dividend is received with amount 16500, received_price 5.41, and shares_held 68000
- **THEN** its yield_on_price is 16500 ÷ (5.41 × 68000) ≈ 0.0449 and yield_on_cost uses the received amount

#### Scenario: Missing denominators
- **WHEN** a dividend has buy_cost 0 or no received_price
- **THEN** the corresponding yield is empty rather than zero

#### Scenario: Per-share only input
- **WHEN** the user records a dividend with per_share 0.23 and the snapshot holds 10000 shares
- **THEN** estimated_amount is stored as 2300

#### Scenario: Amount-only input
- **WHEN** a dividend carries an amount but no per_share and the snapshot holds 4000 shares
- **THEN** per_share is implied as amount ÷ 4000 and stored on the record

#### Scenario: Gross derived from net and tax
- **WHEN** a received dividend has received_amount 8.93 and withholding_tax 3.83
- **THEN** its gross_amount is 12.76; a received dividend with no withholding_tax has an empty gross_amount

### Requirement: Dividend price yield, variance and gross

The system SHALL compute on read, never store: `yield_on_price` = amount ÷ (received_price × shares_held) when received_price and shares_held are present (the sheet's second rate column); `variance` = received_amount − estimated_amount when both are present; and `gross_amount` = received_amount + withholding_tax when both are present, otherwise empty.

#### Scenario: Yield on price for a received dividend

- **WHEN** a dividend has received_amount `16432.10`, received_price `5.41` and shares_held `68000`
- **THEN** its `yield_on_price` is `16432.10 ÷ (5.41 × 68000)` ≈ `0.0447`

### Requirement: Per-share and estimated amount derivation

When only `per_share` is supplied, `estimated_amount` SHALL be derived as `per_share × shares_held`; when no `per_share` is supplied, it SHALL be implied as the effective amount (received preferred) ÷ `shares_held` whenever shares_held is positive.

#### Scenario: Estimate from per_share

- **WHEN** a dividend records only `per_share` `0.25` on a stock held at `68000` shares
- **THEN** its `estimated_amount` is `17000`

### Requirement: Receiving a dividend

The system SHALL let the user mark a pending dividend received by supplying either `received_amount` (the net amount), or `gross_amount` with an optional `withholding_tax`, plus optional `received_price`.

**Snapshots untouched.** Recording receipt SHALL NOT modify the stored `shares_held`/`buy_cost` snapshots.

#### Scenario: Money arrives
- **WHEN** the user records received_amount 16432.10 and received_price 5.41 on a pending dividend
- **THEN** the record's status becomes RECEIVED, both yields are computed, and the earlier estimate remains stored for comparison

#### Scenario: US receipt from gross and tax
- **WHEN** a pending US dividend is 收訖 with gross_amount `12.76` and withholding_tax `3.83`, and the IBKR USD broker account is the USD default
- **THEN** the record stores received_amount `8.93` and withholding_tax `3.83`, reads back gross_amount `12.76`, and the IBKR USD account gains `8.93`

#### Scenario: Gross without tax
- **WHEN** a pending dividend is 收訖 with gross_amount `200` and no withholding_tax
- **THEN** the record stores received_amount `200` and withholding_tax stays empty

#### Scenario: Blank price snapshots the current 現價
- **WHEN** the user 收訖 a pending dividend supplying received_amount only, and the stock's 現價 is 5.41
- **THEN** the record stores received_price 5.41 and yield_on_price is computed from it

#### Scenario: Blank price with no 現價 recorded
- **WHEN** the user 收訖 a pending dividend supplying received_amount only, and the stock has no 現價
- **THEN** the record stores received_price NULL and yield_on_price stays empty

#### Scenario: Clearing price on a received record
- **WHEN** the user clears received_price on a dividend that is already received
- **THEN** received_price stays NULL — the current 現價 is not re-applied

#### Scenario: HK receipt banks into HS and records the item
- **WHEN** HS is the HKD default and a pending HK dividend paying `2026-09-25` is 收訖 with `received_amount` `909.83`
- **THEN** HS gains `909.83`, the `2026-09` month gains a `div:<id>` adjustment item of `909.83`, and September's derived 利息 includes `909.83` on the next read

#### Scenario: HK receipt into a chosen account
- **WHEN** a pending HK dividend is 收訖 with `received_amount` `909.83` and `account_id` = 渣打
- **THEN** 渣打 gains `909.83`, HS is unchanged, and the `div:<id>` item is still recorded

#### Scenario: US receipt banks into IBKR USD cash
- **WHEN** a pending US dividend is 收訖 with `received_amount` `200`
- **THEN** the USD default (the IBKR USD account) gains `200` (USD) and no month item is created

#### Scenario: Clearing the receipt reverses
- **WHEN** the user clears `received_amount` on a dividend that had credited HS `909.83`
- **THEN** HS loses `909.83` and the `div:<id>` item is deleted

#### Scenario: Clearing the receipt clears the tax
- **WHEN** the user clears `received_amount` on a US dividend that stored withholding_tax `3.83` and credited the IBKR USD account `8.93`
- **THEN** the IBKR USD account loses `8.93` and withholding_tax becomes empty

### Requirement: Dividend gross amount input

**Gross input.** When `gross_amount` is supplied, the system SHALL set `received_amount` = `gross_amount` − tax. The tax is the request's `withholding_tax` when supplied, otherwise the stored `withholding_tax`, otherwise 0. The request's `withholding_tax` SHALL be stored; `gross_amount` itself SHALL NOT be stored. On an already-received dividend, a gross + tax input that would change the net `received_amount` SHALL be rejected under the receipt-edit rule; one that recomputes to the unchanged net is accepted.

#### Scenario: Gross minus tax

- **WHEN** the user supplies `gross_amount` `50` and `withholding_tax` `15` on a pending dividend
- **THEN** the record stores `received_amount` `35` and `withholding_tax` `15`, and `gross_amount` itself is not stored

### Requirement: Dividend receipt price snapshot

**Price snapshot.** When `received_amount` transitions from NULL to a value and the update supplies no `received_price` (the field absent or explicitly null), the record SHALL store the stock's current `manual_price` as `received_price`, or NULL when the stock has no `manual_price`. An explicitly supplied `received_price` SHALL be stored as given. Clearing `received_price` on an already-received record (no receipt transition) SHALL keep it NULL.

#### Scenario: Blank price snapshots the current price

- **WHEN** the user records a receipt without a `received_price` on a stock whose `manual_price` is `5.41`
- **THEN** the record's `received_price` is `5.41`

### Requirement: Dividend receipt bank-in

**Bank-in.** Setting `received_amount` where it was previously NULL SHALL, atomically with the update, credit the net `received_amount` under the cash-accounts receipt crediting rule. The receipt currency is `HKD` for HK dividends and `USD` for US dividends. The request MAY carry `bank_in` (default true) and an `account_id` override.

#### Scenario: HK receipt banks into the default account

- **WHEN** the user marks a pending HK dividend received with `received_amount` `16432.10` and no `account_id`
- **THEN** the HKD default receipt cash account gains `16432.10`

### Requirement: Dividend receipt month item

For HK dividends, the same transaction SHALL record the `div:<id>` `adjustment` item for the pay_date month. An already-stored keyed item is updated to the `received_amount`; the write is skipped only when the month has no row. US dividends never touch 活期, so they record none.

#### Scenario: HK receipt records the month item

- **WHEN** the user marks a pending HK dividend received and the pay_date month row exists without the item
- **THEN** the month gains a `div:<id>` `adjustment` item, while a US dividend records none

#### Scenario: Receipt refreshes a stored item

- **WHEN** the pay month already stores the `div:<id>` item at the estimated amount and the dividend is 收訖 at a different `received_amount`
- **THEN** the stored item's amount becomes the `received_amount`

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

### Requirement: Received dividend market immutability

While `received_amount` is non-NULL, an update whose `stock_id` would move the dividend to the other market SHALL be rejected with a validation error naming `stock_id`; neither the row, the credited account, nor the month item SHALL change. Correction is done by clearing 實收派息 first, then repointing and re-receiving.

#### Scenario: Cross-market repoint of a received dividend is rejected

- **WHEN** the user patches an HK dividend received at `909.83` with the `stock_id` of a US stock
- **THEN** the request is rejected with a validation error naming `stock_id`, the stored row remains an HK dividend received at `909.83`, and neither the credited HKD account nor the `div:<id>` month item changes

#### Scenario: Clearing in the same request does not bypass the guard

- **WHEN** one patch both supplies a cross-market `stock_id` and clears `received_amount` on a received dividend
- **THEN** the request is rejected with a validation error naming `stock_id` and nothing changes; the user clears the receipt in a separate request first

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

### Requirement: Dividend list and filters
The system SHALL list dividends ordered by pay_date (ascending by default, descending on request), with optional filters by market, status (`pending` or `received`), and pay_date year.

#### Scenario: Market filter
- **WHEN** the user requests dividends for market US
- **THEN** only dividends of US-registered stocks are returned

#### Scenario: Pending filter
- **WHEN** the user requests dividends with status `pending`
- **THEN** only records with no received_amount are returned

#### Scenario: Year filter
- **WHEN** the user requests dividends for year 2026
- **THEN** only records whose pay_date falls in 2026 are returned

### Requirement: Received-records year filter default

The 已收記錄 card on each market's dividend view SHALL offer a year filter over the years that have received records, defaulting to the current year on load and on market switch; when the current year holds no received records it SHALL fall back to the latest year that does, and stay on the current year when no year has any. 全部年份 SHALL remain selectable to show every year.

#### Scenario: Default is the current year

- **WHEN** the user opens the 港股 dividend view and 2026 has received records
- **THEN** the 已收記錄 filter selects 2026 and lists only that year's records

#### Scenario: Current year has no records

- **WHEN** the latest year with received records is 2025
- **THEN** the filter selects 2025 instead of showing an empty 2026

#### Scenario: All years still reachable

- **WHEN** the user picks 全部年份
- **THEN** the card lists every received record regardless of year

### Requirement: Dividend summary
The system SHALL provide a per-market dividend summary containing: the pending records; per-year totals of received amounts grouped by the year of `pay_date`; and a per-stock breakdown of received amounts within each year.

#### Scenario: Yearly totals
- **WHEN** a market has three received dividends in 2026 totalling 24000
- **THEN** the summary's 2026 bucket reports 24000 and lists each stock's contribution

#### Scenario: Pending section
- **WHEN** a market has two unreceived dividends
- **THEN** the summary's pending section lists them both

### Requirement: Stock deletion guard
The system SHALL refuse to delete a stock that has dividend records, reporting how many exist, until the dividends are removed first.

#### Scenario: Deleting a stock with dividends
- **WHEN** the user deletes a stock that still has 2 dividend records
- **THEN** the system rejects the deletion and names the count
