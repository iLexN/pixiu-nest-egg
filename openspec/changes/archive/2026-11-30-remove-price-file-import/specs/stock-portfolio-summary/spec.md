# Spec Delta

## REMOVED Requirements

### Requirement: Bulk 現價 update from a price file

**Reason**: The user-triggered Yahoo Finance fetch (更新現價) has replaced the JSON file workflow for every stock the file used to carry; the file picker, the `POST /api/stocks/prices` endpoint, and the `import_prices` CLI are removed together.
**Migration**: Use the 更新現價 fetch for the market, or edit 現價 per stock by hand when a fetch cannot supply a price.

### Requirement: Price-file symbol resolution

**Reason**: Symbol resolution existed to interpret file-supplied symbols; the fetch maps each stored stock to its query symbol internally, so no user-supplied symbols remain to resolve.
**Migration**: None — fetch symbol mapping is covered by the "Yahoo Finance price fetch" requirement's scenarios.

### Requirement: Price-file upload report

**Reason**: The upload report described the removed file-import path; with no file upload there is nothing to report on.
**Migration**: The "Price-fetch report" requirement covers reporting updated and failed outcomes for the surviving fetch path.

## MODIFIED Requirements

### Requirement: Manually entered market data
The system SHALL let the user store a 現價 per stock, together with an optional PE, EPS, high52 and low52, and SHALL record when 現價 was last updated. A stored 現價 may originate from manual entry or a user-triggered Yahoo Finance fetch.

#### Scenario: Updating a current price
- **WHEN** the user sets 現價 for `匯豐` to 166.1
- **THEN** the value is stored, the last-updated timestamp is set, and the summary uses it immediately

#### Scenario: No price entered
- **WHEN** a stock has no 現價
- **THEN** its 當前總市值, 未實現金額 and 未實現報酬率 are reported as empty rather than zero, and market totals state that they exclude that stock

### Requirement: Yahoo Finance price fetch

The system SHALL provide a user-triggered fetch that retrieves the latest price for every stored stock in one market from Yahoo Finance and applies it as 現價 through the shared bulk price-update pipeline. Fetches SHALL be initiated only by an explicit user action; the system SHALL NOT refresh prices automatically. When a live price is unavailable, the previous close SHALL be used.

#### Scenario: Fetching HK prices

- **WHEN** the user triggers a price fetch for market HK
- **THEN** each HK stock is queried as `{ticker}.HK` and every resolved price is stored as its 現價 with a fresh timestamp, rounded to 3 decimal places

#### Scenario: Fetching US prices

- **WHEN** the user triggers a price fetch for market US
- **THEN** each US stock is queried with `.` converted to `-` (e.g. `BRK.B` → `BRK-B`) and every resolved price is stored as its 現價, rounded to 2 decimal places

#### Scenario: Previous close fallback

- **WHEN** a fetch response carries no current price but a previous close
- **THEN** the previous close is applied as the stock's 現價

#### Scenario: Stock without a fetchable symbol

- **WHEN** a stored stock in the market cannot be mapped to a query symbol (e.g. an HK stock with no ticker)
- **THEN** it is reported as unupdated and does not block the other stocks

### Requirement: Market totals history

After any successful write that may change a market's totals, the system SHALL record a history row for each affected market. Such writes are creating, updating or deleting a stock or a trade, and a bulk price update. The row is dated with the day of the write, carries that day's `buy_cost_priced` and `market_value`, and is recorded only while at least one stock in the market is priced. A same-day record SHALL replace that day's row.

#### Scenario: Summary records a history row
- **WHEN** the user updates the 現價 of an HK stock on `2026-09-18` and at least one HK stock is priced
- **THEN** a history row exists for market HK dated `2026-09-18` carrying that day's `buy_cost_priced` and `market_value`

#### Scenario: Same-day replace
- **WHEN** two writes change a market's totals on the same calendar day
- **THEN** exactly one history row exists for that market and day, carrying the latest values

#### Scenario: Month-rollover backfill
- **WHEN** a market's latest history row is dated in August 2026 and the next write that changes its totals happens on `2026-10-05`
- **THEN** no synthetic September row is created, `2026-10-05` gets the new values' row, and 上月 viewed in October still reports the August values through the as-of lookup

#### Scenario: Unpriced market records nothing
- **WHEN** no stock in a market has 現價
- **THEN** a write to that market records no history row

#### Scenario: Bulk price update captured for every touched market
- **WHEN** a bulk price update applies new 現價 values to stocks
- **THEN** each touched market has a history row for that day, even if no summary is viewed afterward
