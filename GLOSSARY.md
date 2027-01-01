# Glossary

Domain terms as this codebase uses them — the local wealth-report app that
replaced `財富分析報告.xlsx`. Code, specs, docs, and proposals should use these
names rather than synonyms. Chinese UI labels are canonical where the app
shows them; code identifiers are noted inline where they aid navigation.

## Markets & trades

**Market**: the stock universe a record belongs to — exactly one of `HK` (港股)
or `US` (美股). Codes are unique within a market, not across markets.

**股票代碼 (stock code)**: a stock's identifier within its market — the Chinese
name for HK stocks, the ticker for US stocks.
_Avoid_: symbol, ticker alone, name

**現價 (current price)**: a stock's latest stored price — entered manually
or applied by a user-triggered Yahoo fetch. Stocks without 現價 are excluded
from market-value totals and listed in `totals.excluded_codes`.
_Avoid_: price, last price, quote

**類別**: a trade's side — `BUY` or `SELL`.

**總買入成本 (buy cost)**: Σ BUY `total` for a stock; a SELL never reduces it.

**加權平均買入單價 (weighted average buy price)**: `總買入成本 ÷ Σ BUY 股數` —
divides by shares *bought*, not shares held (spreadsheet-compatible quirk,
deliberate).
_Avoid_: average cost, cost basis, avg buy

**平均單價**: a trade's per-share price including fee — `total ÷ 股數`; empty
for zero-share rows.

**未實現報酬率 / 未實現金額**: a market's unrealized pair —
`(market_value − buy_cost_priced) ÷ buy_cost_priced` and the difference itself.

**上月 / 最高**: a market summary's last-month and all-time-max unrealized
figure pairs, derived on read from market history, seed marks, and current.

**Seed mark**: a stored floor for 最高 — a workbook-era high the running max
can never drop below. Stored per market (`market.{HK,US}.seed_max_*`
settings keys), per MPF account (`seed_max_rate`/`seed_max_gain` columns),
and for MPF totals (`mpf.seed_max_*` keys).

**Hidden stock**: a stock flagged inactive — omitted from 持倉總覽 rows but
still counted in totals and sector rollups (display-only).

**持倉總覽**: the per-market portfolio summary view/table.

## Dividends & receipts

**派息**: a dividend record — `estimated_amount` while pending,
`received_amount` once paid.

**收訖 (received)**: the user-confirmed receipt mark on a deposit, bond
principal, coupon, dividend, or family deposit
(`received_at`/`received_amount`). It is the
single point of truth that flips activity, credits cash, and feeds month 利息.
_Avoid_: confirmed, collected, completed

**待定**: a pending coupon or dividend with no fixed amount — previews in
breakdowns but is never suggested as a month item.
_Avoid_: pending, unknown

**Withholding tax**: US dividend tax withheld at source (`withholding_tax`);
`received_amount` stores the net (gross − tax).

## Month ledger (月結)

**月結**: the month-by-month cash ledger — spending falls out of bank-balance
differences; individual transactions are never logged.
_Avoid_: monthly statement, transaction log

**月初 (start_cash)**: 月初出糧後 — the 活期 total measured right after
payday salary lands.

**月尾 (end_cash)**: 月尾出糧前 — the 活期 total just before the next payday;
derived as next month's 月初 − this month's salary unless `end_cash_override`
is stored.

**月支出 (month_spend)**: `月初 + Σ 調整 items − 月尾`.

**生活支出 (living_spend)**: `月支出 − Σ extra_spend − Σ excluded 娛樂 items` —
the everyday living cost.

**存 (saved)**: `salary − 月支出 + Σ income items`.

**利息 (interest)**: a month's interest figure — Σ *received* auto components
(deposit interest, bond coupons, HK dividends; US dividends stay inside IBKR
and are never counted) + Σ `interest` items.

**娛樂支出 (entertainment)**: Σ `entertainment` items — fun spending counted by
the 開心Pool.

**Month item**: a labeled line on a month in one of five categories:
`adjustment`, `extra_spend`, `income`, `entertainment`, `interest`.

**調整 (adjustment item)**: a bank in/out that must not count as spending —
定期 start/end, stock buys/sells, received dividends/coupons, IBKR 轉入.
_Avoid_: transfer, non-spend

**extra_spend item**: real spending excluded from 生活支出 — a TV, an AIA
premium, tax, doctor.

**即時 (live)**: a month whose `total_assets`/`liquid_assets` is NULL — every
read derives the figure from the current portfolio; marked 即時 until frozen.
_Avoid_: realtime, computed

**重新擷取 (recapture)**: the freeze step — snapshots live totals and 月初
(the live 活期 sum) into the month row; clearing the fields returns it to 即時.
_Avoid_: refresh, snapshot

**總數 / 流動資產**: the month's stored-or-live asset totals (`total_assets`,
`liquid_assets` — the sheet's `Overview!B1`/`H1`).

**Candidate**: an event-derived month-item suggestion carrying a stable
`auto_key` — accept stores it as an item, dismiss records the key and the row
stays listed flagged `忽略（不計）` (uncounted) until undismissed. Listed for
every month; actions only for the previous month and later. A Candidate
carries its expected amount until 收訖; at 收訖 the stored item takes the
received amount — what actually landed — whichever way it got stored.
_Avoid_: suggestion, auto-item

**Month book**: the assembled 月結 ledger for reads — all stored month rows,
their items, the derived stat rows, live totals, the live tail, pool rates,
and HK sold P/L. Every month-derived read opens the book (`MonthBook::open`)
and asks it questions — `months`, `month`, `year_summaries`,
`running_averages`, `trailing_averages`, `pool_balance`, `pool_rate` — never
its raw parts.
_Avoid_: pipeline, month load

**Live totals**: the 總資產/流動資產 aggregate computed from current data
(HK + US market value, active 定期/債券 principal, AIA, MPF, manual assets,
活期, IBKR cash, minus/plus 開心Pool) — "live" because it reflects now, not a
stored figure. Month NULL totals fill from it at/after the current month.
_Avoid_: totals, overview totals

## 開心Pool

**開心Pool (HappyPool)**: the shared fun-money pool — fed by year's interest ×
pool rate plus contributions, spent on 娛樂支出.

**Pool rate (娛樂 rate)**: one stored rate per year (`pool_rate`); a year with
none falls back to the latest earlier year's rate.

**Pool income**: `Σ interest × pool rate` for the year — iLex's
contribution; `ilex_input` is its all-years Σ in the summary.

**Pool input (Irene + 開心 Pool)**: manual contributions to the pool, stored
per month as `pool_input`; `irene_input` is its all-years Σ in the summary.

**Pool balance**: chained yearly — `prev closing + pool income −
Σ 娛樂支出 + Σ pool_input`.

**Irene payable**: `ilex_input ÷ 2 − irene_input` — what Irene still owes to
keep the split even; may be negative.

## Holdings instruments

**定期**: a time deposit — label, bank, principal, rate, interest, start/end
dates; active until 收訖.

**已到期未收**: an unreceived 定期 or 債券 past its end or maturity date —
still active in aggregates; activity is `!received`, not the date.
_Avoid_: matured, overdue

**End**: a deposit's terminal state — set by 收訖, never by the end date alone.

**提早贖回 (early redemption)**: a 收訖 whose 收訖日 precedes the deposit's
contract `end_date` — the stored `end_date` shortens to the 收訖日 and
`note1`/`note` gains a `提早贖回，原到期 <original end_date>` annotation
preserving the contract maturity. The dep-end item and month 利息 land in
the received month.

**Derived rate**: a deposit's annual rate computed on read —
`interest ÷ principal × 365 ÷ days` — only when no rate is stored; flagged
as derived, never persisted.

**債券**: a bond — principal, coupons, maturity; active until its principal
收訖, not until its maturity date.

**Coupon (票面息)**: a bond's scheduled interest payment with `pay_date`;
待定 until its rate is fixed.

**MPF account**: a Mandatory Provident Fund account — trustee, contributions,
帳戶結存 (balance).

**AIA policy**: an AIA insurance/annuity line — `premium_usd`, `value_usd`,
`withdrew_usd`, `remaining_years`, `next_pay_date`.

**繳費 / 提取**: AIA payment and withdrawal events — each atomically updates
the policy and stores the prior values, so deleting the event undoes it.

**display_value**: the AIA account-display figure — only `in_account` policies
count.

**excluded / in_account**: AIA row flags — `excluded` drops the row from
portfolio totals, `in_account=false` drops it from `display_value` only.

**家人 deposit**: a family member's deposit record — record-only, no cash or
month-item side effects.

## Cash & accounts

**活期**: demand-account money — the non-broker HKD cash accounts netted:
`bank` deposits (HS, 渣打) plus `card` liabilities (信用卡); a negative card
balance subtracts what is owed. IBKR broker cash is not 活期.
_Avoid_: checking, savings

**Cash account**: a stored money balance — role `bank` (HKD, e.g. HS/渣打),
`card` (HKD liability, e.g. 信用卡) or `broker` (IBKR HKD/USD); the umbrella
term covering 活期 and IBKR broker cash.

**信用卡**: a card liability cash account — the balance is entered negative
(minus = 欠款 owed). Never a 預設收款 or 存入活期 target — a refund is
entered by editing the balance — and never a 調撥 source; paying it down is
a 調撥 into it. Paid in full right after payday, so it reads ~0 at every
月初 measurement and the 月結 is unaffected.

**Cash movement**: a recorded change to a Cash account caused by a money
event — a 收訖 credit, a 定期 placement debit, an IBKR 轉入, or a US trade
settlement. Recorded with the event so it can be undone exactly; an undo
skips an account that no longer exists.
_Avoid_: transaction, transfer (that is 轉入), credit alone

**IBKR**: the Interactive Brokers account — US stock value + HKD/USD broker
cash + the 轉入 log.

**轉入**: an IBKR transfer — moves HKD from a bank cash account into the IBKR
broker account atomically; log-only rows (no `from_account_id`) never suggest
month items.
_Avoid_: deposit, funding

**活期調撥**: a move of HKD out of a 活期 bank account into another bank or
card account (e.g. HS → 渣打, HS → 信用卡); the source loses exactly what the
destination gains, and a move larger than the source balance is refused.
The 活期 total is unchanged, so nothing is recorded and no month item is
suggested; the undo is a 調撥 back.
_Avoid_: transfer, 轉入

**Manual asset (資產)**: a non-cash stored balance (e.g. Irene, HS人壽) with
`liquidity` `short`/`long` — drives 策略 tier placement.
_Avoid_: asset row, misc asset

**USD fx rate**: the stored USD→HKD rate; USD-denominated figures are absent
while it is unset.

## Overview & planning

**總覽**: the overview page — headline totals, asset allocation, IBKR block,
averages, 投資目標, 目標, 策略, 預測, Money Master.

**趨勢 (Trend)**: the recent-history view under 總覽 — a shared-scale chart of
the effective 總數 and 流動資產 for the seven most recent stored month rows,
oldest to newest. Absent values stay absent rather than becoming zero.

**半流動資金 (semi-liquid funds)**: assets liquid within days — tracked
against a configurable target ratio.

**投資目標 (investment target)**: the savings/investment goal formula —
target/remain/growth derived from income, 月薪增幅, and running averages.

**目標 (goals)**: the milestone cards — formula footnotes and reached flags; the
assessment advice names the same four rows `1st 目標`/`2nd 目標`/`3rd 目標`/`最終目標`
(`最終目標` being the advice's name for the row the card labels `Final`).

**預測日期 (goal ETA)**: a goal row's backend-calculated date (`eta`) —
today + round(365 × years) days; distinct from the separate 預測 cash-flow grid.

**目標日期 (target date)**: a goal row's user-entered fixed deadline
(`target_date`), stored in settings and echoed independently of derived figures.

**目標最後更新 (goals last saved)**: the moment the 目標 settings were last saved —
every save of the 目標 settings renews it, whether or not a value changed;
the stamp is absent until the first save.
_Avoid_: last modified, last changed, 目標日期 (that is a goal row's deadline)

**策略 (liquidity tiers)**: the 短期可取回 / 長期可取回 breakdown — manual
assets placed by their `liquidity` field.
_Avoid_: strategy

**預測 (forecast)**: the month-window cash projection grid — salary/spend,
deposit finish, bill, interest, plan rows, trade lines, locked chain.
_Avoid_: projection

**Locked chain**: the forecast's committed 定期+SC anchor path — events that
must happen, so later columns chain from them.

**Forecast cell**: one (month, plan row) square of the 預測 grid as the
backend returns it — the month's plan items of that kind, its read-only
placement/trade/IBKR lines, and the `figure` the grid shows. Routing a line
to its row and summing the figure happen in the backend only.
_Avoid_: cell sum, bucket

**Plan item**: a user-planned forecast cell (e.g. a deposit placement or
轉為定期 conversion) that edits the projection without moving money yet.

**Bill**: the forecast's recurring-bill amount setting.

**Analysis export**: the `GET /api/export/analysis` snapshot — the
總覽/預測/股票 figures reshaped into one JSON attachment for an external AI.
Derived on read; nothing is stored.

**Rigid expense**: an analysis-export line for a forecast month's obligatory
outflow — a Tax/Bill/Other plan item, or the synthesized quarterly `差餉`
when the recurring-bill default fired. Deposit placements, interest, and
planned stock trades are never rigid expenses.

**Money Master**: the bank-app savings challenge block — counters
(`start_date`/`target_months`/`target_amount`/`month_now`) copied from the
bank app, not derivations of tracked data.

## 評估 (Assessment)

**評估 (Assessment)**: one rule's advice line — a rule detects a condition in live
data on read and the backend composes the sentence with the figures inside;
never stored, triggering is pure derivation. Each carries a stable `rule_key`,
one of the five domains (流動性、應收款、股票、現金流、目標), and a severity.
_Avoid_: tip, suggestion (that is Candidate), note

**Rule key**: a stable string identifying which rule produced an assessment —
the contract future dismissal or dedup can attach to without wording changes
(mirrors the Candidate's `auto_key`).
_Avoid_: rule id, rule code

**需行動 / 留意 / 正面**: the three severities — something to fix, drift worth
knowing, and advisor-style good news.
_Avoid_: warning, alert, importance, level

## Year review (年結)

**年結**: the per-year cross-domain review — ledger aggregates, investment
summary, per-asset-class returns with blended rates and YoY deltas.
_Avoid_: yearly summary (that's the per-market stock sheet), annual review

**投資純利 (net investment)**: `利息 + HK sold_pl` — US sold P/L never feeds it.

**月薪增幅 (raise)**: the year's salary increment feeding 投資目標 — stored
override, else `max(0, lastSalary(Y) − lastSalary(Y−1))`.

**Year snapshot**: a year's frozen 年末總成本/總市值/`sold_pl`
(`year_snapshots`); absent → live derivation.

**Blended rate**: the year review's cross-class yields — `income_cost_rate`,
`total_value_rate`, `income_value_rate`; USD figures blend at the fx rate and
are absent while it is unset.

## Deltas (按年)

**支出型指標 (cost metric)**: a figure whose fall is the improvement and whose
rise is the harm — 支出 and 生活平均支出 are the cases, while every other 年結
delta reads the usual higher-is-better way.
_Avoid_: expense metric, inverse metric

## Backend structure

**Page read model**: the response behind a page's `GET …/summary`-style
endpoint (`service::<domain>::summary`, `service::mpf::overview`,
`service::summary::build`) — owned by `service/`, called once by the route,
and `pub use`-re-exported from it so the OpenAPI schema is unchanged. Its
types split three ways: the envelope (and anything `service/` builds
literally) lives next to its builder; `calc`-produced projections live next
to their producer in `calc/`; stored rows, patch bodies, and domain enums
stay in `models/`.
_Avoid_: view model, DTO

**Receipt module**: the write side of 收訖 for every credited receivable —
定期 principal, 債券 principal, 票面息, 派息 — `service::receipt::{receive,
clear, settle}` keyed by `ReceiptKey`. Inside the caller's transaction,
after its guarded row write won, it owns credit → stamp
(`credited_account_id`/`credited_amount`) → month item, the reverse order
on clear, and the no-in-place-amount-edit rule. Domain services own only
their merge, validation, and guarded write. 家人 deposits stay outside it
(record-only).
_Avoid_: receive flow, receipt handler

## Frontend structure

**Page lifecycle**: the frontend counterpart of the Page read model — the
module that loads a page's read model and runs its write actions, owning
the confirm-before-delete, success-message, error-report, and
reload-after-write protocol around every write; one per page, one per form.
_Avoid_: view model, page state, controller, store

**Form lifecycle**: the per-form counterpart of the Page lifecycle — the
`useForm` module owning one form's draft state, the editing sync
(`empty` ↔ `fromEntity`), the submit-through-`run` protocol, and
reset-on-create; the `.form-*` shell classes in `style.css` own the shared
grid/actions markup. One `useForm` instance per editable form.
_Avoid_: form state, form draft, form model

**Form host**: the page-side counterpart of the Form lifecycle — the
`useEditableForm` module owning whether an editable form is open (create
vs edit) and the save → report → reload handoff, keyed by the page's
`showForm`/`editing` state. One per page that hosts an editable form.
_Avoid_: form controller, modal state, edit state
