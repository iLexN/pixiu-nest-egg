# Wealth domain terms

Canonical meanings for terms in API responses. Chinese labels are canonical; the field names the API uses are inline.

| Term | Meaning |
|---|---|
| 現價 | Latest stored stock price (manual entry or Yahoo fetch). Stocks without it are excluded from market-value totals → `totals.excluded_codes`. |
| 收訖 (received) | User-confirmed receipt on a deposit principal, bond principal, coupon, or dividend — `received_at`/`received_amount`. Flips activity, credits cash, feeds month 利息. |
| 提早贖回 (early redemption) | A 收訖 whose 收訖日 precedes the deposit's contract `end_date` — stored `end_date` shortens to the 收訖日 and `note1`/`note` gains a `提早贖回，原到期 <original end_date>` annotation. The dep-end item and month 利息 land in the received month. |
| 待定 | Pending coupon/dividend with no fixed amount — an estimate, never money arrived. |
| 已到期未收 | Past end/maturity date but unreceived — still ACTIVE. Activity is `!收訖`, never the date. |
| 定期 | Time deposit; active until principal 收訖. Status `active/ended`. |
| 債券 | Bond; active until principal 收訖, not maturity date. Status `active/matured`. |
| Coupon | A bond's scheduled interest with `pay_date`; 待定 until its rate is fixed. |
| 活期 | Demand money — the non-broker HKD cash accounts netted: `bank` deposits (HS, 渣打) plus `card` liabilities (信用卡); a negative card balance subtracts what is owed. IBKR broker cash is NOT 活期. |
| Cash account | Stored balance — role `bank` (活期), `card` (活期 liability) or `broker` (IBKR HKD/USD). |
| 信用卡 | Card liability cash account — balance entered negative (minus = owed). Never a default-receipt or bank-in target (HKD receipts bank into `bank` accounts only) and never a 調撥 source; paid down by 調撥 into it. Paid in full after payday, so ~0 at 月初 measurements — 月結 unaffected. |
| 轉入 | IBKR transfer — moves HKD bank → IBKR broker account. |
| 派息 | Dividend — `estimated_amount` while pending, `received_amount` once paid (net of US withholding tax). US dividends stay inside IBKR, never count as month 利息. |
| 總買入成本 | Σ BUY totals for a stock; SELLs never reduce it. |
| 加權平均買入單價 | 總買入成本 ÷ Σ BUY shares — divides by shares BOUGHT, not held. Deliberate spreadsheet quirk, not a bug. |
| 月結 | Monthly cash ledger — spending falls out of bank-balance differences. 月初 = post-payday balance, 月尾 = pre-next-payday, 月支出 = 月初 + 調整 − 月尾, 存 = salary − 月支出 + income. |
| Month item | Labeled month line: `adjustment`(調整) / `extra_spend` / `income` / `entertainment`(娛樂) / `interest`(利息). |
| 開心Pool | Shared fun-money pool: year's 利息 × pool rate + inputs − 娛樂支出. `pool_input` is Irene's manual contribution per month; `irene_payable` (`ilex_input ÷ 2 − irene_input`) is what Irene still owes to keep the split even — positive = she owes, negative = she's ahead. |
| MPF | Mandatory Provident Fund accounts. |
| AIA | Insurance/annuity policies; `excluded` rows drop from totals. |
| Manual asset | Non-cash stored balance, `liquidity` `short`/`long`. |
| USD fx rate | Stored USD→HKD rate; USD figures absent while unset. A US price fetch stores it. |
| 預測日期 | A goal row's backend-calculated date (`eta`) — today + round(365 × years) days; distinct from the separate 預測 cash-flow grid. |
| 目標日期 | A goal row's user-entered fixed deadline (`target_date`), stored in settings and echoed independently of derived figures. |
| 目標最後更新 | The moment the 目標 settings were last saved (`goals_last_saved`) — every save of the 目標 settings renews it, whether or not a value changed; the stamp is absent until the first save. |
| 目標 (goals) | A goal row of the 總覽 目標 card (1st/2nd milestone, 3rd, Final); the assessment advice cites each row by its `calc::assessment::GoalName` at 需行動, its own name for that row (`GLOSSARY.md`'s 目標 (goals) entry carries the wording). |
| Hidden stock | Display-only flag — still counted in totals and sector rollups. |
| Candidate | A suggested month item derived from an event (deposit finish, bond coupon, dividend, IBKR 轉入). The API exposes it in `/api/months/{ym}` as `suggestions` with `auto_key`, `category`, `amount`, `source`, `dismissed`. Accepting stores it as a `Month item`; dismissing records `auto_key` and keeps it flagged 忽略（不計）. `suggestions_actionable` is false for months before the previous one — list-only, no actions. |
| interest_auto | Auto-derived components of a month's 利息 from received deposits, bonds, HK dividends. Returned by `/api/months/{ym}` as objects with `source`, `label`, `amount`, `received`. Only `received: true` rows are summed; US dividends are excluded. |
| 即時 (live) | A month total or `total_assets`/`liquid_assets` that is `*_live: true` — derived from current portfolio data rather than frozen/recaptured into the row. |
| 趨勢 (Trend) | The 總覽 recent-history view — effective `total_assets`/`liquid_assets` for the seven most recent stored month rows from `GET /api/months`, oldest to newest; absent values are not zero. |
| 評估 (Assessment) | One rule's advice line from `/api/assessment`: `{rule_key, domain, severity, text, figures, refs}` — backend-composed sentence, never stored. Domains: 流動性/應收款/股票/現金流/目標. |
| rule_key | Stable string naming the rule that produced an assessment (`cash.ref_check`, `stocks.concentration`, …) — the hook future dismissal attaches to. |
| 需行動 / 留意 / 正面 | The three assessment severities: fixable now, drift worth knowing, good news. Severity-first ordering in the response. |
