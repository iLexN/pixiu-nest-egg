# assessment Specification

## Purpose

Lets the user see advisor-style judgment on top of figures the pages already compute: deterministic rules evaluate live data on read and turn conditions into one Chinese advice line each, shown read-only on a 評估 page — nothing is stored, nothing is mutated, and nothing is dismissible in v1.

## Requirements

### Requirement: Assessment endpoint

`GET /api/assessment` SHALL return `{assessments: [...]}` derived on read from live data. The endpoint SHALL take no parameters, SHALL write nothing, and SHALL succeed no matter how many rules fire.

#### Scenario: Empty database

- **WHEN** the database holds no months, trades, deposits, bonds, or AIA policies
- **THEN** `GET /api/assessment` succeeds with `assessments` an empty list

#### Scenario: Read-only and live

- **WHEN** a deposit, trade, or setting changes and the endpoint is requested again
- **THEN** the second response reflects the new data, and no request to the endpoint ever persists or mutates state

### Requirement: Assessment envelope

Each assessment SHALL carry `{rule_key, domain, severity, text, figures, refs}`. `rule_key` SHALL be stable for future dismissal; `domain` SHALL be one of `流動性`, `應收款`, `股票`, `現金流`, `目標`; `severity` SHALL be one of `需行動`, `留意`, `正面`. `text` SHALL be backend-composed Chinese with money at 2 decimal places and percentages at 3. `figures` SHALL carry the cited numbers and `refs` the named entities. Refs are display data only, with no interaction.

#### Scenario: Envelope shape of a fired rule

- **WHEN** a rule fires with an amount and a named entity in its sentence
- **THEN** its assessment carries `rule_key`, `domain`, `severity`, a `text` whose amounts read with 2 decimals and percentages with 3, and `figures`/`refs` that match the sentence's amounts and entity

### Requirement: Assessment reference kinds

Each ref's `kind` SHALL be a serialized enum value: `deposit`, `bond`, `cash_account`, `aia_policy`, `stock`, `coupon`, or `dividend`.

#### Scenario: Reference kind on the wire

- **WHEN** an assessment references a cash account
- **THEN** its ref carries `kind: "cash_account"`, not a free-form string supplied by the caller

### Requirement: Severity ordering

The response SHALL list assessments severity-first — 需行動, then 留意, then 正面 — and within one severity by domain order 流動性, 應收款, 股票, 現金流, 目標. The 評估 page SHALL render the list in the response's order.

#### Scenario: Mixed severities

- **WHEN** the response contains 需行動, 正面, and 留意 assessments from several domains
- **THEN** they read 需行動 first, 留意 second, 正面 last, each group internally in domain order

### Requirement: All-clear state

When no rule fires, the response SHALL return `assessments: []` and the 評估 page SHALL render one 「一切如常 — 無需行動」 line instead of an empty list.

#### Scenario: Every rule quiet

- **WHEN** `GET /api/assessment` returns an empty `assessments` list
- **THEN** the 評估 page shows 「一切如常 — 無需行動」 and no assessment cards

### Requirement: 評估 page is display-only

The 評估 page SHALL load `GET /api/assessment` and render the returned order as assessment cards, each showing its `text`, its 域 tag, and severity styling (需行動 red, 留意 amber, 正面 green). The page SHALL offer no dismiss, disable, or editing controls, and SHALL have no write actions at all.

#### Scenario: Cards render in backend order

- **WHEN** the response contains assessments of several severities
- **THEN** the page renders them in the response's order, each card showing its sentence, 域 tag, and severity styling

#### Scenario: No interaction offered

- **WHEN** the 評估 page is open
- **THEN** no assessment card carries a dismiss, disable, save, or delete control

### Requirement: 流動性 rule — ref check below target

Rule `cash.ref_check` SHALL fire at 需行動 when 半流動資金 is below `semi_liquid_target × 流動資產` (the 預測 `ref check` row's figure), its `text` citing the shortfall. The rule SHALL NOT fire while either side of the comparison is absent under the same figure-absence rules the 總覽/預測 use.

#### Scenario: Short of the semi-liquid target

- **WHEN** with the default 0.25 target 半流動資金 is 50000 and 流動資產 is 400000
- **THEN** `cash.ref_check` fires at 需行動 reading 半流動資金 HK$50,000.00，未達目標 HK$100,000.00（流動資產的 25.000%）—— 需補回 HK$50,000.00 — the balance, the target, and the amount to top up

#### Scenario: Figures unavailable

- **WHEN** 流動資產 cannot be derived because the USD rate is unset
- **THEN** `cash.ref_check` does not fire

### Requirement: 流動性 rule — card liability outstanding

Rule `cash.card_outstanding` SHALL fire at 留意 when any `card` cash account balance is negative, its `text` naming the card label(s) and the owed amount.

#### Scenario: Card in deficit

- **WHEN** the 信用卡 account balance is −3250.50
- **THEN** `cash.card_outstanding` fires at 留意 naming 信用卡 and HK$3,250.50 owed

#### Scenario: Card at zero

- **WHEN** every card account balance is 0 or positive
- **THEN** `cash.card_outstanding` does not fire

### Requirement: 流動性 rule — USD rate unset

Rule `cash.fx_unset` SHALL fire at 留意 while the USD→HKD rate is unset and at least one USD-denominated figure exists (an active US stock holding, an AIA policy, or IBKR USD cash), its `text` naming what cannot be converted. When the rate is set the rule SHALL NOT fire regardless of positions.

#### Scenario: Position with no rate

- **WHEN** the USD rate is unset and a US stock holds shares
- **THEN** `cash.fx_unset` fires at 留意

#### Scenario: Rate set

- **WHEN** the USD rate is set
- **THEN** `cash.fx_unset` does not fire

### Requirement: 應收款 rule — matured but unreceived

Rule `receivables.matured_unreceived` SHALL fire at 需行動 when 已到期未收 rows exist — deposits or bonds unreceived and on or past their end or maturity date — the `text` citing the row count and the Σ principal still unreceived.

#### Scenario: A deposit past its end date

- **WHEN** a deposit's end date has passed today's read and it is not 收訖
- **THEN** `receivables.matured_unreceived` fires at 需行動 citing 1 row and that deposit's principal

#### Scenario: A deposit due today

- **WHEN** a deposit's end date is today and it is not 收訖
- **THEN** `receivables.matured_unreceived` fires at 需行動 citing that deposit, matching the deposit page's 已到期未收 boundary

#### Scenario: Everything received

- **WHEN** every deposit and bond is either received or not yet past its end or maturity
- **THEN** `receivables.matured_unreceived` does not fire

### Requirement: 應收款 rule — AIA next payment

Rule `receivables.aia_next_pay` SHALL fire at 留意 when an in_account AIA policy's `next_pay_date` falls within the next 14 days or earlier, its `text` naming the policy and the date. Rows flagged `excluded` or `in_account: false` SHALL NOT fire.

#### Scenario: Payment due soon

- **WHEN** an in_account policy's `next_pay_date` is 5 days from today
- **THEN** `receivables.aia_next_pay` fires at 留意 naming the policy and the date

#### Scenario: Excluded policy ignored

- **WHEN** a policy with the same near date is flagged `excluded`
- **THEN** `receivables.aia_next_pay` does not fire for it

### Requirement: 應收款 rule — 待定 receipts with no amount

Rule `receivables.pending_unknown` SHALL fire at 留意 when a bond coupon or dividend is 待定 with no known amount, its `text` naming each instrument awaiting an amount.

#### Scenario: A coupon with no fixed rate

- **WHEN** a bond coupon is 待定 and has no amount
- **THEN** `receivables.pending_unknown` fires at 留意 naming the bond

### Requirement: 股票 rule — single-stock concentration

Rule `stocks.concentration` SHALL fire at 需行動, per market, while an active stock's 市值 is ≥ 0.20 of that market's active 總市值 (documented constant; with a single active stock the 100% share still fires), its `text` naming the 股票代碼 and the share.

#### Scenario: A quarter of the market

- **WHEN** one active HK stock's 市值 is 26% of the HK active 總市值
- **THEN** `stocks.concentration` fires at 需行動 naming that code and 26%

#### Scenario: Below cutoff

- **WHEN** every active stock in a market holds less than 20% of that market's active 總市值
- **THEN** `stocks.concentration` does not fire for that market

### Requirement: 股票 rule — unrealized extremes

Rules `stocks.unrealized_worst` and `stocks.unrealized_best` SHALL fire per market over active stocks with a computable 未實現報酬率: `stocks.unrealized_worst` at 留意 while the worst rate is below −0.10, `stocks.unrealized_best` at 正面 while the best is ≥ +0.20 (documented constants), each `text` naming the code and the rate.

#### Scenario: A deep loser

- **WHEN** a HK stock's 未實現報酬率 is −18%
- **THEN** `stocks.unrealized_worst` fires at 留意 naming that code

#### Scenario: A strong winner

- **WHEN** a US stock's 未實現報酬率 is +27%
- **THEN** `stocks.unrealized_best` fires at 正面 naming that code

#### Scenario: Middling returns

- **WHEN** every rate in a market sits between −0.10 and +0.20
- **THEN** neither rule fires for that market

### Requirement: 股票 rule — excluded for want of 現價

Rule `stocks.excluded_count` SHALL fire at 留意 when active stocks lack 現價 and are excluded from market-value totals, its `text` citing the count and listing those codes (the subset of 總覽's `excluded_codes` that actually lack 現價; priced zero-holding rows SHALL NOT count).

#### Scenario: Stocks without prices

- **WHEN** two active stocks have no 現價
- **THEN** `stocks.excluded_count` fires at 留意 citing 2 and both codes

### Requirement: 現金流 rule — 預測 cash dips

Rule `cashflow.forecast_cash_low` SHALL fire at 需行動 when any month of the 預測 window's 活期 sits below the forecast response's `cash_red_line` (20000), its `text` naming every offending month and the lowest figure (negative months count too). The grid and this rule SHALL consume the same backend-owned threshold.

#### Scenario: A thin month

- **WHEN** the 預測 grid puts 活期 at 18500 in the third window month
- **THEN** `cashflow.forecast_cash_low` fires at 需行動 citing that month and 18500.00

#### Scenario: Every month comfortable

- **WHEN** the window holds no month below 20000
- **THEN** `cashflow.forecast_cash_low` does not fire

### Requirement: 現金流 rule — Money Master pace

Rule `cashflow.money_master_gap` SHALL fire at 留意 when Money Master's `coming_save` exceeds stored salary, its `text` citing both figures and the challenge's pace being above payroll. While salary is unset the rule SHALL NOT fire.

#### Scenario: Pace above salary

- **WHEN** `coming_save` is 42000 with salary 40000
- **THEN** `cashflow.money_master_gap` fires at 留意 citing 42000 and 40000

### Requirement: 目標 rule — ETA later than 目標日期

Rule `goals.eta_after_target` SHALL fire at 需行動 for each goal row whose `eta_after_target` is true, its `text` naming the goal (`1st 目標`, `2nd 目標`, `3rd 目標`, or `最終目標`), its 預測日期, its 目標日期, and how late it is in whole calendar months with any part-month rounded up.

#### Scenario: A goal behind schedule

- **WHEN** a milestone's `eta` falls after its stored `target_date`
- **THEN** `goals.eta_after_target` fires at 需行動 naming that goal and both dates

#### Scenario: A part-month rounds up

- **WHEN** the 1st 目標's `eta` is 2029-03-21 and its `target_date` is 2028-12-31, a lag of 2 months 21 days
- **THEN** the `text` reads `1st 目標的預測日期 2029-03-21 已晚於目標日期 2028-12-31（遲 3 個月）。`

#### Scenario: A lag of exactly whole months does not inflate

- **WHEN** a goal's `eta` is exactly 2 calendar months after its `target_date`
- **THEN** the `text` reports 遲 2 個月

#### Scenario: A lag shorter than a month

- **WHEN** a goal's `eta` is 5 days after its `target_date`
- **THEN** the `text` reports 遲 1 個月

#### Scenario: All on schedule

- **WHEN** no goal row's `eta` is after its `target_date`
- **THEN** `goals.eta_after_target` does not fire

### Requirement: 目標 rule — 生活預算 over the red threshold

Rule `goals.living_budget_red` SHALL fire at 留意 when 生活預算 exceeds `流動資產 × 0.0001 × 30 + 9000` (the 總覽 card's red threshold), its `text` citing both sides. The rule SHALL NOT fire while either side is absent under the 總覽 card's figure-absence rules.

#### Scenario: Budget above threshold

- **WHEN** 生活預算 is 12000 and the threshold computes to 11000
- **THEN** `goals.living_budget_red` fires at 留意 citing 12000 and 11000

### Requirement: 目標 rule — invest-target pace

Rule `goals.invest_target_pace` SHALL fire at 留意 when the current year's 投資目標 row exists and its `invested` is below `target`, its `text` citing target, invested, and remain. The rule SHALL NOT fire when `invested` has reached `target` or no current-year row exists.

#### Scenario: Behind the annual target

- **WHEN** the current year's target is 200000 with invested 150000
- **THEN** `goals.invest_target_pace` fires at 留意 citing 200000, 150000, and a 50000.00 remain

#### Scenario: Target met

- **WHEN** the current year's `invested` meets or exceeds `target`
- **THEN** `goals.invest_target_pace` does not fire
