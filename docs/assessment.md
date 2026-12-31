# 評估 flow — the rule-based advisor layer

Part of the [data-flow guide](DATA_FLOW.md). The normative behavior lives in `openspec/specs/assessment/spec.md`; the rule catalog thresholds sit in `calc/assessment.rs`.

## Load the 評估 view

```text
AssessmentView loads GET /api/assessment
  → routes/assessment.rs hands off to service/assessment.rs, which composes the
    pages' own builders — service::overview::build_with_ctx (tiers, Money
    Master, averages, goal rows), service::forecast::build_with_ctx (the 活期
    columns), service::summary::summarize_market for HK and US (market value,
    未實現報酬率, excluded_codes), plus the deposits/bonds/AIA/dividends
    summaries — and maps them into calc::RulesInput
  → calc::assess evaluates the fixed rule catalog (pure, no DB) and sorts
    the fired assessments severity-first (需行動 → 留意 → 正面), domain second
    (流動性 → 應收款 → 股票 → 現金流 → 目標), insertion order within
  → the page renders each envelope's text, 域 tag, and severity class; empty
    output renders 「一切如常 — 無需行動」
```

Each assessment envelope is `{rule_key, domain, severity, text, figures, refs}`:
the backend composes the Chinese sentence (money at `HK$` + thousands + 2 dp,
percentages at 3 dp), `figures` carries the named numbers the sentence cites,
and `refs` names the entities it mentions through a serialized `kind` enum
(deposit/bond/cash_account/aia_policy/stock/coupon/dividend — display data only,
no interaction). A goal row is cited by its `GoalName` — the advice's own name for
the row, not the 總覽 card's short row label (`calc/assessment.rs`) — and
`goals.eta_after_target` closes with the rounded-up month count it derives from
the two dates (`（遲 N 個月）`).

## The response reads live data and writes nothing

The endpoint takes no parameters; every call re-derives from the same builders
the pages use, so an assessment can never cite a figure a page contradicts. Rule
inputs that a builder leaves absent (no salary, no USD rate, no year row…) hold
the rule's fire under the same figure-absence rules the page shows — e.g.
`cash.ref_check` reuses `semi_liquid.vs_quarter_liquid`, `goals.living_budget_red`
reuses the page's `living_budget_low` flag, `goals.eta_after_target` reuses the
goal row's `eta_after_target`.

## The v1 rule catalog

| rule_key | Domain | Severity | Fires when |
|---|---|---|---|
| `cash.ref_check` | 流動性 | 需行動 | 半流動資金 < `semi_liquid_target` × 流動資產 (negative C14) |
| `cash.card_outstanding` | 流動性 | 留意 | A card account balance < 0 |
| `cash.fx_unset` | 流動性 | 留意 | USD rate unset while US holdings / AIA / IBKR USD cash exist |
| `receivables.matured_unreceived` | 應收款 | 需行動 | Unreceived deposit(s)/bond(s) on or past end/maturity |
| `receivables.aia_next_pay` | 應收款 | 留意 | A counted AIA policy's `next_pay_date` within 14 days or past |
| `receivables.pending_unknown` | 應收款 | 留意 | A coupon/dividend 待定 with no amount yet |
| `stocks.concentration` | 股票 | 需行動 | One active stock ≥ 20% of its market's active 總市值 |
| `stocks.unrealized_worst` | 股票 | 留意 | Worst active 未實現報酬率 < −10% |
| `stocks.unrealized_best` | 股票 | 正面 | Best active 未實現報酬率 ≥ +20% |
| `stocks.excluded_count` | 股票 | 留意 | Active stocks excluded from totals for want of 現價 |
| `cashflow.forecast_cash_low` | 現金流 | 需行動 | A 預測 column's 活期 < `forecast.cash_red_line` (20000; every offending month named) |
| `cashflow.money_master_gap` | 現金流 | 留意 | Money Master `coming_save` > salary |
| `goals.eta_after_target` | 目標 | 需行動 | A goal row's `eta_after_target` (cited by its advice-line goal name, lag in whole months rounded up) |
| `goals.living_budget_red` | 目標 | 留意 | 生活預算 past the 預測 floor (the page's red state) |
| `goals.invest_target_pace` | 目標 | 留意 | The current year's `invested < target` |

The new cutoffs (20% concentration, ±unrealized, 14-day AIA window) are
documented constants in `calc/assessment.rs` — promoted to 設定 only when a
tuning need proves itself. v1 is display-only: no dismissal, no settings, no
stored state; `rule_key` is the stable hook a future dismissal layer would
attach to.
