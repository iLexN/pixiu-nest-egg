# Spec Delta

## ADDED Requirements

### Requirement: Shared forecast cash red line

`GET /api/forecast` SHALL return `cash_red_line`, the backend-owned 活期 threshold (20000). The 預測 grid SHALL consume this response field for its red styling rather than maintaining a frontend literal, and the 評估 `cashflow.forecast_cash_low` rule SHALL consume the same field.

#### Scenario: Grid and assessment share the threshold

- **WHEN** the forecast response carries `cash_red_line` 20000 and a month's 活期 is 19999
- **THEN** the grid renders that cell red and `cashflow.forecast_cash_low` names that month

#### Scenario: Threshold equality stays quiet

- **WHEN** a month's 活期 equals `cash_red_line`
- **THEN** the grid does not render that cell red and the cash-dip rule does not fire for that month
