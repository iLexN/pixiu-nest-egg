# 總覽 flows — Overview, Month Stat, Trend, Year in Review, IBKR

Part of the [data-flow guide](DATA_FLOW.md). Table definitions: [`month_stats`, `month_items`, `year_review`, `manual_assets`, `cash_accounts`, `fx_rates`, `ibkr_transfers`, `app_meta`](database.md).

## Load the 總覽 view

```text
OverviewView loads GET /api/overview
  → routes/overview.rs hands off to service/overview.rs, which reuses the
    live-totals components; store/ reads the manual asset rows and builds the
    IBKR block from the broker cash_accounts rows, the ibkr.reported_value
    setting, the fx_rates USD rate, and the ibkr_transfers log
  → the response carries the B1/H1/J1 headline, the asset table with each
    row's share of the Sum, the 半流動資金 block, and the IBKR block
```

The asset table mirrors `Overview!A3:C10` — 港股 / 債券 / 基金 / MPF / manual asset rows / IBKR — with the C column as each row's share of the Sum. The 半流動資金 block mirrors `A14:C18`: 已定期 (Σ **principal** over unreceived deposits — a matured-but-unreceived one still counts until 收訖), the `cash_accounts` bank and card rows (a card's negative amount subtracts the debt from 活期), 活期, the total, `total ÷ (港股 + 債券 + total + IBKR)` (A13), and `total − semi_liquid_target × 流動資產` (C14 — the sheet's `25%` literal promoted to the `strategy.semi_liquid_target` setting, `0.25` while unset). Asset rows expose their `manual_assets` id so the amount edits inline via `PATCH /api/manual-assets/:id`, and a manual row's `note` rides along — the page shows it as a hover tooltip on the row; cash rows edit inline via `PATCH /api/cash-accounts/:id`. The 活期 row's 「調撥」 opens an inline form (調出 over the bank rows / 調入 over all the cash rows — cards included, auto-paired while exactly two exist, and 金額) that posts `POST /api/cash-accounts/moves` → `service::cash_accounts::cash_move`: one transaction debits the source through `cash_movement::debit_bank` (overdraft-checked), credits the destination, and touches only those two `cash_accounts` rows — no log, month item, or candidate — then the page reloads.

`總數` = Sum + 半流動資金 (equivalently 港股 + IBKR + 定期 + 債券 + 基金 + MPF + manual assets + 活期). `流動資產` = 港股 + 半流動資金 + 債券 + IBKR − 開心Pool. J1 = `流動資產 ÷ (薪金 × 100)`. The headline strip shows a fourth tile with the live 開心Pool balance (the sheet's `G10` figure — a live balance, not an average) beside them, since 流動資產 subtracts it. USD-denominated figures (US stocks, AIA, IBKR USD cash) convert at the stored `fx_rates` USD→HKD rate; rows are absent while no rate is set.

Live 總數/流動資產 count deposits at principal only and include IBKR cash, matching the workbook formulas exactly.

The 過去 12 個月平均 card mirrors `Overview!F3:G10` + `H6`: averages of 總數增加 / 支出 / 生活支出 / 存 / 利息 over the 12 most recent completed month rows (`month <` the current month; months with no value are skipped per column), and 生活預算 = `ROUNDUP(生活支出_avg × 1.05, −2)`, shown green while it stays below `流動資產 × 0.0001 × 30 + 9000` and red while it exceeds it (the sheet's 預測 threshold).

The 投資目標 card mirrors `Overview!J22:N27`: the header shows the mean of `invested` over the last three completed years (J22), and each year row shows `invested`, `target`, `remain` (current year only: `target − invested`), and `增長` — invested YoY for completed years, `(target − prior invested) ÷ prior invested` for the current year. Unlike the sheet's per-year formulas, one formula retro-computes every year:

```text
target(Y) = invested(Y-1) − interest(Y-1) − pool_spend(Y-1)×0.7
          + 月薪增幅(Y)×0.5×12 + interest(Y) + pool_spend(Y)×0.7
```

— the two entertainment terms net to 70% of the *year-over-year increase* in fun spending, so a steady level adds nothing new. `月薪增幅` comes from the stored month salaries (`last salary of the year − last of the prior year`, floored at 0) unless a `year_review.salary_raise` override is set; every other input already derives on the 回顧 rows. A muted footnote under the table expands the current year's `target` into these six terms with their live values, read from the row's `terms` (`prior_invested`, `prior_interest`, `prior_pool`, `raise_term`, `interest`, `pool` — computed by `calc::invest_targets` alongside `target`, which is their sum; the page does no math); it hides while no current-year row exists.

The 策略 card mirrors `Overview!J3:K7`, re-partitioning 總數 into liquidity tiers: 不可動用 = `salary × 6` (the sheet's `N6`, a fixed 6-month multiplier), 可動用 = `半流動資金 − 不可動用` (negative allowed, shown red), 短期可取回 = `港股 + 債券 + IBKR + Σ manual asset rows with liquidity short`, 長期可取回 = `基金 + MPF + Σ manual asset rows with liquidity long`. 可動用/不可動用 are `—` while no salary is stored; 短期/長期可取回 are `—` while the `fx_rates` USD rate is unset (their IBKR and 基金 terms need the rate — a partial tier would look plausible and be wrong). While all four are present they sum to 總數 (`K4+K5 = B14`, `K6+K7 = B10`). Manual asset rows carry a `liquidity` flag (`short`/`long`, default `long`) editable in the 設定 資產 editor; the 活期 cash accounts don't participate — they sit in 半流動資金 already.

The 目標 card mirrors `Overview!J10:M20` + `N13:P16` — the 1st/2nd 目標 milestones and the 3rd/Final targets. Shared figures: `current_invest` = 港股 + 債券 + IBKR (K13, `—` while the IBKR total needs an unset `fx_rates` USD rate), `saving_year`/`saving_month` (L12/M12 = the sheet's `AVERAGE(G7*12, J22, M31*12, 'Month Stat'!L8*12, (L8+N8)*12)` — the mean over the five saving sources, absent terms skipped), `passive_return_year`/`passive_return_month` (L13/M13 = `current_invest × N4`), and `n4_rate`/`n4_year` (N4 = the latest completed year's `income_value_rate` from the year-review rows). Each milestone carries `target` (the stored `goals.goal1_amount`/`goal2_amount`, K12/K18 — `—` while unset), `remain` = `target − current_invest` (K14/K20), `years` = `remain ÷ saving_year` (L14/L20), and `eta` = today + `round(365 × years)` days (J11/J17). The formula goals have no stored amount: 3rd target = `living_budget × goals.goal3_inflation × 12 × goals.goal3_years` (O14, defaults 1.07/30), `remain` vs 流動資產 (O15), `years` = `remain ÷ ((saved_avg + interest_avg) × 12)` (O16); Final Target = `salary × goals.final_replacement × 12 ÷ N4` (P14, default 0.7), `remain` vs 總數 (P15), `years` = `remain ÷ (total_change_avg × 12)` (P16). The formula goals also carry `eta` = today + `round(365 × years)` days — the same rule as the milestones'. Every row also carries `target_date`, its stored fixed deadline from `goals.goal1_target_date` / `goals.goal2_target_date` / `goals.goal3_target_date` / `goals.final_target_date`, echoed even while the row's derived figures are absent, plus backend-computed `eta_after_target`: true only when both dates exist and `eta` is strictly after `target_date`. The target date never feeds target/remain/years/pace/`eta`; a manually corrupted stored date that is not canonical `YYYY-MM-DD` makes the overview read fail as corruption (409) rather than silently omitting or normalizing it. In the card the calculated date column is 預測日期 and the stored deadline column after it is 目標日期; while `eta_after_target` is true the 預測日期 cell uses the existing negative/red style and carries a screen-reader-only `（遲於目標日期）` note, with no extra visible label. Each row also carries a `基數` cell naming the figure its `remain` subtracts (現值 for the milestones, 流動資產 for 3rd, 總數 for Final) and a `步伐` cell naming the pace its `years` divides by (存/年 for the milestones, `(歷年存+息)×12` for 3rd, `歷年總變化×12` for Final) — both with the live value beneath the name, so a row reads target − 基數 = remain ÷ 步伐 = years. Every figure is `—` while its inputs are missing or a divisor is zero, and a goal with `remain ≤ 0` shows `已達成` instead of the sheet's negative years / past date. The milestone amounts, formula constants, and four target dates live in the 設定 tab's 目標 section: clearing an amount blanks that milestone; clearing a constant restores its default; blanking a date clears it. Muted footnotes expand the formula targets with live values — `3rd = 生活預算 × 通脹 × 12 × 年期`, `Final = 薪金 × 替代率 × 12 ÷ N4` — using the effective constants echoed on the `goals` block (`goal3_inflation`/`goal3_years`/`final_replacement`), and `存/年` as `AVERAGE` over its five yearly terms (`近12月存×12`, `近3年invested`, `MM月均×12`, `歷年存×12`, `(歷年存+息)×12`), each yearly value read from `goals.saving_terms` (`saved_year`, `avg_invested`, `mm_year`, `running_saved_year`, `running_combined_year`) beside the raw monthly inputs echoed on the block. The 3rd/Final `步伐` cells show each formula goal's `pace` (`third.pace` = `running_combined_year`, `final_goal.pace` = `total_change_avg × 12`) — all computed in `calc::overview_goals`; the page does no math.

Beside its figures the 目標 card shows when its settings were last saved. `GET /api/overview` returns `goals_last_saved` — the stored `goals.updated_at` string (the 目標最後更新 stamp, the time of the most recent 目標 save), absent until the first 目標 save. Every `PATCH /api/settings` that carries a 目標 field overwrites it with the save time, even when no value changed; a patch without 目標 fields leaves it alone. It never feeds any `goals` figure. The card shows it as small muted text `最後更新 YYYY-MM-DD HH:mm` (local time, to the minute) directly after the card title, and shows nothing there while it is absent.

The `Money Master` card mirrors `Overview!J29:N35` — the bank app's savings challenge (started 2023-10-27, 36 months / HK$1M). Stored in `app_meta` and editable in the 設定 tab's Money Master section: `money_master.start_date`, `saved` (the bank's running total — typed monthly since the bank's own formula is unknown and the challenge predates tracked data), `target_months`, `target_amount`, plus optional `month_now`/`coming_save` overrides that pin their figures while set. The response derives `month_now` = full months elapsed since `start_date` + 1 (the bank's 1-indexed counter — verified against the bank's live display), `months_left` = `max(1, target_months − month_now + 1)`, `coming_save` = `salary + (target_amount − saved)/months_left` (negative while ahead — the bank shows the same), `avg_per_month` = `saved/month_now` (M31), `yearly_rate` = `avg × 12` (N31), `time_progress`/`saved_progress`/`progress_gap` (K33/L33/M33), and `can_use` = `salary − coming_save` (K35 — equals the over-target excess while ahead). Each figure is `—` while its inputs are missing. A new challenge is pure settings reconfiguration: update `start_date`/`saved`/targets and clear any overrides.

## The 預測 forecast grid (Overview!A20:H36)

```text
OverviewView loads GET /api/forecast together with GET /api/overview
  → routes/forecast.rs → service::forecast::build loads the inputs —
    nothing in the grid is persisted except forecast_items — then
    calc::forecast_grid assigns each event to its column once and builds
    the seven month columns' (current .. +6) chained figures plus each
    cell's lines and figure, one cell per plan row (hs_deposit, sc_deposit,
    interest, tax, stock, bill, other)
  → OverviewView renders each plan-row cell's `figure` and lists its lines
    in the editor — it never re-buckets or sums
```

Each month's `cells` carry `plan_items` (the month's items of that kind), `placements`, `trade_lines`, `ibkr_lines`, and `figure`. The backend owns the routing and the figure: the `bill` cell's figure is the month's `bill`, the `interest` cell's is the month's `interest`, and every other cell's is Σ plan items + Σ −principal of placements + Σ trade and IBKR line amounts, absent (`—`) while the cell lists nothing.

The card mirrors the sheet's row order — `ref check`, `半流動`, `活期`, `定期 + SC`, `start`, `salary`, `支出`, `定期 finish`, `定期 HS`, `SC高息馬拉松`, `利息`, `Tax/基金/醫療保險`, `股票`, `繳費`, `TBC - 定期 end`, `TBC` — with months as columns and `—` for absent figures. The sheet's monthly ritual (re-anchor `B22`/`B24`/`B25`, copy `C28:H36` left, fix `H`) disappears: the window rolls by itself and every line derives:

- `start` — the current month's `start_cash` (月初出糧後, entered in 月結), falling back to the live 活期 sum while unset (zero with no bank/card account); later columns chain from the previous column's `cash`
- `salary`/`spend` — the `ledger.salary` setting and −`living_budget` from the averages block
- `定期 finish` — Σ `principal` of deposits whose `end_date` falls in the month (the `2026回報率`/`定期Info` SUMIFs)
- `利息` — deposit interest ending + HK dividends + bond coupons at their received or expected figures + `interest` items; each column also carries `interest_components` so clicking the cell lists every auto receipt (定期/債息/派息, 已收 or 預計)
- `繳費` — −`forecast.bill_amount` (default `2158`, editable in 設定 → 一般) every Jan/Apr/Jul/Oct; a `bill` item in the month replaces the default
- `TBC - 定期 end` — Σ `−amount` of deposit plans returning that month: `return_month` when set, else `hs_deposit` → +3 months, `sc_deposit` → +4 (the sheet's row-35 lags)
- `定期 + SC` (`locked`) — anchors on the deposits held on the window's first day (`start_date` absent or before the 1st, `end_date` on or after it — not the live active (unreceived) total), then `locked(m) = locked(m−1) − finish − plan placements + real placements − returns`
- real deposit placements — a deposit whose `start_date` falls in the month is a flow in it: 活期 −`principal`, 定期+SC +`principal`, and the deposit appears as a read-only `已定期` line in its bank's cell `placements` (`bank` `HS` → 定期 HS, anything else or unset → SC高息馬拉松; `ForecastItemKind::placement_row`). `start_date` means "the day the money left 活期" — money that left before the month's 月初 figure is dated in the prior month, so it sits in the anchor instead of subtracting twice
- real HK trades — a trade whose `trade_date` falls in the month is a 活期 flow (BUY −`total`, SELL +`total`) and appears as a read-only `已交易` line in the 股票 row (the `stock` cell's `trade_lines`: code, trade type, signed `amount`, date); US trades stay out — they settle inside IBKR, matching the 月結 `trade:` suggestion rule. Stock plan items are never suppressed or auto-converted: a plan is an estimate that may cover several buys of unknown final amount, so the user trims or deletes it once the real trade lands — until then both count. Same 月初 caveat as placements: a trade dated before the month's 月初 figure was entered double-counts — money that already left is inside `start` *and* counted again as a flow
- IBKR 轉入 — an `ibkr_transfers` row whose `transfer_date` falls in the month is a 活期 flow of −`amount_hkd` and appears as a read-only `已轉帳` line in the 股票 row beside the trades (the `stock` cell's `ibkr_lines`: date, signed `amount`; every log row counts, including log-only legacy rows — they moved cash the same way). The `stock` cell's `figure` is Σ `stock` plan items + Σ trade `amount` + Σ `ibkr_lines` `amount`, absent (`—`) while all are empty
- `活期` (`cash`, rendered red while below the response's backend-owned `cash_red_line`, 20000) and `半流動` (`cash + locked`); `ref check` = `半流動 − semi_liquid_target × 流動資產` (the sheet's `H1 ÷ 4` literal, same `strategy.semi_liquid_target` setting as `C14`), rendered red while negative

```text
Click a plan cell → the editor lists that (month, kind)'s items
  → 儲存 PATCHes /api/forecast-items/:id; 刪除 DELETEs it; the add row POSTs
    /api/forecast/:ym/items — each placement is its own row (the sheet's
    =7000+6000 cell is two items); deposit kinds accept a return-month override
複製 on a tax item → POSTs {kind, amount, note} to /api/forecast/{ym}/items
  for the same month next year — the copy lands outside the 7-month window,
  stored but invisible until the months slide forward
轉為定期 on an hs_deposit/sc_deposit item → DepositForm prefilled (principal
  = −amount, bank HS/SC from the kind, end_date = return month's last day,
  and the same 扣自 select as 新增定期)
  → POST /api/forecast-items/:id/convert runs the same placement as
    POST /api/deposits — the deposit insert, the optional 活期 debit, and
    the start month's dep-start:<id> item — and deletes the plan in one
    transaction, so the derived return/lock never double-counts (a rejected
    debit leaves the plan in place); when the deposit's dates match the
    plan's the grid totals are unchanged — the placement replaces the plan
    flow, and only the deposit's interest is added in its end month
```

Items whose month sits outside the window stay stored: future ones slide in as the months pass; stale ones (month already past) fire nothing — matching the sheet's shifted-out cells, and preventing a real deposit created without conversion from being double-counted by its leftover plan. One caveat: while `start_cash` is unset the first column's `start` falls back to the live 活期 sum, which is a "now" figure — a current-month placement or finish then counts both in that figure and again as a flow, so the first column can double count until the 月初 figure is entered.

## Edit the IBKR figures

The same `IbkrCard` component renders on 總覽 and on 美股 → 總覽 — same table, same 編輯 form.

```text
The broker cash amounts are not only manual: `POST`/`PATCH`/`DELETE
/api/trades` move the USD broker row when a US trade with 股數 > 0 settles
(BUY −total, SELL +total, and the recorded `settled_amount` reversed on
edit/delete — see stocks.md), and US dividend 收訖 credits it through the
receipt rule. PATCH /api/ibkr remains the reconcile path for what the app
cannot see (IBKR interest, in-app FX conversions).

Click 編輯 on the IBKR card → PATCH /api/ibkr with the three account fields
  → service::overview validates non-negative finite numbers, then in one
    transaction writes each provided account field to its broker
    cash_accounts row's amount (null sets 0), writes now_value to the
    ibkr.reported_value setting, and returns the block with the derived
    figures recomputed — a patch never appends to ibkr_transfers
  → 美股 → 總覽 swaps in the returned block; 總覽 reloads the whole view so the
    asset-table IBKR row, totals, liquidity tiers, and goals refresh

Click 轉入 on the same card → a form (amount, date defaulting to and capped
    at today, a source select of the HKD bank accounts preselecting HS, and
    a before→after preview of the source and IBKR HKD) →
    POST /api/ibkr/transfers
  → service::ibkr validates (amount finite > 0, date ≤ today, source an HKD
    bank account — `from_account_id` else the `HS` row — with a sufficient
    balance, checked inside the transaction), then in one transaction
    appends the `ibkr_transfers` row recording both account ids, debits the
    source, credits the IBKR HKD broker row, and records the month's
    `ibkr:<id>` adjustment item (IBKR 轉入, −amount — skipped while the
    month row is missing, where the suggestion fallback covers it)
  → the card refetches the block; 總覽 reloads so the HS row, 活期, and
    IBKR HKD 現金 all update

The card shows no transfer history — it lives on the 美股-only
股票 → 轉入記錄 tab:
IbkrTransfersView → GET /api/ibkr/transfers → the log, newest first
    (date, amount, source label or —, plus a 累計 row)
刪除 on a row (confirmed) → DELETE /api/ibkr/transfers/:id
  → reverses the recorded balance moves exactly (a NULL or deleted account
    skips its side), drops the `ibkr:<id>` month item and its dismissals,
    then deletes the row; the list reloads
```

`ibkr.reported_value` (shown as 現值) is the account total as the IBKR app displays it — its implied FX rate differs from the `fx_rates` USD rate, so it stays a manual input. `computed_total_hkd` is the sheet's `美股!B7` `(美股市值 USD + USD cash) × rate + HKD cash`; `vs_now_value` is the cross-check gap between the two.

## Month Stat (總覽 → 月結)

```text
MonthStatView loads GET /api/months/summary + /api/months?year=YYYY
  + /api/settings + /api/manual-assets + /api/cash-accounts
  → service/months.rs derives every stored row first, then filters by year,
    so December still gets its end_cash from January
  → NULL total_assets/liquid_assets fill from live totals — only for months
    at/after the current month — with total_assets_live/liquid_assets_live set
```

**Payday entry** (`PATCH /api/months/:ym`, upsert): stores `start_cash` — the 新增月份 form takes no 月初 input, so a created row has none until 重新擷取 or a manual edit; the form sends `total_assets`/`liquid_assets` explicitly `null`, so the row starts live (即時) — a bare create patch that omits them still snapshots the live values — and defaults `salary` to the `ledger.salary` setting. Derived columns: `end_cash = end_cash_override ?? next row's start_cash − this row's salary` (the sheet's `=F(n+1) − <own salary>` — March rows prove it uses the pre-raise literal; `end_cash_override` is the editor's 月尾 field for hand-frozen months the chain can't reproduce, e.g. 2023-12's typed balance — blank/`null` derives), `month_spend = start_cash + Σadjustment − end_cash`, `living_spend = month_spend − Σextra_spend − Σ exclude_from_living entertainment`, `saved = salary − month_spend + Σincome`, `interest = Σ auto events (received deposit interest ending in the month + received coupons + received HK dividends) + Σ interest items`, `entertainment = Σ entertainment items`, `Changed = next − this` for both asset columns — the last stored row, while it is the current month, diffs the live totals instead (the sheet's last-row C/E cells read live `B1`/`H1`), so the in-progress month's change counts in the yearly Σ總數+.

**Suggestions** (`GET /api/months/:ym` → `suggestions`, for every stored month — `suggestions_actionable` marks the month ≥ previous month where accept/dismiss/undismiss apply; earlier months' candidates are informational): `dep-start:<id>` −principal (only with `start_date`), `dep-end:<id>` +principal+interest, `trade:<id>` −BUY/+SELL total (HK only), `div:<id>` (HK only — US dividends stay inside IBKR) / `coupon:<id>` +received amount, or the pending expected/estimated figure while not yet 收訖 (skipped while no amount is known — a 待定 coupon or estimate-less dividend), `bond-end:<id>` the maturing bond's principal until 收訖 — the same Candidate the 收訖 write stores, so they always agree — `aia-pay:<id>` premium × USD→HKD (skipped without a rate), `ibkr:<id>` `IBKR 轉入` −amount (cash-moving transfers only — the item is normally stored by `POST /api/ibkr/transfers` itself; the candidate covers a transfer recorded before its month row existed, and log-only legacy rows never suggest), `pool-input` +pool_input. Accepting stores an item with the same `auto_key` (second accept → 409); dismissing writes a tombstone so the candidate stays listed flagged `dismissed` — shown as `忽略（不計）`, never counted — and `POST /api/months/:ym/items/undismiss` removes it, restoring the pending row. Deposits without `start_date` stay manual items. `interest_auto` lists the auto 利息 components (per deposit/coupon/HK dividend, with label and amount) that the derived `interest` adds on top of `interest` items — marking a dividend or coupon 收訖, or a deposit's 收訖, updates the figure with no month write; unreceived components carry `received: false` and preview muted in the breakdown without counting (with the expected/estimated amount, or `—` while 待定).

**Frozen vs live**: `改為即時` patches both totals to `null` (live); `重新擷取` (`recapture: true`) re-snapshots the totals and `start_cash` (月初 = the live 活期 sum, Σ `cash_accounts` bank and card rows — an explicit `start_cash` in the same patch still wins). The pool balance chains per year: `balance(y) = balance(y−1) + Σinterest×rate(y) − Σentertainment + Σpool_input`, where `rate(y)` is the exact year's `pool_rates` row else the latest earlier year; years with no rate contribute zero pool income.

**Settings**: `PATCH /api/settings` writes `ledger.salary`, the `pool_rates` row for `pool_rate_year`, `forecast.bill_amount`, `strategy.semi_liquid_target`, and the 目標 settings `goals.goal1_amount`/`goal2_amount`/`goal3_inflation`/`goal3_years`/`final_replacement` — all through `store::settings`, the only module that touches `app_meta`. The 活期 rows live in `cash_accounts` (with a per-currency default-receipt flag) and the asset rows in `manual_assets`; both are editable on the 設定 tab. Deposits carry `start_date` (optional, `YYYY-MM-DD`) which enables `dep-start` suggestions. Settings and `deposits.start_date` are seeded once by import and never overwritten afterward.

## Load the 總覽 → 趨勢 view

```text
TrendView uses usePage(() => api.listMonths()) → GET /api/months
  → the Month Book derives every row's effective total_assets/liquid_assets,
    resolving live values where applicable
  → TrendView selects `(data ?? []).slice(-7)`, preserving chronological order
  → TrendChart renders the shared-scale 總數 and 流動資產 lines, with gaps and
    `—` tooltip values for absent figures; the frontend does no financial math
```

The full-width 資產趨勢 card reuses the existing month-list read model. It adds no endpoint, stored value, or recalculation; with no rows or no asset values it shows a no-data placeholder.

## Load the 總覽 → 年結 view

```text
YearReviewView loads GET /api/year-review
  → store/ loads month_stats + items + pool rates, year_snapshots, the
    year_review records, HK + US trades + dividends, the fx_rates USD rate,
    deposits, bonds + coupons, and manual_assets; service/year_review.rs
    assembles them into rows
  → calc/year_review.rs::year_review_rows builds one row per year from the union of
    years present in those inputs
  → the frontend renders one block per year mirroring the sheet's
    A–D ledger, E–G investment and H–M asset groups
```

Each row reproduces the workbook block:

- Ledger group — 總數+/平均總數+ (Σ `total_change` and ÷12), 支出/平均支出 (Σ `month_spend`), 生活平均支出 (the sheet's `AVERAGE` over recorded living spends), 開心 Pool 收入/支出/結餘 (chained `pool_balances`), plus the D-column YoY ratios.
- Investment group — 利息回報 and 平均回報 (`interest ÷ 12` flat, even mid-year), 投資P/L (HK `sold_pl`), 美股P/L (US `sold_pl`, USD display-only — never feeds 投資純利), 投資純利 (`interest + sold_pl`), IBKR 轉入 (Σ the year's `ibkr_transfers`), invested (`HK net invested + 當年轉入 + invested_adjustment`), invested % (`invested ÷ (收入 + 利息回報)`), Irene + 開心 Pool (`pool_input_sum` — Σ `pool_input`), plus the G-column YoY ratios.
- Asset group — 債券 (principal held in the year + coupons received), 港股 (yearly HK row: cost/dividends/rates/year-end value; 派息 counts received only), 美股 (the yearly US row, same five figures in USD; 成本/市值 also carry `us_stock_*_hkd` = the USD figure × the stored USD→HKD rate, shown as a muted HK$ sub-line), 定期 (deposits ending in the year, `End ≤ today`), the three blended 回報率 rates (income-returns ÷ bond+cost, all-returns ÷ bond+市值, income-returns ÷ bond+市值 — US figures join converted at the stored `fx_rates` USD rate; a year carrying US figures but no rate reports the blends `—`), 收入, 平均收入 (÷12), and 存/平均存/存% (`income − spend`, ÷income), plus the 收入 YoY.

`pool_income`/`pool_spend`/`pool_balance`, `interest`, `interest_avg` and `irene_pool` always read 0 without month data — the sheet's own formulas do the same.

## Load the 總覽 → HappyPool view

```text
HappyPoolView loads GET /api/months/summary
  → routes/months.rs derives the same per-year summaries as 月結, then
    calc/months.rs::pool_totals sums them into the response's pool_totals
```

`pool_totals` covers every stored year: `ilex_input` = Σ `pool_income` (Σ `interest` × that year's pool rate), `irene_input` = Σ `pool_input` (the 月結 `Irene + 開心 Pool` column), and `irene_payable` = `ilex_input ÷ 2 − irene_input` — what Irene still owes to match iLex's half, negative while she has overpaid. It also carries two averages over *active* years — a stored year whose pool income, `pool_input` or 娛樂支出 is nonzero (the in-progress year counts as a whole one): `avg_spend` = Σ `entertainment_sum` ÷ active years and `avg_input` = (`ilex_input` + `irene_input`) ÷ active years, both `0` with no active year. Nothing is stored or rounded.

The page shows six headline cards in two rows — 開心 Pool (the live chained balance, the same figure as the 總覽 tile) and Irene payable highlighted on the first row, with iLex, Irene, 平均支出 (`avg_spend`), and 平均 input (`avg_input`) on the second — then a per-year table in ascending order with 結餘 (the chained `pool_balance`), iLex input (`pool_income`), Irene input (`pool_input_sum`), and 支出 (`entertainment_sum`). Years whose pool income, pool input and 娛樂支出 are all zero are hidden. Each row's `copy` button writes `year, 結餘, iLex input, Irene input, 支出` as tab-separated 2-decimal numbers (no commas or `$`), so a Google Sheets paste fills adjacent cells. There is no editing here — inputs stay in 月結.

## Edit Year in Review manual figures

```text
Click 收入 / invested 調整 / 月薪增幅 / 投資P/L / a 債券 or 定期 cell, type
the value, save
  → PATCH /api/year-review/:year
  → manual fields (income, invested_adjustment, raise, bond/deposit
    overrides) upsert the year_review row; clearing the last field deletes it
  → sold_pl instead upserts year_snapshots.sold_pl for HK — the same
    cell the yearly table edits — so both views agree
  → null clears a field; the next read re-derives it
```

Cells holding a stored value are marked `*`; empty input clears the field back to live derivation. 月薪增幅 normally shows the salary-derived figure (last stored month salary of the year minus the prior year's, floored at 0); an override marks `*` — negative allowed — and clearing resumes derivation. Clearing a seeded past-year bond/deposit override exposes the true records — a matured bond deleted from the workbook will then show 0/absent, which is honest history rather than a bug.

## Year-end actions

Once a year, around Dec 31 (or early January):

1. **Freeze the ending year's stock figures** — 股票 → 總覽 → 每年總覽, click 凍結 on the year row, once per market (HK and US). This stores the cumulative 成本 and the live 總市值 into `year_snapshots`. A past year without a snapshot cannot recompute its year-end 市值 — there is no historical price series — so the column would go blank. `invested` needs no freeze (trades always derive it) and 凍結 never touches `sold_pl`.
2. **Enter the year's realized P/L** — the 賣出損益 cell on each market's yearly row, or the 投資P/L cell on 總覽 → 年結 (both write `year_snapshots.sold_pl` for that market-year). Enter 0 when nothing was sold: 投資純利 (`interest + sold_pl`) stays absent until a value exists.
3. **Enter 收入** on 總覽 → 年結 — the year's hand-entered salary total. Also set **invested 調整** if `invested` should include money outside HK trades and the year's IBKR 轉入 (which now derives from the transfer log — the sheet folded US principal and bond purchases into it); the app keeps it as a separate add-on so the two stay reconcilable.

At year start nothing is required:

- The new year's rows appear automatically once the first month row or trade exists.
- The 開心Pool chain resets per year; its rate falls back to the latest earlier year — set the new year's rate in 設定 → 開心Pool only if it changed.
- Update 薪金 (`ledger.salary`) only if salary changed — new month rows snapshot it.
- No 債券/定期 overrides are needed for future years: the app keeps matured history, so those columns keep deriving. The seeded overrides exist only for years the workbook deleted.

The month ledger, deposits, dividends, coupons, and MPF all roll across the boundary on their own.

## Download the analysis export

```text
Export link (總覽 sub-tab row, after 趨勢) → GET /api/export/analysis
  → routes/export.rs hands off to service/export.rs, which composes
    service::overview::build + service::forecast::build +
    service::summary::summarize_market (HK and US) — no stored data of its own
  → the response is application/json with Content-Disposition
    attachment; filename="wealth-export-<as_of_date>.json"
```

The snapshot is the same figures the pages show, reshaped for an external AI: `meta` (as-of date, USD→HKD rate, goal-3 target), `liquid_assets_summary` (the 流動資產 breakdown), `cash_flow_momentum` (salary + the trailing 12-month averages), `upcoming_cash_flow_and_rigid_expenses` (the seven 預測 months — projected 活期/半流動資金/maturing deposits, plus `rigid_expenses`), and `equity_holdings` (active stocks per market with shares, market value, cost, dividends, and cumulative yield). A rigid expense is a Tax/Bill/Other plan item (`item` = its note, `amount_hkd` its signed amount); a quarter-month bill that came from the recurring-bill default — not a stored Bill item — is synthesized as a `差餉` line since it has no `forecast_items` row. US rows carry `*_usd` and `*_hkd` money fields (`_hkd` absent while no rate is set); `dividend_yield_pct` is the cumulative 累計派息 ÷ 總買入成本, not annualized.
