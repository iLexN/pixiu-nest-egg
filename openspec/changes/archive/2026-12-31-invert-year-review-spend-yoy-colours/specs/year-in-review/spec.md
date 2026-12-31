# Spec Delta

## MODIFIED Requirements

### Requirement: Year review page

The frontend SHALL show a 總覽 → 年結 view listing one block per year reproducing the sheet's three groups — ledger aggregates, investment summary, and per-asset-class returns (the asset rows labeled 債券/港股/美股/定期, 港股 figures being HK-only and 美股 figures USD) — with their YoY columns. The 美股 成本 and 美股 市值 cells SHALL also show the HKD-converted figure as a muted sub-line beneath the USD value. The two cost rows SHALL colour their YoY so a fall is favourable: 支出 by sign, 生活平均支出 by ±2% tolerance.

#### Scenario: Edit a manual figure

- **WHEN** the user edits the 2026 收入 cell to `740000`
- **THEN** the view patches the year and reloads with the new derived cells

#### Scenario: Clearing raise restores the derived figure

- **WHEN** the 2026 record stores a `raise` override and the user clears it
- **THEN** the view patches `raise: null` and reloads showing the salary-derived `raise`

#### Scenario: HKD sub-line under the USD figure

- **WHEN** a year row carries `us_stocks.cost_hkd`
- **THEN** the 美股 成本 cell shows the HKD figure beneath the USD value

#### Scenario: A spending fall is shown as an improvement

- **WHEN** the 2026 row's 支出 YoY is −8.602%
- **THEN** the 支出 delta is shown green

#### Scenario: 生活平均支出 uses the 2% tolerance

- **WHEN** the 2026 row's 生活平均支出 YoY is +2.239%
- **THEN** the delta is shown red
- **AND** a 生活平均支出 delta of exactly +2% or below is shown without colour

#### Scenario: A fall in a higher-is-better figure stays red

- **WHEN** the 2026 row's 收入 YoY is negative
- **THEN** the 收入 delta is shown red, because 收入 is not a cost row
