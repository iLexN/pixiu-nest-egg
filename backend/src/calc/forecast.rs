use super::{
    InterestEvents, SuggestionDeposit, SuggestionIbkrTransfer, SuggestionTrade, in_month,
    interest_components,
};

use chrono::Datelike;
use serde::Serialize;
use utoipa::ToSchema;

use crate::models::{ForecastItem, ForecastItemKind, InterestComponent, TradeType};

/// A real deposit placed in the month (`start_date` inside it) — shown
/// read-only in its bank's plan row alongside the editable `plan_items`.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ForecastPlacement {
    /// The `deposits` row id.
    pub deposit_id: i64,
    /// The deposit's label (`SC-9632`-style), absent while unset.
    pub label: Option<String>,
    /// The deposit's bank; `HS` maps to the 定期 HS row, anything else to
    /// SC高息馬拉松.
    pub bank: Option<String>,
    pub principal: f64,
    /// `YYYY-MM-DD` — the day the money left 活期.
    pub start_date: String,
}

/// A real HK trade dated in the month — a read-only `已交易` line in the
/// 股票 row alongside the editable `plan_items`. US trades never reach the
/// forecast (they settle inside IBKR).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ForecastTrade {
    /// The `trades` row id.
    pub trade_id: i64,
    /// The traded stock's code.
    pub code: String,
    pub trade_type: TradeType,
    /// `YYYY-MM-DD` — the day the trade moved 活期.
    pub trade_date: String,
    /// Signed cash flow: −`total` for BUY, +`total` for SELL.
    pub amount: f64,
}

/// An IBKR transfer dated in the month — a read-only `已轉帳` line in the
/// 股票 row beside the trade lines. Log-only legacy rows appear too: they
/// moved cash the same way.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ForecastIbkrTransfer {
    /// The `ibkr_transfers` row id.
    pub transfer_id: i64,
    /// `YYYY-MM-DD` — the day the money left the bank account.
    pub transfer_date: String,
    /// Signed cash flow: −`amount_hkd`.
    pub amount: f64,
}

/// One (month, plan row) cell of the 預測 grid: the lines it lists and the
/// figure the grid shows for it.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ForecastCell {
    pub kind: ForecastItemKind,
    /// `bill` → the month's `bill`; `interest` → the month's `interest`;
    /// every other row → Σ plan items + Σ −principal of placements + Σ trade
    /// and IBKR line amounts, absent while the cell lists nothing.
    pub figure: Option<f64>,
    /// The month's stored forecast items of this kind — the editable lines.
    pub plan_items: Vec<ForecastItem>,
    /// Real deposits placed in the month (`start_date` inside it), on the
    /// `hs_deposit` cell for bank `HS` and the `sc_deposit` cell otherwise.
    pub placements: Vec<ForecastPlacement>,
    /// Real HK trades dated in the month — `stock` cell only.
    pub trade_lines: Vec<ForecastTrade>,
    /// IBKR transfers dated in the month — `stock` cell only.
    pub ibkr_lines: Vec<ForecastIbkrTransfer>,
}

/// One month column of the Overview 預測 grid (sheet columns B:H).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ForecastMonth {
    /// `YYYY-MM-01`, the first of the projected month.
    pub month: String,
    /// Row 25 start: the first column's 月初(出糧後), later the prior column's
    /// `cash`.
    pub start: Option<f64>,
    /// Row 26: `overview.salary`; absent while unset.
    pub salary: Option<f64>,
    /// Row 27 支出: −生活預算; absent while the trailing window is empty.
    pub spend: Option<f64>,
    /// Row 28 定期 finish: Σ principal of deposits ending in the month.
    pub deposit_finish: f64,
    /// Row 31 利息: deposit interest ending + expected/received HK dividends
    /// and bond coupons in the month + `interest` items.
    pub interest: f64,
    /// The auto receipts behind `interest` (deposit/coupon/dividend) — unlike
    /// the month stat's breakdown, pending components DO count here at their
    /// expected figure; `received` marks the 收訖'd entries.
    pub interest_components: Vec<InterestComponent>,
    /// Row 34 繳費: −`bill_amount` on Jan/Apr/Jul/Oct, or Σ `bill` items when
    /// any exist; absent otherwise.
    pub bill: Option<f64>,
    /// `true` exactly when `bill` is the recurring quarter-month default
    /// (−`bill_amount`, no stored `bill` items in the month); `false` when
    /// stored `bill` items produce `bill` or `bill` is absent.
    pub bill_from_default: bool,
    /// One cell per plan row in sheet order (`ForecastItemKind::ALL`): the
    /// month's plan items, placements, trade and IBKR lines bucketed by row,
    /// each with the figure the grid shows.
    pub cells: Vec<ForecastCell>,
    /// Row 35 TBC - 定期 end: Σ principal returning from earlier plans.
    pub deposit_return: f64,
    /// Row 23 活期 = `Σ(start..deposit_return)` − deposit placements + trade
    /// and IBKR transfer lines; absent while `start` is.
    pub cash: Option<f64>,
    /// Row 24 定期+SC: prior `locked` − finish − plans + placements − returns,
    /// anchored on the deposits held on the window's first day.
    pub locked: Option<f64>,
    /// Row 21 半流動 = `cash` + `locked`.
    pub semi_liquid: Option<f64>,
    /// Row 20 = `semi_liquid` − 流動資產 ÷ 4; absent while either side is.
    pub ref_check: Option<f64>,
}

/// The 活期 red line shared by the forecast grid and 評估 cash-dip rule.
pub const FORECAST_CASH_RED: f64 = 20000.0;

/// The forecast window: the current month plus six ahead (sheet columns B:H).
pub const FORECAST_MONTHS: u32 = 7;

/// The sheet's 差餉 quarter months — the 繳費 row's auto line.
pub const BILL_QUARTER_MONTHS: [u32; 4] = [1, 4, 7, 10];

/// A stored `forecast_items` row reduced to what the derivation needs —
/// kind and amount are read through the borrowed row so a cell's line and
/// the chain can't disagree.
#[derive(Debug, Clone, Copy)]
pub struct ForecastItemFacts<'a> {
    /// The stored row itself — the plan-item line and the kind/amount source.
    pub item: &'a ForecastItem,
    /// The month the cash line lands in (`YYYY-MM-01`).
    pub month: chrono::NaiveDate,
    /// Return-month override (`YYYY-MM-01`); NULL uses the kind's lag.
    pub return_month: Option<chrono::NaiveDate>,
}

/// The inputs `forecast_months` needs, resolved by the caller.
#[derive(Debug)]
pub struct ForecastInput<'a> {
    /// The window's first column — the current month.
    pub first_month: chrono::NaiveDate,
    /// The first column's start: the current month's `start_cash`, falling
    /// back to the live 活期 sum while it is unset.
    pub start: Option<f64>,
    /// `overview.salary`.
    pub salary: Option<f64>,
    /// −生活預算; absent while the trailing window is empty.
    pub spend: Option<f64>,
    /// Live 流動資產 — the ref-check baseline (`Overview!N7`).
    pub liquid_assets: f64,
    /// The configured 半流動資金 target share of 流動資產
    /// (`overview.semi_liquid_target`, 0.25 while unset) — the ref-check ratio;
    /// the sheet's `N7` hardcodes ÷ 4.
    pub semi_liquid_target: f64,
    /// The locked anchor: Σ principal of deposits held on the window's first
    /// day (`forecast_locked_anchor`), not the live "end date not passed" sum.
    pub locked_base: f64,
    /// The effective quarterly 差餉 amount.
    pub bill_amount: f64,
    /// The dated events: `deposits` feeds the finish row (bucketed by
    /// `end_date`, like the sheet's `SUMIF`, regardless of received status)
    /// and the placements; `dividends` (HK) and `coupons` feed 利息 — pending
    /// ones count at their expected/estimated figure, None amounts skip.
    pub events: &'a InterestEvents,
    /// All forecast items; only items whose month is inside the window have
    /// effects (a stale pre-window plan fires nothing — its cell left the
    /// sheet when the window slid past, and its return must not double-count
    /// a deposit that already exists).
    pub items: &'a [ForecastItemFacts<'a>],
    /// The window's HK trades (US trades settle inside IBKR and are never
    /// passed in) — their signed totals move 活期 in their month.
    pub trades: &'a [SuggestionTrade],
    /// The window's `ibkr_transfers` rows — every row moved 活期 in its
    /// month, log-only legacy ones included.
    pub ibkr_transfers: &'a [SuggestionIbkrTransfer],
}

/// One derived month column of the 預測 grid.
#[derive(Debug, Clone, PartialEq)]
struct ForecastMonthDerived {
    pub month: chrono::NaiveDate,
    pub start: Option<f64>,
    /// Σ principal of deposits ending in the month.
    pub deposit_finish: f64,
    /// Auto receipts (deposit interest + dividends + coupons) + `interest` items.
    pub interest: f64,
    /// `bill` items summed when any exist, else −`bill_amount` on the quarter
    /// months; `None` on other months.
    pub bill: Option<f64>,
    /// `true` when `bill` is the quarter-month default rather than stored
    /// `bill` items — set at the same site so the rule can't drift.
    pub bill_from_default: bool,
    /// Σ `tax` + `stock` + `other` items.
    pub plans: f64,
    /// Σ `hs_deposit` + `sc_deposit` items (negative = cash out into lockup).
    pub deposit_plans: f64,
    /// Σ principal of real deposits placed in the month (`start_date` in it).
    pub deposit_start: f64,
    /// Σ principal returning from in-window plans this month.
    pub deposit_return: f64,
    /// Σ signed `trade_amount` of HK trades dated in the month.
    pub trade_flows: f64,
    /// Σ −`amount` of IBKR transfers dated in the month.
    pub transfer_flows: f64,
    /// start + salary + spend + finish + interest + bill + plans + deposit
    /// plans − deposit placements + deposit return + trade flows + transfer
    /// flows; absent while `start` is.
    pub cash: Option<f64>,
    /// Prior `locked` − finish − deposit plans + placements − returns,
    /// anchored on `locked_base`.
    pub locked: Option<f64>,
    /// `cash` + `locked`.
    pub semi_liquid: Option<f64>,
    /// `semi_liquid` − `semi_liquid_target` × `liquid_assets`.
    pub ref_check: Option<f64>,
}

/// The month a deposit-plan item's principal returns: its `return_month`
/// override, else the kind's default lag from the plan month.
fn item_return_month(item: &ForecastItemFacts<'_>) -> Option<chrono::NaiveDate> {
    item.return_month.or_else(|| {
        item.item
            .kind
            .deposit_lag()
            .and_then(|lag| item.month.checked_add_months(chrono::Months::new(lag)))
    })
}

/// The locked anchor: Σ principal of deposits held on the window's first day —
/// `start_date` absent or before the first month's 1st, `end_date` on or after
/// it. `end_date >= first_month` keeps a deposit that matured earlier in the
/// month in the anchor, so `deposit_finish` removes it exactly once.
pub fn forecast_locked_anchor(
    deposits: &[SuggestionDeposit],
    first_month: chrono::NaiveDate,
) -> f64 {
    unsigned_zero(
        deposits
            .iter()
            .filter(|deposit| {
                deposit.start_date.is_none_or(|d| d < first_month)
                    && deposit.end_date >= first_month
            })
            .map(|deposit| deposit.principal)
            .sum(),
    )
}

/// `sum()` of an empty iterator is -0.0 — this collapses it to +0.0 so the
/// UI never shows "-0.00".
fn unsigned_zero(value: f64) -> f64 {
    value + 0.0
}

/// A trade's signed 活期 flow: a BUY pays `total` out, a SELL brings it back.
/// Exported so the API's `trade_lines` and the calc sum can't disagree.
pub fn trade_amount(trade: &SuggestionTrade) -> f64 {
    match trade.kind {
        TradeType::Buy => -trade.total,
        TradeType::Sell => trade.total,
    }
}

/// One column's lines bucketed into the seven plan-row cells, in
/// [`ForecastItemKind::ALL`] order. `items`/`placements`/`trades`/`transfers`
/// are the column's own lines (already filtered to its month and sorted);
/// placements route by bank via [`ForecastItemKind::placement_row`], trade
/// and IBKR lines land on the `stock` cell only.
fn forecast_cells(
    column: &ForecastMonthDerived,
    items: &[ForecastItem],
    placements: &[ForecastPlacement],
    trades: &[ForecastTrade],
    transfers: &[ForecastIbkrTransfer],
) -> Vec<ForecastCell> {
    ForecastItemKind::ALL
        .iter()
        .map(|&kind| {
            let plan_items: Vec<ForecastItem> = items
                .iter()
                .filter(|item| item.kind == kind)
                .cloned()
                .collect();
            let placements: Vec<ForecastPlacement> = placements
                .iter()
                .filter(|p| {
                    kind.deposit_lag().is_some()
                        && ForecastItemKind::placement_row(p.bank.as_deref()) == kind
                })
                .cloned()
                .collect();
            let (trade_lines, ibkr_lines) = if kind == ForecastItemKind::Stock {
                (trades.to_vec(), transfers.to_vec())
            } else {
                (Vec::new(), Vec::new())
            };
            let figure = match kind {
                ForecastItemKind::Bill => column.bill,
                ForecastItemKind::Interest => Some(column.interest),
                _ if plan_items.is_empty()
                    && placements.is_empty()
                    && trade_lines.is_empty()
                    && ibkr_lines.is_empty() =>
                {
                    None
                }
                _ => Some(unsigned_zero(
                    plan_items.iter().map(|item| item.amount).sum::<f64>()
                        + placements.iter().map(|p| -p.principal).sum::<f64>()
                        + trade_lines.iter().map(|t| t.amount).sum::<f64>()
                        + ibkr_lines.iter().map(|t| t.amount).sum::<f64>(),
                )),
            };
            ForecastCell {
                kind,
                figure,
                plan_items,
                placements,
                trade_lines,
                ibkr_lines,
            }
        })
        .collect()
}

/// The seven-month rolling 預測 grid. Every figure derives from the inputs;
/// nothing is stored except the items themselves. Each column's events are
/// grouped once, and that grouping feeds the chained amounts, the cell's
/// lines and the cell figure alike.
#[expect(
    clippy::too_many_lines,
    reason = "the column builder is one chained pass over the window; splitting it fragments the chain"
)]
pub fn forecast_grid(input: &ForecastInput<'_>) -> Vec<ForecastMonth> {
    let window: Vec<chrono::NaiveDate> = (0..FORECAST_MONTHS)
        .map(|offset| {
            input
                .first_month
                .checked_add_months(chrono::Months::new(offset))
                .expect("forecast month overflow")
        })
        .collect();
    let in_window = |month: chrono::NaiveDate| {
        month >= window[0] && month <= *window.last().expect("window is non-empty")
    };

    let mut months = Vec::with_capacity(window.len());
    let mut cash = input.start;
    let mut locked = Some(input.locked_base);
    for month in &window {
        // The column's plan items, in input order — both the cell lines and
        // the per-kind sums below read them.
        let mut plan_items: Vec<ForecastItem> = Vec::new();
        let mut interest_items = 0.0;
        let mut bill_items = 0.0;
        let mut plans = 0.0;
        let mut deposit_plans = 0.0;
        let mut deposit_return = 0.0;
        for item in input.items {
            if item.month == *month {
                plan_items.push(item.item.clone());
                match item.item.kind {
                    ForecastItemKind::Interest => interest_items += item.item.amount,
                    ForecastItemKind::Bill => bill_items += item.item.amount,
                    ForecastItemKind::HsDeposit | ForecastItemKind::ScDeposit => {
                        deposit_plans += item.item.amount;
                    }
                    ForecastItemKind::Tax | ForecastItemKind::Stock | ForecastItemKind::Other => {
                        plans += item.item.amount;
                    }
                }
            }
            // Deposits placed inside the window return at their effective
            // month.
            if item.item.kind.deposit_lag().is_some()
                && in_window(item.month)
                && item_return_month(item) == Some(*month)
            {
                deposit_return += -item.item.amount;
            }
        }
        let deposit_return = unsigned_zero(deposit_return);

        // Sheet row 28: every deposit ending in the month, received or not.
        let finishing: Vec<&SuggestionDeposit> = input
            .events
            .deposits
            .iter()
            .filter(|deposit| in_month(deposit.end_date, *month))
            .collect();
        let deposit_finish: f64 = unsigned_zero(finishing.iter().map(|d| d.principal).sum());

        // A real deposit placed in the month moves principal out of 活期 into
        // lockup — the same flow a hs_deposit/sc_deposit plan would model.
        let starting: Vec<&SuggestionDeposit> = input
            .events
            .deposits
            .iter()
            .filter(|deposit| deposit.start_date.is_some_and(|d| in_month(d, *month)))
            .collect();
        let deposit_start: f64 = unsigned_zero(starting.iter().map(|d| d.principal).sum());
        let placements: Vec<ForecastPlacement> = starting
            .iter()
            .map(|deposit| ForecastPlacement {
                deposit_id: deposit.id,
                label: deposit.label.clone(),
                bank: deposit.bank.clone(),
                principal: deposit.principal,
                start_date: deposit.start_date.expect("filtered to Some").to_string(),
            })
            .collect();

        // Sheet row 31: deposit interest ending + dividends + coupons at their
        // known (received or expected) figures, plus `interest` items.
        let receipts: f64 = finishing.iter().map(|d| d.interest).sum::<f64>()
            + input
                .events
                .dividends
                .iter()
                .chain(input.events.coupons.iter())
                .filter(|receipt| in_month(receipt.pay_date, *month))
                .filter_map(|receipt| receipt.amount)
                .sum::<f64>();
        let interest = receipts + interest_items;

        let (bill, bill_from_default) = if plan_items
            .iter()
            .any(|item| item.kind == ForecastItemKind::Bill)
        {
            (Some(bill_items), false)
        } else if BILL_QUARTER_MONTHS.contains(&month.month()) {
            (Some(-input.bill_amount), true)
        } else {
            (None, false)
        };

        // A real HK trade moves 活期 in its month — the 股票 row's real side;
        // stock plan items are never suppressed against it.
        let trades: Vec<&SuggestionTrade> = input
            .trades
            .iter()
            .filter(|trade| in_month(trade.date, *month))
            .collect();
        let trade_flows: f64 = unsigned_zero(trades.iter().map(|t| trade_amount(t)).sum());
        let mut trade_lines: Vec<ForecastTrade> = trades
            .iter()
            .map(|trade| ForecastTrade {
                trade_id: trade.id,
                code: trade.code.clone(),
                trade_type: trade.kind,
                trade_date: trade.date.to_string(),
                amount: trade_amount(trade),
            })
            .collect();
        trade_lines.sort_by(|a, b| {
            a.trade_date
                .cmp(&b.trade_date)
                .then(a.trade_id.cmp(&b.trade_id))
        });

        // A recorded IBKR transfer moved 活期 the same way — it sits in the
        // 股票 row beside the trade lines (not in `locked`: the money stayed
        // semi-liquid, it just changed accounts).
        let transfers: Vec<&SuggestionIbkrTransfer> = input
            .ibkr_transfers
            .iter()
            .filter(|transfer| in_month(transfer.date, *month))
            .collect();
        let transfer_flows: f64 = unsigned_zero(transfers.iter().map(|t| -t.amount).sum());
        let mut ibkr_lines: Vec<ForecastIbkrTransfer> = transfers
            .iter()
            .map(|transfer| ForecastIbkrTransfer {
                transfer_id: transfer.id,
                transfer_date: transfer.date.to_string(),
                amount: -transfer.amount,
            })
            .collect();
        ibkr_lines.sort_by(|a, b| {
            a.transfer_date
                .cmp(&b.transfer_date)
                .then(a.transfer_id.cmp(&b.transfer_id))
        });

        // This column's start is the chained cash before its own flows.
        let start = cash;
        cash = start.map(|start| {
            start
                + input.salary.unwrap_or(0.0)
                + input.spend.unwrap_or(0.0)
                + deposit_finish
                + interest
                + bill.unwrap_or(0.0)
                + plans
                + deposit_plans
                - deposit_start
                + deposit_return
                + trade_flows
                + transfer_flows
        });
        locked = locked
            .map(|locked| locked - deposit_finish - deposit_plans + deposit_start - deposit_return);
        let semi_liquid = cash.and_then(|cash| locked.map(|locked| cash + locked));
        let column = ForecastMonthDerived {
            month: *month,
            start,
            deposit_finish,
            interest,
            bill,
            bill_from_default,
            plans,
            deposit_plans,
            deposit_start,
            deposit_return,
            trade_flows,
            transfer_flows,
            cash,
            locked,
            semi_liquid,
            ref_check: semi_liquid
                .map(|semi| semi - input.semi_liquid_target * input.liquid_assets),
        };
        let month_string = month.to_string();
        months.push(ForecastMonth {
            month: month_string.clone(),
            start: column.start,
            salary: input.salary,
            spend: input.spend,
            deposit_finish: column.deposit_finish,
            interest: column.interest,
            interest_components: interest_components(&month_string, input.events),
            bill: column.bill,
            bill_from_default: column.bill_from_default,
            cells: forecast_cells(&column, &plan_items, &placements, &trade_lines, &ibkr_lines),
            deposit_return: column.deposit_return,
            cash: column.cash,
            locked: column.locked,
            semi_liquid: column.semi_liquid,
            ref_check: column.ref_check,
        });
    }
    months
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc::test_helpers::*;
    use crate::calc::{SuggestionReceipt, approx_eq};

    fn forecast_input<'a>(
        events: &'a InterestEvents,
        items: &'a [ForecastItemFacts<'a>],
    ) -> ForecastInput<'a> {
        ForecastInput {
            first_month: ym("2026-09-01"),
            start: Some(23_746.72),
            salary: Some(52_700.0),
            spend: Some(-8_500.0),
            liquid_assets: 1_200_000.0,
            semi_liquid_target: 0.25,
            locked_base: 445_000.0,
            bill_amount: 2_158.0,
            events,
            items,
            trades: &[],
            ibkr_transfers: &[],
        }
    }

    fn stored(
        month: &str,
        id: i64,
        kind: ForecastItemKind,
        amount: f64,
        return_month: Option<&str>,
    ) -> ForecastItem {
        ForecastItem {
            id,
            month: month.to_string(),
            kind,
            amount,
            return_month: return_month.map(str::to_string),
            note: None,
            sort_order: id,
            created_at: "2026-01-01T00:00:00+08:00".to_string(),
        }
    }

    fn plan(
        month: &str,
        kind: ForecastItemKind,
        amount: f64,
        return_month: Option<&str>,
    ) -> ForecastItem {
        stored(month, 0, kind, amount, return_month)
    }

    fn facts_of(items: &[ForecastItem]) -> Vec<ForecastItemFacts<'_>> {
        items
            .iter()
            .map(|item| ForecastItemFacts {
                item,
                month: ym(&item.month),
                return_month: item.return_month.as_deref().map(ym),
            })
            .collect()
    }

    fn grid_for(events: &InterestEvents, items: &[ForecastItem]) -> Vec<ForecastMonth> {
        let facts = facts_of(items);
        forecast_grid(&forecast_input(events, &facts))
    }

    fn hk_trade(date: &str, kind: TradeType, total: f64) -> SuggestionTrade {
        SuggestionTrade {
            id: 1,
            date: day(date),
            kind,
            total,
            code: "匯豐".to_string(),
        }
    }

    fn dep_event(month_end: &str, principal: f64, interest: f64) -> SuggestionDeposit {
        SuggestionDeposit {
            id: 1,
            start_date: None,
            end_date: day(month_end),
            principal,
            interest,
            label: None,
            received: false,
            bank: None,
        }
    }

    #[test]
    fn forecast_anchors_on_start_cash_and_chains() {
        let events = InterestEvents::default();
        let months = forecast_grid(&forecast_input(&events, &[]));
        assert_eq!(
            months.len(),
            usize::try_from(FORECAST_MONTHS).expect("FORECAST_MONTHS fits usize")
        );
        assert_eq!(months[0].month, "2026-09-01");
        assert_eq!(months[6].month, "2027-03-01");

        assert_eq!(months[0].start, Some(23_746.72));
        // Sep cash = 23746.72 + 52700 − 8500 (+ Oct is a bill quarter? no — Oct
        // bills, not Sep; Sep has no bill) — wait: Oct IS a bill month.
        assert!(approx_eq(months[0].cash.unwrap(), 67_946.72));
        assert_eq!(months[1].start, months[0].cash);
        // Oct: start − 8500 + 52700 − 2158 (quarter bill).
        assert!(approx_eq(
            months[1].cash.unwrap(),
            67_946.72 + 52_700.0 - 8_500.0 - 2_158.0
        ));
    }

    #[test]
    fn forecast_start_falls_back_to_live_cash() {
        let events = InterestEvents::default();
        let mut input = forecast_input(&events, &[]);
        input.start = Some(32_934.62); // live cash_sum when start_cash unset
        let months = forecast_grid(&input);
        assert_eq!(months[0].start, Some(32_934.62));
    }

    #[test]
    fn forecast_deposit_finish_and_interest_count_the_end_month() {
        let events = InterestEvents {
            deposits: vec![dep_event("2026-10-20", 110_000.0, 3_025.0)],
            ..Default::default()
        };
        let months = grid_for(&events, &[]);
        let oct = &months[1];
        assert!(approx_eq(oct.deposit_finish, 110_000.0));
        assert!(approx_eq(oct.interest, 3_025.0));
        // Cash gains the return; locked drops by the same principal.
        assert!(approx_eq(
            oct.cash.unwrap() - oct.start.unwrap(),
            52_700.0 - 8_500.0 - 2_158.0 + 110_000.0 + 3_025.0
        ));
        assert!(approx_eq(oct.locked.unwrap(), 445_000.0 - 110_000.0));
    }

    #[test]
    fn forecast_interest_counts_pending_dividend_and_coupon() {
        let events = InterestEvents {
            dividends: vec![SuggestionReceipt {
                id: 1,
                pay_date: day("2026-11-10"),
                amount: Some(500.0),
                label: "中銀".to_string(),
                received: false,
            }],
            coupons: vec![SuggestionReceipt {
                id: 2,
                pay_date: day("2026-11-20"),
                amount: Some(1_234.5),
                label: "iBond".to_string(),
                received: false,
            }],
            ..Default::default()
        };
        let items = vec![plan("2026-11-01", ForecastItemKind::Interest, 88.0, None)];
        let months = grid_for(&events, &items);
        assert!(approx_eq(months[2].interest, 500.0 + 1_234.5 + 88.0));
        // Unknown amounts (待定) are skipped.
        let events = InterestEvents {
            coupons: vec![SuggestionReceipt {
                id: 3,
                pay_date: day("2026-11-20"),
                amount: None,
                label: "iBond".to_string(),
                received: false,
            }],
            ..Default::default()
        };
        let months = grid_for(&events, &[]);
        assert!(approx_eq(months[2].interest, 0.0));
    }

    #[test]
    fn forecast_bill_items_override_the_quarterly_default() {
        let events = InterestEvents::default();
        // Oct is a quarter month: default −2158.
        let months = grid_for(&events, &[]);
        assert_eq!(months[1].bill, Some(-2_158.0));
        assert_eq!(months[0].bill, None);
        // A bill item replaces (not stacks on) the default.
        let items = vec![plan("2026-10-01", ForecastItemKind::Bill, -2_260.5, None)];
        let months = grid_for(&events, &items);
        assert_eq!(months[1].bill, Some(-2_260.5));
        // A bill item on a non-quarter month is a plain line.
        let items = vec![plan("2026-11-01", ForecastItemKind::Bill, -500.0, None)];
        let months = grid_for(&events, &items);
        assert_eq!(months[2].bill, Some(-500.0));
    }

    /// `bill_from_default` is `true` only when `bill` is the quarter-month
    /// default — stored bill items or an absent bill both leave it `false`.
    #[test]
    fn bill_from_default_marks_the_quarter_default_only() {
        let events = InterestEvents::default();
        // Oct 2026 is a quarter month without items: default −2158.
        let months = grid_for(&events, &[]);
        assert_eq!(months[1].bill, Some(-2_158.0));
        assert!(months[1].bill_from_default);
        // Sep 2026 is not a quarter month: no bill, no default.
        assert_eq!(months[0].bill, None);
        assert!(!months[0].bill_from_default);

        // Stored bill items in a quarter month produce `bill` — not default.
        let items = vec![plan("2026-10-01", ForecastItemKind::Bill, -2_260.5, None)];
        let months = grid_for(&events, &items);
        assert_eq!(months[1].bill, Some(-2_260.5));
        assert!(!months[1].bill_from_default);

        // A stored bill item on a non-quarter month is `bill` but not default.
        let items = vec![plan("2026-11-01", ForecastItemKind::Bill, -500.0, None)];
        let months = grid_for(&events, &items);
        assert_eq!(months[2].bill, Some(-500.0));
        assert!(!months[2].bill_from_default);
    }

    #[test]
    fn forecast_return_lags_and_locked_chain() {
        let events = InterestEvents::default();
        let items = vec![
            plan("2026-10-01", ForecastItemKind::ScDeposit, -180_000.0, None),
            plan("2026-09-01", ForecastItemKind::HsDeposit, -50_000.0, None),
        ];
        let months = grid_for(&events, &items);

        // Sep: −50000 out, locked +50000.
        assert!(approx_eq(
            cell(&months[0].cells, ForecastItemKind::HsDeposit)
                .figure
                .unwrap(),
            -50_000.0
        ));
        assert!(approx_eq(months[0].locked.unwrap(), 445_000.0 + 50_000.0));
        // Oct: −180000 out.
        assert!(approx_eq(
            cell(&months[1].cells, ForecastItemKind::ScDeposit)
                .figure
                .unwrap(),
            -180_000.0
        ));
        // Dec: the HS plan returns (+3) — +50000 cash, locked −50000.
        assert!(approx_eq(months[3].deposit_return, 50_000.0));
        // Feb 2027: the SC plan returns (+4 months from Oct).
        assert!(approx_eq(months[5].deposit_return, 180_000.0));
        assert!(approx_eq(
            months[5].locked.unwrap(),
            445_000.0 + 50_000.0 + 180_000.0 - 50_000.0 - 180_000.0
        ));
    }

    #[test]
    fn forecast_return_month_override_wins() {
        let events = InterestEvents::default();
        let items = vec![plan(
            "2026-09-01",
            ForecastItemKind::HsDeposit,
            -50_000.0,
            Some("2027-02-01"),
        )];
        let months = grid_for(&events, &items);
        assert_eq!(months[3].deposit_return, 0.0); // Dec: no default return
        assert!(approx_eq(months[5].deposit_return, 50_000.0)); // Feb 2027
    }

    #[test]
    fn forecast_pre_window_plan_fires_nothing() {
        let events = InterestEvents::default();
        // A plan left behind in Aug (before the Sep window) is stale: no
        // placement, no return — matching the shifted-out sheet cell.
        let items = vec![plan(
            "2026-08-01",
            ForecastItemKind::ScDeposit,
            -60_000.0,
            None,
        )];
        let months = grid_for(&events, &items);
        for month in &months {
            for kind in [ForecastItemKind::HsDeposit, ForecastItemKind::ScDeposit] {
                assert_eq!(cell(&month.cells, kind).figure, None);
            }
        }
        assert!(months.iter().all(|m| m.deposit_return == 0.0));
    }

    #[test]
    fn forecast_empty_cells_stay_positive_zero() {
        let events = InterestEvents::default();
        let months = grid_for(&events, &[]);
        for m in &months {
            assert!(
                m.deposit_finish.is_sign_positive() && m.deposit_return.is_sign_positive(),
                "{} finish={} return={}",
                m.month,
                m.deposit_finish,
                m.deposit_return
            );
            // An empty stock cell lists nothing and shows no figure.
            assert_eq!(cell(&m.cells, ForecastItemKind::Stock).figure, None);
        }
    }

    #[test]
    fn forecast_buy_lowers_cash_in_its_month() {
        let events = InterestEvents::default();
        let trades = vec![hk_trade("2026-10-27", TradeType::Buy, 54_063.17)];
        let base = grid_for(&events, &[]);
        let mut input = forecast_input(&events, &[]);
        input.trades = &trades;
        let months = forecast_grid(&input);
        let stock = cell(&months[1].cells, ForecastItemKind::Stock);
        assert!(approx_eq(stock.figure.unwrap(), -54_063.17));
        assert!(approx_eq(stock.trade_lines[0].amount, -54_063.17));
        assert!(approx_eq(
            months[1].cash.unwrap(),
            base[1].cash.unwrap() - 54_063.17
        ));
        // Earlier months are unaffected; later months chain the lower figure.
        assert!(approx_eq(months[0].cash.unwrap(), base[0].cash.unwrap()));
        assert!(approx_eq(
            months[2].cash.unwrap(),
            base[2].cash.unwrap() - 54_063.17
        ));
    }

    #[test]
    fn forecast_sell_raises_cash_in_its_month() {
        let events = InterestEvents::default();
        let trades = vec![hk_trade("2026-11-05", TradeType::Sell, 12_000.0)];
        let base = grid_for(&events, &[]);
        let mut input = forecast_input(&events, &[]);
        input.trades = &trades;
        let months = forecast_grid(&input);
        let stock = cell(&months[2].cells, ForecastItemKind::Stock);
        assert!(approx_eq(stock.figure.unwrap(), 12_000.0));
        assert!(approx_eq(
            months[2].cash.unwrap(),
            base[2].cash.unwrap() + 12_000.0
        ));
    }

    #[test]
    fn forecast_pre_window_trade_fires_nothing() {
        let events = InterestEvents::default();
        // A trade dated before the Sep window has no month's trade_flows.
        let trades = vec![hk_trade("2026-08-15", TradeType::Buy, 10_000.0)];
        let base = grid_for(&events, &[]);
        let mut input = forecast_input(&events, &[]);
        input.trades = &trades;
        let months = forecast_grid(&input);
        for (month, before) in months.iter().zip(&base) {
            assert!(
                cell(&month.cells, ForecastItemKind::Stock)
                    .trade_lines
                    .is_empty()
            );
            assert_eq!(month.cash, before.cash);
        }
    }

    #[test]
    fn forecast_stock_plan_and_trade_both_count() {
        let events = InterestEvents::default();
        // A −50000 stock plan and the real BUY it anticipated both count —
        // plans are never suppressed; the user trims the plan by hand.
        let items = vec![plan("2026-10-01", ForecastItemKind::Stock, -50_000.0, None)];
        let trades = vec![hk_trade("2026-10-27", TradeType::Buy, 54_063.17)];
        let base = grid_for(&events, &[]);
        let facts = facts_of(&items);
        let mut input = forecast_input(&events, &facts);
        input.trades = &trades;
        let months = forecast_grid(&input);
        let stock = cell(&months[1].cells, ForecastItemKind::Stock);
        assert!(approx_eq(stock.plan_items[0].amount, -50_000.0));
        assert!(approx_eq(stock.trade_lines[0].amount, -54_063.17));
        assert!(approx_eq(stock.figure.unwrap(), -104_063.17));
        assert!(approx_eq(
            months[1].cash.unwrap() - base[1].cash.unwrap(),
            -104_063.17
        ));
    }

    /// An in-window transfer lowers `cash` in its month and every later
    /// column, leaves `locked` alone, and never suppresses the month's
    /// `stock` plan items.
    #[test]
    fn forecast_ibkr_transfer_lowers_cash_not_locked() {
        let events = InterestEvents::default();
        let transfers = vec![SuggestionIbkrTransfer {
            id: 1,
            date: day("2026-10-05"),
            amount: 50_000.0,
        }];
        let items = vec![plan("2026-10-01", ForecastItemKind::Stock, -60_000.0, None)];
        let base = grid_for(&events, &items);
        let facts = facts_of(&items);
        let mut input = forecast_input(&events, &facts);
        input.ibkr_transfers = &transfers;
        let months = forecast_grid(&input);
        let stock = cell(&months[1].cells, ForecastItemKind::Stock);
        assert!(approx_eq(stock.ibkr_lines[0].amount, -50_000.0));
        assert!(approx_eq(stock.plan_items[0].amount, -60_000.0));
        assert!(approx_eq(stock.figure.unwrap(), -110_000.0));
        assert!(approx_eq(months[0].cash.unwrap(), base[0].cash.unwrap()));
        for (with, without) in months.iter().zip(base.iter()).skip(1) {
            assert!(approx_eq(
                with.cash.unwrap(),
                without.cash.unwrap() - 50_000.0
            ));
            assert_eq!(with.locked, without.locked);
        }
    }

    /// A transfer dated before the window fires nothing anywhere.
    #[test]
    fn forecast_pre_window_ibkr_transfer_fires_nothing() {
        let events = InterestEvents::default();
        let transfers = vec![SuggestionIbkrTransfer {
            id: 1,
            date: day("2026-08-15"),
            amount: 90_000.0,
        }];
        let base = grid_for(&events, &[]);
        let mut input = forecast_input(&events, &[]);
        input.ibkr_transfers = &transfers;
        let months = forecast_grid(&input);
        for (month, before) in months.iter().zip(&base) {
            assert!(
                cell(&month.cells, ForecastItemKind::Stock)
                    .ibkr_lines
                    .is_empty()
            );
            assert_eq!(month.cash, before.cash);
        }
    }

    #[test]
    fn forecast_ref_check_diffs_against_quarter_liquid() {
        let events = InterestEvents::default();
        let months = grid_for(&events, &[]);
        let semi = months[0].cash.unwrap() + months[0].locked.unwrap();
        assert_eq!(months[0].semi_liquid, Some(semi));
        assert!(approx_eq(
            months[0].ref_check.unwrap(),
            semi - 1_200_000.0 / 4.0
        ));
    }

    #[test]
    fn forecast_ref_check_uses_the_configured_ratio() {
        let events = InterestEvents::default();
        let mut input = forecast_input(&events, &[]);
        input.semi_liquid_target = 0.3;
        let months = forecast_grid(&input);
        let semi = months[0].semi_liquid.unwrap();
        assert!(approx_eq(
            months[0].ref_check.unwrap(),
            semi - 0.3 * 1_200_000.0
        ));
    }

    #[test]
    fn forecast_locked_anchor_counts_month_start_holdings() {
        let first = ym("2026-09-01");
        // NULL start and starts before the 1st count; an end inside the
        // month stays in (deposit_finish removes it exactly once).
        let held = vec![
            SuggestionDeposit {
                start_date: None,
                ..dep_event("2026-11-20", 80_000.0, 0.0)
            },
            SuggestionDeposit {
                start_date: Some(day("2026-08-31")),
                ..dep_event("2027-01-05", 80_000.0, 0.0)
            },
            SuggestionDeposit {
                start_date: Some(day("2026-06-01")),
                ..dep_event("2026-09-05", 10_000.0, 0.0)
            },
        ];
        assert!(approx_eq(forecast_locked_anchor(&held, first), 170_000.0));
        // A start on/after the 1st and an end before it stay out.
        let out = vec![
            SuggestionDeposit {
                start_date: Some(day("2026-09-01")),
                ..dep_event("2027-01-05", 5_000.0, 0.0)
            },
            SuggestionDeposit {
                start_date: Some(day("2026-09-30")),
                ..dep_event("2027-01-05", 55_000.0, 0.0)
            },
            SuggestionDeposit {
                start_date: Some(day("2026-08-01")),
                ..dep_event("2026-08-31", 7_000.0, 0.0)
            },
        ];
        assert_eq!(forecast_locked_anchor(&out, first), 0.0);
    }

    #[test]
    fn forecast_locked_anchor_matches_the_spec_scenario() {
        let first = ym("2026-09-01");
        let deposits = vec![
            SuggestionDeposit {
                start_date: Some(day("2026-07-01")),
                ..dep_event("2026-11-03", 140_000.0, 0.0)
            },
            SuggestionDeposit {
                start_date: None,
                ..dep_event("2026-11-20", 80_000.0, 0.0)
            },
            SuggestionDeposit {
                start_date: Some(day("2026-08-31")),
                ..dep_event("2027-01-05", 80_000.0, 0.0)
            },
            SuggestionDeposit {
                start_date: Some(day("2026-09-30")),
                ..dep_event("2027-01-05", 55_000.0, 0.0)
            },
        ];
        assert!(approx_eq(
            forecast_locked_anchor(&deposits, first),
            300_000.0
        ));
        // The in-window start enters through its placement month instead.
        let events = InterestEvents {
            deposits,
            ..Default::default()
        };
        let mut input = forecast_input(&events, &[]);
        input.locked_base = 300_000.0;
        let months = forecast_grid(&input);
        assert!(approx_eq(months[0].locked.unwrap(), 355_000.0));
    }

    #[test]
    fn forecast_deposit_start_places_principal_in_the_month() {
        let events = InterestEvents {
            deposits: vec![SuggestionDeposit {
                start_date: Some(day("2026-09-30")),
                ..dep_event("2027-01-05", 55_000.0, 0.0)
            }],
            ..Default::default()
        };
        let base = grid_for(&InterestEvents::default(), &[]);
        let months = grid_for(&events, &[]);
        // Sep 活期 drops by the principal, 定期+SC gains it.
        assert!(approx_eq(
            months[0].cash.unwrap(),
            base[0].cash.unwrap() - 55_000.0
        ));
        assert!(approx_eq(months[0].locked.unwrap(), 445_000.0 + 55_000.0));
        // Jan 2027: the principal comes back as 定期 finish.
        assert!(approx_eq(months[4].deposit_finish, 55_000.0));
    }

    #[test]
    fn forecast_conversion_leaves_the_grid_totals() {
        let events = InterestEvents::default();
        // A: the sc_deposit plan with its return override.
        let items = vec![plan(
            "2026-09-01",
            ForecastItemKind::ScDeposit,
            -55_000.0,
            Some("2027-01-01"),
        )];
        let planned = grid_for(&events, &items);
        // B: the converted deposit — same flows, so every column matches.
        let dep_events = InterestEvents {
            deposits: vec![SuggestionDeposit {
                start_date: Some(day("2026-09-30")),
                ..dep_event("2027-01-05", 55_000.0, 0.0)
            }],
            ..Default::default()
        };
        let converted = grid_for(&dep_events, &[]);
        for (plan_col, dep_col) in planned.iter().zip(&converted) {
            assert!(approx_eq(plan_col.cash.unwrap(), dep_col.cash.unwrap()));
            assert!(approx_eq(plan_col.locked.unwrap(), dep_col.locked.unwrap()));
            assert!(approx_eq(
                plan_col.semi_liquid.unwrap(),
                dep_col.semi_liquid.unwrap()
            ));
            assert!(approx_eq(
                plan_col.ref_check.unwrap(),
                dep_col.ref_check.unwrap()
            ));
        }
    }

    // --- Money Master (Overview!J29:N35) ---

    // --- cells ---

    fn placement_dep(id: i64, bank: Option<&str>, principal: f64) -> SuggestionDeposit {
        SuggestionDeposit {
            id,
            start_date: Some(day("2026-10-12")),
            bank: bank.map(str::to_string),
            ..dep_event("2027-06-05", principal, 0.0)
        }
    }

    fn cell(cells: &[ForecastCell], kind: ForecastItemKind) -> &ForecastCell {
        cells.iter().find(|cell| cell.kind == kind).expect("cell")
    }

    #[test]
    fn cells_are_seven_in_sheet_order_and_empty_without_lines() {
        let events = InterestEvents::default();
        let months = grid_for(&events, &[]);
        let cells = &months[0].cells;
        let kinds: Vec<ForecastItemKind> = cells.iter().map(|cell| cell.kind).collect();
        assert_eq!(kinds, ForecastItemKind::ALL.to_vec());
        for cell in cells {
            assert!(cell.plan_items.is_empty());
            assert!(cell.placements.is_empty());
            assert!(cell.trade_lines.is_empty());
            assert!(cell.ibkr_lines.is_empty());
        }
        assert_eq!(cell(cells, ForecastItemKind::Tax).figure, None);
        assert_eq!(cell(cells, ForecastItemKind::Other).figure, None);
    }

    #[test]
    fn cells_bucket_items_by_kind() {
        let events = InterestEvents::default();
        let items = [
            stored("2026-10-01", 1, ForecastItemKind::Tax, -3_000.0, None),
            stored(
                "2026-10-01",
                2,
                ForecastItemKind::HsDeposit,
                -70_000.0,
                None,
            ),
        ];
        let months = grid_for(&events, &items);
        let cells = &months[1].cells;
        let tax = cell(cells, ForecastItemKind::Tax);
        assert_eq!(tax.plan_items.len(), 1);
        assert_eq!(tax.figure, Some(-3_000.0));
        let hs = cell(cells, ForecastItemKind::HsDeposit);
        assert_eq!(hs.plan_items[0].id, 2);
        assert_eq!(hs.figure, Some(-70_000.0));
    }

    #[test]
    fn cells_route_placements_by_bank() {
        let events = InterestEvents {
            deposits: vec![
                placement_dep(1, Some("HS"), 130_000.0),
                placement_dep(2, Some("SC"), 55_000.0),
                placement_dep(3, None, 20_000.0),
            ],
            ..Default::default()
        };
        let months = grid_for(&events, &[]);
        let cells = &months[1].cells;
        let hs = cell(cells, ForecastItemKind::HsDeposit);
        assert_eq!(
            hs.placements
                .iter()
                .map(|p| p.deposit_id)
                .collect::<Vec<_>>(),
            vec![1]
        );
        assert_eq!(hs.figure, Some(-130_000.0));
        let sc = cell(cells, ForecastItemKind::ScDeposit);
        assert_eq!(
            sc.placements
                .iter()
                .map(|p| p.deposit_id)
                .collect::<Vec<_>>(),
            vec![2, 3]
        );
        assert_eq!(sc.figure, Some(-75_000.0));
        assert!(cell(cells, ForecastItemKind::Stock).placements.is_empty());
    }

    #[test]
    fn bill_and_interest_cells_mirror_their_rows() {
        let events = InterestEvents::default();
        let months = grid_for(&events, &[]);
        let cells = &months[1].cells;
        let bill = cell(cells, ForecastItemKind::Bill);
        assert_eq!(bill.figure, Some(-2_158.0));
        assert!(bill.plan_items.is_empty());
        assert_eq!(cell(cells, ForecastItemKind::Interest).figure, Some(0.0));

        // A 1423 coupon in Sep (a non-quarter month): interest mirrors the
        // row, bill shows nothing.
        let events = InterestEvents {
            coupons: vec![SuggestionReceipt {
                id: 1,
                pay_date: day("2026-09-20"),
                amount: Some(1_423.0),
                label: "iBond".to_string(),
                received: false,
            }],
            ..Default::default()
        };
        let months = grid_for(&events, &[]);
        let cells = &months[0].cells;
        assert_eq!(cell(cells, ForecastItemKind::Bill).figure, None);
        assert_eq!(
            cell(cells, ForecastItemKind::Interest).figure,
            Some(1_423.0)
        );
    }

    #[test]
    fn stock_cell_sums_plans_trades_and_transfers() {
        let events = InterestEvents::default();
        let items = [stored(
            "2026-10-01",
            1,
            ForecastItemKind::Stock,
            -50_000.0,
            None,
        )];
        let trades = [SuggestionTrade {
            id: 7,
            date: day("2026-10-27"),
            kind: TradeType::Buy,
            total: 54_063.17,
            code: "匯豐".to_string(),
        }];
        let transfers = [SuggestionIbkrTransfer {
            id: 3,
            date: day("2026-10-03"),
            amount: 50_000.0,
        }];
        let facts = facts_of(&items);
        let mut input = forecast_input(&events, &facts);
        input.trades = &trades;
        input.ibkr_transfers = &transfers;
        let months = forecast_grid(&input);
        let cells = &months[1].cells;
        let stock = cell(cells, ForecastItemKind::Stock);
        assert_eq!(stock.trade_lines.len(), 1);
        assert_eq!(stock.ibkr_lines.len(), 1);
        assert!(approx_eq(stock.figure.unwrap(), -154_063.17));
        for other in cells.iter().filter(|c| c.kind != ForecastItemKind::Stock) {
            assert!(other.trade_lines.is_empty());
            assert!(other.ibkr_lines.is_empty());
        }

        let mut input = forecast_input(&events, &[]);
        input.ibkr_transfers = &transfers;
        let months = forecast_grid(&input);
        assert_eq!(
            cell(&months[1].cells, ForecastItemKind::Stock).figure,
            Some(-50_000.0)
        );
    }

    /// Every cell's figure is the sum of its own lines, and each column's
    /// cash delta reconciles with those figures — the lines the grid shows
    /// and the amounts it chains can never drift.
    #[test]
    fn forecast_grid_reconciles() {
        // One plan item of every kind, spread over Sep and Oct.
        let items = vec![
            plan("2026-09-01", ForecastItemKind::HsDeposit, -50_000.0, None),
            plan("2026-09-01", ForecastItemKind::Tax, -3_000.0, None),
            plan("2026-09-01", ForecastItemKind::Interest, 88.0, None),
            plan("2026-10-01", ForecastItemKind::ScDeposit, -180_000.0, None),
            plan("2026-10-01", ForecastItemKind::Stock, -50_000.0, None),
            plan("2026-10-01", ForecastItemKind::Bill, -2_260.5, None),
            plan("2026-10-01", ForecastItemKind::Other, -1_200.0, None),
        ];
        // An HS and an SC placement, one per column.
        let events = InterestEvents {
            deposits: vec![
                SuggestionDeposit {
                    id: 1,
                    bank: Some("HS".to_string()),
                    start_date: Some(day("2026-09-12")),
                    ..dep_event("2027-09-05", 130_000.0, 0.0)
                },
                SuggestionDeposit {
                    id: 2,
                    bank: Some("渣打".to_string()),
                    start_date: Some(day("2026-10-12")),
                    ..dep_event("2027-10-05", 55_000.0, 0.0)
                },
            ],
            ..Default::default()
        };
        let trades = vec![hk_trade("2026-10-27", TradeType::Buy, 54_063.17)];
        let transfers = vec![SuggestionIbkrTransfer {
            id: 1,
            date: day("2026-09-05"),
            amount: 50_000.0,
        }];
        let facts = facts_of(&items);
        let mut input = forecast_input(&events, &facts);
        input.trades = &trades;
        input.ibkr_transfers = &transfers;
        let months = forecast_grid(&input);

        // Sep: 23746.72 + 52700 − 8500 + 88 − 3000 (tax) − 50000 (hs plan)
        //      − 130000 (HS placement) − 50000 (轉入) = −164965.28.
        assert!(approx_eq(months[0].cash.unwrap(), -164_965.28));
        // Oct: −164965.28 + 52700 − 8500 − 2260.5 (bill) − 51200 (stock + other
        //      plans) − 180000 (sc plan) − 55000 (SC placement) − 54063.17
        //      (trade) = −463288.95.
        assert!(approx_eq(months[1].cash.unwrap(), -463_288.95));

        for month in months.iter().take(2) {
            let mut cell_figures = 0.0;
            for cell in &month.cells {
                if matches!(
                    cell.kind,
                    ForecastItemKind::Bill | ForecastItemKind::Interest
                ) {
                    continue;
                }
                let lists_nothing = cell.plan_items.is_empty()
                    && cell.placements.is_empty()
                    && cell.trade_lines.is_empty()
                    && cell.ibkr_lines.is_empty();
                if lists_nothing {
                    assert_eq!(cell.figure, None, "{:?}", cell.kind);
                    continue;
                }
                let lines: f64 = cell.plan_items.iter().map(|item| item.amount).sum::<f64>()
                    + cell
                        .placements
                        .iter()
                        .map(|placement| -placement.principal)
                        .sum::<f64>()
                    + cell.trade_lines.iter().map(|line| line.amount).sum::<f64>()
                    + cell.ibkr_lines.iter().map(|line| line.amount).sum::<f64>();
                assert!(
                    approx_eq(cell.figure.unwrap(), lines),
                    "{:?} figure {:?} != lines {lines}",
                    cell.kind,
                    cell.figure
                );
                cell_figures += cell.figure.unwrap();
            }
            assert!(approx_eq(
                month.cash.unwrap() - month.start.unwrap(),
                month.salary.unwrap_or(0.0)
                    + month.spend.unwrap_or(0.0)
                    + month.deposit_finish
                    + month.interest
                    + month.bill.unwrap_or(0.0)
                    + month.deposit_return
                    + cell_figures
            ));
        }
    }
}
