//! The 評估 rule engine: a fixed catalog of deterministic rules evaluated
//! against figures the page read models already own. Pure derivation — no
//! database, no HTTP types, nothing stored; the service layer maps the
//! composed builders into [`RulesInput`] and this module turns conditions into
//! backend-composed advice lines (see `GLOSSARY.md` and the add-assessment
//! change's delta spec).

use std::collections::BTreeMap;

use chrono::{Datelike, Months, NaiveDate};
use serde::Serialize;
use utoipa::ToSchema;

use super::ToF64;
use crate::models::Market;

/// A single stock at or above this share of its market's active 總市值 fires
/// `stocks.concentration`. Promote to a setting only when tuning proves a
/// need (the `0.25` → `strategy.semi_liquid_target` precedent).
pub const CONCENTRATION_ALERT: f64 = 0.20;

/// The worst 未實現報酬率 at which `stocks.unrealized_worst` fires.
pub const UNREALIZED_WORST: f64 = -0.10;

/// The best 未實現報酬率 at which `stocks.unrealized_best` fires.
pub const UNREALIZED_BEST: f64 = 0.20;

/// `receivables.aia_next_pay` fires while a counted AIA policy's
/// `next_pay_date` is within this many days of today (or past).
pub const AIA_NEXT_PAY_DAYS: i64 = 14;

/// The three 評估 severities, ordered for display: 需行動 first, 留意 second,
/// 正面 last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, ToSchema)]
pub enum Severity {
    #[serde(rename = "需行動")]
    ActionNeeded,
    #[serde(rename = "留意")]
    Watch,
    #[serde(rename = "正面")]
    Positive,
}

/// The five 評估 domains, ordered for display: 流動性 → 應收款 → 股票 →
/// 現金流 → 目標.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, ToSchema)]
pub enum Domain {
    #[serde(rename = "流動性")]
    Liquidity,
    #[serde(rename = "應收款")]
    Receivables,
    #[serde(rename = "股票")]
    Stocks,
    #[serde(rename = "現金流")]
    CashFlow,
    #[serde(rename = "目標")]
    Goals,
}

/// The entity kinds an assessment reference may name on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssessmentRefKind {
    Deposit,
    Bond,
    CashAccount,
    AiaPolicy,
    Stock,
    Coupon,
    Dividend,
}

/// The two receipt rows that can feed `receivables.pending_unknown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReceiptKind {
    Coupon,
    Dividend,
}

impl From<ReceiptKind> for AssessmentRefKind {
    fn from(kind: ReceiptKind) -> Self {
        match kind {
            ReceiptKind::Coupon => Self::Coupon,
            ReceiptKind::Dividend => Self::Dividend,
        }
    }
}

/// One entity a sentence mentions: what it names, its row id where one
/// exists, and the label the sentence shows. Display data only — the app
/// adds no interaction on refs.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct AssessmentRef {
    /// The referenced entity's kind, serialized as its snake-case wire value.
    pub kind: AssessmentRefKind,
    /// The referenced row's id; stocks reference by code instead.
    pub id: Option<i64>,
    /// The label the sentence shows (股票代碼, deposit label, ...).
    pub label: String,
}

/// One rule's advice line: a backend-composed Chinese sentence carrying a
/// stable `rule_key`, its domain and severity, the raw figures the sentence
/// cites, and the entities it names.
#[derive(Debug, Clone, PartialEq, Serialize, ToSchema)]
pub struct Assessment {
    /// A stable string identifying which rule produced this assessment (the
    /// contract future dismissal can attach to).
    pub rule_key: String,
    pub domain: Domain,
    pub severity: Severity,
    /// The composed sentence; money formatted `HK$` + thousands + 2 dp.
    pub text: String,
    /// The named numeric values the sentence cites, keyed by name.
    pub figures: BTreeMap<String, f64>,
    /// The entities the sentence names.
    pub refs: Vec<AssessmentRef>,
}

impl Assessment {
    fn new(
        rule_key: &'static str,
        domain: Domain,
        severity: Severity,
        text: String,
        figures: BTreeMap<String, f64>,
        refs: Vec<AssessmentRef>,
    ) -> Self {
        Self {
            rule_key: rule_key.to_string(),
            domain,
            severity,
            text,
            figures,
            refs,
        }
    }
}

// ---------------------------------------------------------------------------
// Inputs
// ---------------------------------------------------------------------------

/// A `card` cash account's balance: negative means 欠款.
#[derive(Debug, Clone)]
pub struct CardFacts {
    pub id: i64,
    pub label: String,
    pub amount: f64,
}

/// One unreceived deposit or bond: the rule decides 已到期未收 by its date.
#[derive(Debug, Clone)]
pub struct ReceivableFacts {
    pub id: i64,
    /// The display label; `None` for a deposit without a label.
    pub label: Option<String>,
    /// The deposit's end date or the bond's maturity date.
    pub date: NaiveDate,
    /// Deposits blank principals count as 0 — mirrored here.
    pub principal: f64,
}

/// A counted AIA policy (`!excluded && in_account` — the service filters).
#[derive(Debug, Clone)]
pub struct AiaNextPayFacts {
    pub id: i64,
    pub label: String,
    /// Parsed premium-due date, when canonical.
    pub next_pay_date: Option<NaiveDate>,
}

/// A 待定 receipt with no known amount, labelled by its instrument.
#[derive(Debug, Clone)]
pub struct PendingReceiptFacts {
    /// The row id (a bond coupon's or dividend's).
    pub id: i64,
    /// Which receipt row the sentence names.
    pub kind: ReceiptKind,
    /// The sentence label (the bond's label or the stock's 股票代碼).
    pub label: String,
}

/// One active stock's rule-relevant figures within its market.
#[derive(Debug, Clone)]
pub struct StockFacts {
    pub code: String,
    pub is_active: bool,
    pub current_price: Option<f64>,
    pub market_value: Option<f64>,
    pub unrealized_return: Option<f64>,
}

/// One market's stock facts for the 股票 rules.
#[derive(Debug, Clone)]
pub struct MarketStocksFacts {
    pub market: Market,
    pub stocks: Vec<StockFacts>,
    /// The 總覽 totals' excluded codes — stocks left out of market value
    /// totals for want of 現價 (hidden stocks included, the rule filters).
    pub excluded_codes: Vec<String>,
    /// Σ 市值 over active stocks only; hidden stocks never dilute a share.
    pub total_market_value: Option<f64>,
}

/// One 預測 column's 活期 as the grid derives it.
#[derive(Debug, Clone)]
pub struct ForecastCashFacts {
    /// The first of the projected month.
    pub month: NaiveDate,
    pub cash: Option<f64>,
}

/// The Money Master figures `cashflow.money_master_gap` compares.
#[derive(Debug, Clone, Default)]
pub struct MoneyMasterFacts {
    pub coming_save: Option<f64>,
    pub salary: Option<f64>,
}

/// The advice line's name for a goal row: `1st 目標`/`2nd 目標`/`3rd 目標`/
/// `最終目標`. The 總覽 card labels the same four rows more briefly —
/// `1st`/`2nd`/`3rd`/`Final` — so `最終目標` is this advice's own name for the
/// row the card labels `Final`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalName {
    One,
    Two,
    Three,
    Final,
}

impl std::fmt::Display for GoalName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::One => "1st 目標",
            Self::Two => "2nd 目標",
            Self::Three => "3rd 目標",
            Self::Final => "最終目標",
        })
    }
}

/// One goal row's `eta_after_target` facts.
#[derive(Debug, Clone)]
pub struct GoalEtaFacts {
    /// The name the advice sentence uses for this row.
    pub name: GoalName,
    /// The row's derived 預測日期.
    pub eta: Option<NaiveDate>,
    /// The row's stored 目標日期.
    pub target_date: Option<NaiveDate>,
    pub eta_after_target: bool,
}

/// One 投資目標 row as the 總覽 derives it.
#[derive(Debug, Clone)]
pub struct InvestTargetFacts {
    pub year: i32,
    pub invested: Option<f64>,
    pub target: Option<f64>,
    pub remain: Option<f64>,
}

/// Everything the rule catalog reads. Every figure arrives already resolved
/// by the service layer — where a builder leaves a figure absent, it is
/// `None` here and the rule holds its fire (the pages' figure-absence rules).
#[derive(Debug, Clone)]
pub struct RulesInput {
    pub today: NaiveDate,
    // --- 流動性 ---
    /// 總覽 C14: 半流動資金 − `semi_liquid_target` × 流動資產 (the 預測 ref
    /// check's current figure).
    pub ref_check: Option<f64>,
    /// 半流動資金 (B14) as the overview derives it — the sentence's balance.
    pub semi_liquid_total: f64,
    /// The effective `strategy.semi_liquid_target` (0.25 while unset).
    pub semi_liquid_target: f64,
    pub cards: Vec<CardFacts>,
    /// The stored USD→HKD rate; absent while unset.
    pub usd_rate: Option<f64>,
    /// What holds USD money while the rate is unset (e.g. 「美股」, 「AIA」,
    /// 「IBKR USD 現金」).
    pub usd_exposures: Vec<String>,
    // --- 應收款 ---
    pub unreceived_deposits: Vec<ReceivableFacts>,
    pub active_bonds: Vec<ReceivableFacts>,
    pub aia_next_pay: Vec<AiaNextPayFacts>,
    pub pending_receipts: Vec<PendingReceiptFacts>,
    // --- 股票 ---
    pub markets: Vec<MarketStocksFacts>,
    // --- 現金流 ---
    pub forecast_cash: Vec<ForecastCashFacts>,
    /// `GET /api/forecast`'s backend-owned 活期 red line.
    pub forecast_cash_red: f64,
    pub money_master: MoneyMasterFacts,
    // --- 目標 ---
    pub goal_etas: Vec<GoalEtaFacts>,
    /// 生活預算 and the 預測 floor it turns red against, plus the page's own
    /// `living_budget_low` flag (true while the budget is *below* the floor).
    pub living_budget: Option<f64>,
    pub living_budget_floor: f64,
    pub living_budget_low: bool,
    pub invest_targets: Vec<InvestTargetFacts>,
}

// ---------------------------------------------------------------------------
// Formatting helpers (the sentences' house style)
// ---------------------------------------------------------------------------

/// `HK$` + thousands separators + 2 decimal places; a negative value reads
/// `−HK$…` with the sign separated from the currency.
fn money(value: f64) -> String {
    let (sign, value) = if value < 0.0 {
        ("−", -value)
    } else {
        ("", value)
    };
    let text = format!("{value:.2}");
    let (int_part, frac_part) = text.split_once('.').expect("2dp carries a dot");
    format!("{sign}HK${}.{}", group_thousands(int_part), frac_part)
}

/// Insert thousands separators into an unsigned integer digit run.
fn group_thousands(digits: &str) -> String {
    let chars: Vec<char> = digits.chars().collect();
    chars
        .iter()
        .enumerate()
        .flat_map(|(index, digit)| {
            let from_right = chars.len() - index;
            let separator = (from_right > 1 && from_right % 3 == 1).then_some(',');
            [Some(*digit), separator].into_iter().flatten()
        })
        .collect()
}

/// A rate as a percentage with three decimal places (0.26 → `26.000%`).
fn pct(ratio: f64) -> String {
    format!("{:.3}%", ratio * 100.0)
}

/// A return rate with its sign spelled out (0.27 → `+27.000%`).
fn signed_pct(ratio: f64) -> String {
    if ratio > 0.0 {
        format!("+{}", pct(ratio))
    } else {
        pct(ratio)
    }
}

fn market_label(market: Market) -> &'static str {
    match market {
        Market::Hk => "港股",
        Market::Us => "美股",
    }
}

fn stock_ref(code: &str) -> AssessmentRef {
    AssessmentRef {
        kind: AssessmentRefKind::Stock,
        id: None,
        label: code.to_string(),
    }
}

/// A forecast month's `YYYY-MM` label.
fn month_label(month: NaiveDate) -> String {
    month.format("%Y-%m").to_string()
}

// ---------------------------------------------------------------------------
// Rule evaluation
// ---------------------------------------------------------------------------

/// Evaluate the whole v1 catalog in insertion order (流動性 → 應收款 → 股票 →
/// 現金流 → 目標) and order the fired assessments for display.
pub fn assess(input: &RulesInput) -> Vec<Assessment> {
    let mut fired = Vec::new();
    fired.extend(ref_check(input));
    fired.extend(card_outstanding(input));
    fired.extend(fx_unset(input));
    fired.extend(matured_unreceived(input));
    fired.extend(aia_next_pay(input));
    fired.extend(pending_unknown(input));
    for market in &input.markets {
        fired.extend(concentration(market));
        fired.extend(unrealized_extremes(market));
        fired.extend(excluded_count(market));
    }
    fired.extend(forecast_cash_low(input));
    fired.extend(money_master_gap(input));
    fired.extend(eta_after_target(input));
    fired.extend(living_budget_red(input));
    fired.extend(invest_target_pace(input));

    // Stable sort: severity, then domain, then the insertion order above.
    fired.sort_by_key(|assessment| (assessment.severity, assessment.domain));
    fired
}

/// `cash.ref_check`: 半流動資金 below the semi-liquid target's share of
/// 流動資產 (the 預測 ref check row's current figure). The sentence names the
/// balance, the target, and the amount to top up.
fn ref_check(input: &RulesInput) -> Option<Assessment> {
    let gap = input.ref_check.filter(|value| *value < 0.0)?;
    let shortfall = -gap;
    let target = input.semi_liquid_total + shortfall;
    Some(Assessment::new(
        "cash.ref_check",
        Domain::Liquidity,
        Severity::ActionNeeded,
        format!(
            "半流動資金 {}，未達目標 {}（流動資產的 {}）—— 需補回 {}。",
            money(input.semi_liquid_total),
            money(target),
            pct(input.semi_liquid_target),
            money(shortfall)
        ),
        BTreeMap::from([
            ("semi_liquid".to_string(), input.semi_liquid_total),
            ("target".to_string(), target),
            ("shortfall".to_string(), shortfall),
            ("target_ratio".to_string(), input.semi_liquid_target),
        ]),
        Vec::new(),
    ))
}

/// `cash.card_outstanding`: a card account in deficit.
fn card_outstanding(input: &RulesInput) -> Option<Assessment> {
    let owed_cards: Vec<&CardFacts> = input
        .cards
        .iter()
        .filter(|card| card.amount < 0.0)
        .collect();
    if owed_cards.is_empty() {
        return None;
    }
    let owed: f64 = owed_cards.iter().map(|card| -card.amount).sum();
    let labels: Vec<String> = owed_cards.iter().map(|card| card.label.clone()).collect();
    let refs = owed_cards
        .iter()
        .map(|card| AssessmentRef {
            kind: AssessmentRefKind::CashAccount,
            id: Some(card.id),
            label: card.label.clone(),
        })
        .collect();
    Some(Assessment::new(
        "cash.card_outstanding",
        Domain::Liquidity,
        Severity::Watch,
        format!(
            "{}仍欠 {}，留意簽帳至發薪日找清。",
            labels.join("、"),
            money(owed)
        ),
        BTreeMap::from([("owed".to_string(), owed)]),
        refs,
    ))
}

/// `cash.fx_unset`: USD money exists while the USD→HKD rate is unset.
fn fx_unset(input: &RulesInput) -> Option<Assessment> {
    if input.usd_rate.is_some() || input.usd_exposures.is_empty() {
        return None;
    }
    Some(Assessment::new(
        "cash.fx_unset",
        Domain::Liquidity,
        Severity::Watch,
        format!(
            "未設定 USD→HKD 匯率，{} 的金額未能以 HKD 顯示。",
            input.usd_exposures.join("、")
        ),
        BTreeMap::new(),
        Vec::new(),
    ))
}

/// `receivables.matured_unreceived`: unreceived deposits/bonds on or past
/// their end or maturity date.
fn matured_unreceived(input: &RulesInput) -> Option<Assessment> {
    let matured: Vec<(ReceivableFacts, AssessmentRefKind)> = input
        .unreceived_deposits
        .iter()
        .filter(|row| row.date <= input.today)
        .map(|row| (row.clone(), AssessmentRefKind::Deposit))
        .chain(
            input
                .active_bonds
                .iter()
                .filter(|row| row.date <= input.today)
                .map(|row| (row.clone(), AssessmentRefKind::Bond)),
        )
        .collect();
    if matured.is_empty() {
        return None;
    }
    let principal: f64 = matured.iter().map(|(row, _)| row.principal).sum();
    let refs = matured
        .iter()
        .map(|(row, kind)| AssessmentRef {
            kind: *kind,
            id: Some(row.id),
            label: row.label.clone().unwrap_or_else(|| "定期".to_string()),
        })
        .collect();
    Some(Assessment::new(
        "receivables.matured_unreceived",
        Domain::Receivables,
        Severity::ActionNeeded,
        format!(
            "有 {} 筆已到期未收（定期／債券）合共 {}，盡快安排收訖。",
            matured.len(),
            money(principal)
        ),
        BTreeMap::from([
            ("count".to_string(), matured.len().to_f64()),
            ("principal".to_string(), principal),
        ]),
        refs,
    ))
}

/// `receivables.aia_next_pay`: a counted AIA policy paying within the window
/// (or overdue). One assessment per due policy.
fn aia_next_pay(input: &RulesInput) -> Vec<Assessment> {
    let window = input.today + chrono::Duration::days(AIA_NEXT_PAY_DAYS);
    let fired: Vec<Assessment> = input
        .aia_next_pay
        .iter()
        .filter_map(|policy| {
            let date = policy.next_pay_date?;
            if date > window {
                return None;
            }
            let due = date.to_string();
            let text = if date <= input.today {
                format!(
                    "AIA 保單 {} 的繳費日 {} 已過，盡快繳費。",
                    policy.label, due
                )
            } else {
                format!("AIA 保單 {} 將於 {} 繳費。", policy.label, due)
            };
            Some(Assessment::new(
                "receivables.aia_next_pay",
                Domain::Receivables,
                Severity::Watch,
                text,
                BTreeMap::new(),
                vec![AssessmentRef {
                    kind: AssessmentRefKind::AiaPolicy,
                    id: Some(policy.id),
                    label: policy.label.clone(),
                }],
            ))
        })
        .collect();
    fired
}

/// `receivables.pending_unknown`: 待定 receipts with no known amount.
fn pending_unknown(input: &RulesInput) -> Option<Assessment> {
    if input.pending_receipts.is_empty() {
        return None;
    }
    let phrases: Vec<String> = input
        .pending_receipts
        .iter()
        .map(|row| {
            let receipt = match row.kind {
                ReceiptKind::Coupon => "票面息",
                ReceiptKind::Dividend => "派息",
            };
            format!("{} 的{receipt}", row.label)
        })
        .collect();
    Some(Assessment::new(
        "receivables.pending_unknown",
        Domain::Receivables,
        Severity::Watch,
        format!("以下應收金額仍未定：{}。", phrases.join("、")),
        BTreeMap::from([("count".to_string(), input.pending_receipts.len().to_f64())]),
        input
            .pending_receipts
            .iter()
            .map(|row| AssessmentRef {
                kind: row.kind.into(),
                id: Some(row.id),
                label: row.label.clone(),
            })
            .collect(),
    ))
}

/// `stocks.concentration`: any active stock holding its market's 總市值
/// share at or above [`CONCENTRATION_ALERT`]. One assessment per breaching stock.
fn concentration(market: &MarketStocksFacts) -> Vec<Assessment> {
    let Some(total) = market.total_market_value.filter(|total| *total > 0.0) else {
        return Vec::new();
    };
    let fired: Vec<Assessment> = market
        .stocks
        .iter()
        .filter(|stock| stock.is_active)
        .filter_map(|stock| {
            let share = stock.market_value? / total;
            (share >= CONCENTRATION_ALERT).then(|| {
                Assessment::new(
                    "stocks.concentration",
                    Domain::Stocks,
                    Severity::ActionNeeded,
                    format!(
                        "{} 中 {} 市值佔 {}，高於 {} 集中線，留意單一持倉風險。",
                        market_label(market.market),
                        stock.code,
                        pct(share),
                        pct(CONCENTRATION_ALERT)
                    ),
                    BTreeMap::from([
                        ("share".to_string(), share),
                        ("threshold".to_string(), CONCENTRATION_ALERT),
                    ]),
                    vec![stock_ref(&stock.code)],
                )
            })
        })
        .collect();
    fired
}

/// `stocks.unrealized_worst` / `stocks.unrealized_best`: each market's
/// extreme 未實現報酬率 when it crosses its documented constant.
fn unrealized_extremes(market: &MarketStocksFacts) -> Vec<Assessment> {
    let mut worst = Option::<(f64, &StockFacts)>::None;
    let mut best = Option::<(f64, &StockFacts)>::None;
    for stock in &market.stocks {
        if !stock.is_active {
            continue;
        }
        // Strict comparisons keep ties resolved by insertion order — a
        // deterministic pick the tests pin.
        if let Some(rate) = stock.unrealized_return {
            let replace_worst = match &worst {
                None => true,
                Some((candidate, _)) => rate < *candidate,
            };
            if replace_worst {
                worst = Some((rate, stock));
            }
            let replace_best = match &best {
                None => true,
                Some((candidate, _)) => rate > *candidate,
            };
            if replace_best {
                best = Some((rate, stock));
            }
        }
    }
    let mut fired = Vec::new();
    if let Some((rate, stock)) = worst
        && rate < UNREALIZED_WORST
    {
        fired.push(Assessment::new(
            "stocks.unrealized_worst",
            Domain::Stocks,
            Severity::Watch,
            format!(
                "{} 未實現最差：{} {}，留意倉位安排。",
                market_label(market.market),
                stock.code,
                signed_pct(rate)
            ),
            BTreeMap::from([("worst".to_string(), rate)]),
            vec![stock_ref(&stock.code)],
        ));
    }
    if let Some((rate, stock)) = best
        && rate >= UNREALIZED_BEST
    {
        fired.push(Assessment::new(
            "stocks.unrealized_best",
            Domain::Stocks,
            Severity::Positive,
            format!(
                "{} 未實現最佳：{} {}，目前表現最好。",
                market_label(market.market),
                stock.code,
                signed_pct(rate)
            ),
            BTreeMap::from([("best".to_string(), rate)]),
            vec![stock_ref(&stock.code)],
        ));
    }
    fired
}

/// `stocks.excluded_count`: active stocks left out of market-value totals
/// for want of 現價 (the 總覽 totals' excluded codes, filtered to active).
fn excluded_count(market: &MarketStocksFacts) -> Option<Assessment> {
    let excluded: Vec<&str> = market
        .excluded_codes
        .iter()
        .filter(|code| {
            market.stocks.iter().any(|stock| {
                stock.is_active && stock.current_price.is_none() && &stock.code == *code
            })
        })
        .map(String::as_str)
        .collect();
    if excluded.is_empty() {
        return None;
    }
    Some(Assessment::new(
        "stocks.excluded_count",
        Domain::Stocks,
        Severity::Watch,
        format!(
            "有 {} 隻{}股票未設現價，未計入市值：{}。",
            excluded.len(),
            market_label(market.market),
            excluded.join("、")
        ),
        BTreeMap::from([("count".to_string(), excluded.len().to_f64())]),
        excluded.iter().map(|code| stock_ref(code)).collect(),
    ))
}

/// `cashflow.forecast_cash_low`: any 預測 column's 活期 below the red line.
fn forecast_cash_low(input: &RulesInput) -> Option<Assessment> {
    let offending: Vec<(&ForecastCashFacts, f64)> = input
        .forecast_cash
        .iter()
        .filter_map(|column| {
            column
                .cash
                .filter(|cash| *cash < input.forecast_cash_red)
                .map(|cash| (column, cash))
        })
        .collect();
    if offending.is_empty() {
        return None;
    }
    let (lowest_column, lowest) = offending
        .iter()
        .min_by(|a, b| {
            a.1.partial_cmp(&b.1)
                .expect("forecast cash is a finite figure")
        })
        .map(|(column, cash)| (*column, *cash))
        .expect("offending months is non-empty");
    let lowest_month = month_label(lowest_column.month);
    let months = offending
        .iter()
        .map(|(column, _)| month_label(column.month))
        .collect::<Vec<_>>()
        .join("、");
    Some(Assessment::new(
        "cashflow.forecast_cash_low",
        Domain::CashFlow,
        Severity::ActionNeeded,
        format!(
            "預測有 {} 個月份活期低於紅線 {}（{}），最低 {}（{}）。",
            offending.len(),
            money(input.forecast_cash_red),
            months,
            money(lowest),
            lowest_month
        ),
        BTreeMap::from([
            ("low_months".to_string(), offending.len().to_f64()),
            ("lowest".to_string(), lowest),
            ("threshold".to_string(), input.forecast_cash_red),
        ]),
        Vec::new(),
    ))
}

/// `cashflow.money_master_gap`: the challenge's coming save above payroll.
fn money_master_gap(input: &RulesInput) -> Option<Assessment> {
    let coming_save = input.money_master.coming_save?;
    let salary = input.money_master.salary?;
    (coming_save > salary).then(|| {
        Assessment::new(
            "cashflow.money_master_gap",
            Domain::CashFlow,
            Severity::Watch,
            format!(
                "Money Master 的每月應存 {} 已高於薪金 {}。",
                money(coming_save),
                money(salary)
            ),
            BTreeMap::from([
                ("coming_save".to_string(), coming_save),
                ("salary".to_string(), salary),
            ]),
            Vec::new(),
        )
    })
}

/// Whole calendar months `eta` runs past `target_date`, any part-month rounded
/// up: the smallest whole-month step whose clamped `target_date + n months`
/// reaches `eta`. Clamped addition keeps month ends honest (2029-01-31 + 1
/// month = 2029-02-28); a step past `NaiveDate::MAX` cannot be computed, so the
/// count reached so far is returned instead of panicking.
fn whole_months_late(target_date: NaiveDate, eta: NaiveDate) -> u32 {
    let mut months: u32 = 1;
    while target_date
        .checked_add_months(Months::new(months))
        .is_some_and(|landed| landed < eta)
    {
        months += 1;
    }
    months
}

/// `goals.eta_after_target`: each goal row whose 預測日期 is past its
/// 目標日期 (the 總覽 already computes `eta_after_target`).
fn eta_after_target(input: &RulesInput) -> Vec<Assessment> {
    let fired: Vec<Assessment> = input
        .goal_etas
        .iter()
        .filter_map(|goal| {
            let eta = goal.eta?;
            let target = goal.target_date?;
            goal.eta_after_target.then(|| {
                Assessment::new(
                    "goals.eta_after_target",
                    Domain::Goals,
                    Severity::ActionNeeded,
                    format!(
                        "{}的預測日期 {} 已晚於目標日期 {}（遲 {} 個月）。",
                        goal.name,
                        eta,
                        target,
                        whole_months_late(target, eta)
                    ),
                    BTreeMap::new(),
                    Vec::new(),
                )
            })
        })
        .collect();
    fired
}

/// `goals.living_budget_red`: 生活預算 past the 預測 floor — the page's own
/// `living_budget_low` flag decides, so the page colour and advice agree.
fn living_budget_red(input: &RulesInput) -> Option<Assessment> {
    let budget = input.living_budget?;
    if input.living_budget_low || budget <= input.living_budget_floor {
        return None;
    }
    Some(Assessment::new(
        "goals.living_budget_red",
        Domain::Goals,
        Severity::Watch,
        format!(
            "生活預算 {} 已高出紅線 {}，留意開支。",
            money(budget),
            money(input.living_budget_floor)
        ),
        BTreeMap::from([
            ("budget".to_string(), budget),
            ("floor".to_string(), input.living_budget_floor),
        ]),
        Vec::new(),
    ))
}

/// `goals.invest_target_pace`: the current year behind its 投資目標.
fn invest_target_pace(input: &RulesInput) -> Option<Assessment> {
    let year = input.today.year();
    let row = input.invest_targets.iter().find(|row| row.year == year)?;
    let invested = row.invested?;
    let target = row.target?;
    let remain = row.remain.unwrap_or(target - invested);
    (invested < target).then(|| {
        Assessment::new(
            "goals.invest_target_pace",
            Domain::Goals,
            Severity::Watch,
            format!(
                "{} 年投資目標 {}，已投入 {}，尚差 {}。",
                year,
                money(target),
                money(invested),
                money(remain)
            ),
            BTreeMap::from([
                ("target".to_string(), target),
                ("invested".to_string(), invested),
                ("remain".to_string(), remain),
            ]),
            Vec::new(),
        )
    })
}

// ---------------------------------------------------------------------------
// Tests — each spec scenario pinned
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// The rule input with the empty defaults every test case patches.
    fn input() -> RulesInput {
        RulesInput {
            today: day("2026-12-29"),
            ref_check: None,
            semi_liquid_total: 0.0,
            semi_liquid_target: 0.25,
            cards: Vec::new(),
            usd_rate: None,
            usd_exposures: Vec::new(),
            unreceived_deposits: Vec::new(),
            active_bonds: Vec::new(),
            aia_next_pay: Vec::new(),
            pending_receipts: Vec::new(),
            markets: Vec::new(),
            forecast_cash: Vec::new(),
            forecast_cash_red: 20_000.0,
            money_master: MoneyMasterFacts::default(),
            goal_etas: Vec::new(),
            living_budget: None,
            living_budget_floor: 0.0,
            living_budget_low: false,
            invest_targets: Vec::new(),
        }
    }

    fn day(raw: &str) -> NaiveDate {
        NaiveDate::parse_from_str(raw, "%Y-%m-%d").expect("date")
    }

    fn stock(code: &str, value: Option<f64>, rate: Option<f64>) -> StockFacts {
        StockFacts {
            code: code.to_string(),
            is_active: true,
            current_price: value.map(|_| 1.0),
            market_value: value,
            unrealized_return: rate,
        }
    }

    fn inactive_stock(code: &str, value: Option<f64>, rate: Option<f64>) -> StockFacts {
        StockFacts {
            is_active: false,
            ..stock(code, value, rate)
        }
    }

    fn market(
        stocks: Vec<StockFacts>,
        excluded: Vec<&str>,
        total: Option<f64>,
    ) -> MarketStocksFacts {
        MarketStocksFacts {
            market: Market::Hk,
            stocks,
            excluded_codes: excluded.into_iter().map(str::to_string).collect(),
            total_market_value: total,
        }
    }

    /// The same facts, labelled 美股.
    fn us_market(
        stocks: Vec<StockFacts>,
        excluded: Vec<&str>,
        total: Option<f64>,
    ) -> MarketStocksFacts {
        MarketStocksFacts {
            market: Market::Us,
            ..market(stocks, excluded, total)
        }
    }

    fn fired_keys<'a>(results: &'a [Assessment], key: &str) -> Vec<&'a Assessment> {
        results
            .iter()
            .filter(|assessment| assessment.rule_key == key)
            .collect()
    }

    fn assert_fired(results: &[Assessment], key: &'static str, severity: Severity, text: &str) {
        let matched = results.iter().find(|assessment| assessment.rule_key == key);
        let assessment = matched.unwrap_or_else(|| panic!("{key} should fire"));
        assert_eq!(assessment.severity, severity, "{key} severity");
        assert_eq!(assessment.text, text, "{key} sentence");
    }

    fn assert_quiet(results: &[Assessment], key: &str) {
        assert!(
            !results.iter().any(|assessment| assessment.rule_key == key),
            "{key} should stay quiet"
        );
    }

    #[test]
    fn ref_check_fires_short_of_the_semi_liquid_target() {
        let mut case = input();
        case.ref_check = Some(-50_000.0);
        case.semi_liquid_total = 50_000.0;
        let results = assess(&case);
        assert_fired(
            &results,
            "cash.ref_check",
            Severity::ActionNeeded,
            "半流動資金 HK$50,000.00，未達目標 HK$100,000.00（流動資產的 25.000%）—— 需補回 HK$50,000.00。",
        );
        // The figures carry all three numbers the sentence cites.
        let assessment = &fired_keys(&results, "cash.ref_check")[0];
        assert_eq!(assessment.figures["semi_liquid"], 50_000.0);
        assert_eq!(assessment.figures["target"], 100_000.0);
        assert_eq!(assessment.figures["shortfall"], 50_000.0);
    }

    #[test]
    fn ref_check_stays_quiet_at_or_above_target() {
        let mut case = input();
        case.ref_check = Some(0.0);
        assert_quiet(&assess(&case), "cash.ref_check");
        let mut case = input();
        case.ref_check = Some(10_000.0);
        assert_quiet(&assess(&case), "cash.ref_check");
    }

    #[test]
    fn card_outstanding_cites_the_owed_amount() {
        let mut case = input();
        case.cards = vec![
            CardFacts {
                id: 7,
                label: "信用卡".to_string(),
                amount: -3_250.50,
            },
            CardFacts {
                id: 8,
                label: "張卡".to_string(),
                amount: 0.0,
            },
        ];
        let results = assess(&case);
        assert_fired(
            &results,
            "cash.card_outstanding",
            Severity::Watch,
            "信用卡仍欠 HK$3,250.50，留意簽帳至發薪日找清。",
        );
        let assessment = &fired_keys(&results, "cash.card_outstanding")[0];
        assert_eq!(assessment.refs[0].id, Some(7));
        assert_eq!(assessment.refs[0].kind, AssessmentRefKind::CashAccount);
    }

    #[test]
    fn card_outstanding_quiet_when_all_cards_settle() {
        let mut case = input();
        case.cards = vec![CardFacts {
            id: 7,
            label: "信用卡".to_string(),
            amount: 0.0,
        }];
        assert_quiet(&assess(&case), "cash.card_outstanding");
    }

    #[test]
    fn fx_unset_fires_only_while_the_rate_is_unset_with_exposure() {
        let mut case = input();
        case.usd_exposures = vec!["美股".to_string(), "AIA".to_string()];
        let results = assess(&case);
        assert_fired(
            &results,
            "cash.fx_unset",
            Severity::Watch,
            "未設定 USD→HKD 匯率，美股、AIA 的金額未能以 HKD 顯示。",
        );
        // With the rate set the rule holds its fire regardless of positions.
        let mut priced = input();
        priced.usd_exposures = vec!["美股".to_string()];
        priced.usd_rate = Some(7.8);
        assert_quiet(&assess(&priced), "cash.fx_unset");
        // No USD exposure — quiet even without a rate.
        assert_quiet(&assess(&input()), "cash.fx_unset");
    }

    #[test]
    fn matured_unreceived_counts_deposits_and_bonds_past_their_dates() {
        let mut case = input();
        case.unreceived_deposits = vec![ReceivableFacts {
            id: 3,
            label: Some("SC-9632".to_string()),
            date: day("2026-11-30"),
            principal: 50_000.0,
        }];
        case.active_bonds = vec![ReceivableFacts {
            id: 9,
            label: Some("silver bond".to_string()),
            date: day("2025-01-01"),
            principal: 100_000.0,
        }];
        let results = assess(&case);
        let assessment = &fired_keys(&results, "receivables.matured_unreceived")[0];
        assert_eq!(assessment.severity, Severity::ActionNeeded);
        assert_eq!(
            assessment.text,
            "有 2 筆已到期未收（定期／債券）合共 HK$150,000.00，盡快安排收訖。"
        );
        assert_eq!(assessment.figures["count"], 2.0);
        assert_eq!(assessment.figures["principal"], 150_000.0);
        assert_eq!(assessment.refs.len(), 2);
        assert_eq!(assessment.refs[0].kind, AssessmentRefKind::Deposit);
        assert_eq!(assessment.refs[1].kind, AssessmentRefKind::Bond);
        // Everything received or not yet due stays quiet.
        let mut settled = input();
        settled.unreceived_deposits = vec![ReceivableFacts {
            id: 3,
            label: None,
            date: day("2030-01-01"),
            principal: 50_000.0,
        }];
        assert_quiet(&assess(&settled), "receivables.matured_unreceived");
    }

    #[test]
    fn matured_unreceived_includes_rows_due_today() {
        let mut case = input();
        case.unreceived_deposits = vec![ReceivableFacts {
            id: 3,
            label: Some("SC-9632".to_string()),
            date: day("2026-12-29"),
            principal: 50_000.0,
        }];
        let results = assess(&case);
        assert_fired(
            &results,
            "receivables.matured_unreceived",
            Severity::ActionNeeded,
            "有 1 筆已到期未收（定期／債券）合共 HK$50,000.00，盡快安排收訖。",
        );
    }

    #[test]
    fn aia_next_pay_fires_inside_the_fourteen_day_window() {
        let mut case = input();
        case.aia_next_pay = vec![
            AiaNextPayFacts {
                id: 4,
                label: "年金 - 2024".to_string(),
                next_pay_date: Some(day("2027-01-03")),
            },
            AiaNextPayFacts {
                id: 5,
                label: "遠期單".to_string(),
                next_pay_date: Some(day("2027-03-01")),
            },
        ];
        let results = assess(&case);
        let fired = fired_keys(&results, "receivables.aia_next_pay");
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0].text, "AIA 保單 年金 - 2024 將於 2027-01-03 繳費。");
        assert_eq!(fired[0].severity, Severity::Watch);
        // An overdue next-pay date words it as past.
        let mut overdue = input();
        overdue.aia_next_pay = vec![AiaNextPayFacts {
            id: 4,
            label: "年金 - 2024".to_string(),
            next_pay_date: Some(day("2026-12-01")),
        }];
        let results = assess(&overdue);
        assert_fired(
            &results,
            "receivables.aia_next_pay",
            Severity::Watch,
            "AIA 保單 年金 - 2024 的繳費日 2026-12-01 已過，盡快繳費。",
        );
    }

    #[test]
    fn pending_unknown_lists_each_instrument() {
        let mut case = input();
        case.pending_receipts = vec![
            PendingReceiptFacts {
                id: 11,
                kind: ReceiptKind::Coupon,
                label: "silver bond".to_string(),
            },
            PendingReceiptFacts {
                id: 12,
                kind: ReceiptKind::Dividend,
                label: "03988".to_string(),
            },
        ];
        let results = assess(&case);
        let assessment = &fired_keys(&results, "receivables.pending_unknown")[0];
        assert_eq!(
            assessment.text,
            "以下應收金額仍未定：silver bond 的票面息、03988 的派息。"
        );
        assert_eq!(assessment.refs[0].kind, AssessmentRefKind::Coupon);
        assert_eq!(assessment.refs[1].kind, AssessmentRefKind::Dividend);
        assert_quiet(&assess(&input()), "receivables.pending_unknown");
    }

    #[test]
    fn concentration_fires_above_the_cutoff_and_for_single_stock_markets() {
        let mut case = input();
        case.markets = vec![market(
            vec![
                stock("03988", Some(26_000.0), None),
                stock("00005", Some(74_000.0), None),
            ],
            vec![],
            Some(100_000.0),
        )];
        let results = assess(&case);
        let assessment = &fired_keys(&results, "stocks.concentration")[0];
        assert_eq!(assessment.severity, Severity::ActionNeeded);
        assert_eq!(
            assessment.text,
            "港股 中 03988 市值佔 26.000%，高於 20.000% 集中線，留意單一持倉風險。"
        );
        assert_eq!(assessment.figures["share"], 0.26);
        assert_eq!(assessment.refs[0].label, "03988");

        // A single-stock market reads 100% and still fires.
        let mut sole = input();
        sole.markets = vec![us_market(
            vec![stock("VOO", Some(60_000.0), None)],
            vec![],
            Some(60_000.0),
        )];
        let results = assess(&sole);
        assert_fired(
            &results,
            "stocks.concentration",
            Severity::ActionNeeded,
            "美股 中 VOO 市值佔 100.000%，高於 20.000% 集中線，留意單一持倉風險。",
        );
        // No priced stocks at all — no market value, quiet.
        let mut unpriced = input();
        unpriced.markets = vec![market(vec![stock("GOOG", None, None)], vec!["GOOG"], None)];
        assert_quiet(&assess(&unpriced), "stocks.concentration");
    }

    #[test]
    fn concentration_stays_quiet_below_the_cutoff() {
        // Two stocks cannot both hold under 20% of their market — six do it.
        let mut case = input();
        let mut stocks: Vec<StockFacts> = (0..6)
            .map(|index| stock(&format!("{index:05}"), Some(16_000.0), None))
            .collect();
        stocks.push(stock("00007", Some(4_000.0), None));
        case.markets = vec![market(stocks, vec![], Some(100_000.0))];
        assert_quiet(&assess(&case), "stocks.concentration");
    }

    #[test]
    fn unrealized_extremes_report_per_market_best_and_worst() {
        let mut case = input();
        case.markets = vec![market(
            vec![
                stock("03988", Some(10_000.0), Some(-0.18)),
                stock("00005", Some(10_000.0), Some(0.27)),
                stock("0700", Some(10_000.0), Some(0.05)),
            ],
            vec![],
            Some(30_000.0),
        )];
        let results = assess(&case);
        assert_fired(
            &results,
            "stocks.unrealized_worst",
            Severity::Watch,
            "港股 未實現最差：03988 -18.000%，留意倉位安排。",
        );
        assert_fired(
            &results,
            "stocks.unrealized_best",
            Severity::Positive,
            "港股 未實現最佳：00005 +27.000%，目前表現最好。",
        );

        // Middling returns hold both rules quiet.
        let mut middle = input();
        middle.markets = vec![market(
            vec![stock("03988", Some(10_000.0), Some(-0.09))],
            vec![],
            Some(10_000.0),
        )];
        let results = assess(&middle);
        assert_quiet(&results, "stocks.unrealized_worst");
        assert_quiet(&results, "stocks.unrealized_best");

        // An inactive stock never qualifies.
        let mut inactive = input();
        inactive.markets = vec![market(
            vec![inactive_stock("OLD", Some(10_000.0), Some(-0.9))],
            vec![],
            Some(10_000.0),
        )];
        let results = assess(&inactive);
        assert_quiet(&results, "stocks.unrealized_worst");
        assert_quiet(&results, "stocks.unrealized_best");
    }

    #[test]
    fn excluded_count_lists_active_unpriced_stocks_only() {
        let mut case = input();
        let mut priced_zero_holding = stock("00000", None, None);
        priced_zero_holding.current_price = Some(10.0);
        case.markets = vec![market(
            vec![
                stock("99999", None, None),
                inactive_stock("88888", None, None),
                stock("03988", Some(1.0), None),
                priced_zero_holding,
            ],
            vec!["99999", "88888", "00000"],
            Some(1.0),
        )];
        let results = assess(&case);
        assert_fired(
            &results,
            "stocks.excluded_count",
            Severity::Watch,
            "有 1 隻港股股票未設現價，未計入市值：99999。",
        );
    }

    #[test]
    fn forecast_cash_low_names_every_thin_month_and_the_lowest_figure() {
        let mut case = input();
        case.forecast_cash = vec![
            ForecastCashFacts {
                month: day("2026-12-01"),
                cash: Some(95_000.0),
            },
            ForecastCashFacts {
                month: day("2027-01-01"),
                cash: Some(19_000.0),
            },
            ForecastCashFacts {
                month: day("2027-02-01"),
                cash: Some(18_500.0),
            },
            ForecastCashFacts {
                month: day("2027-03-01"),
                cash: Some(22_000.0),
            },
        ];
        let results = assess(&case);
        let assessment = &fired_keys(&results, "cashflow.forecast_cash_low")[0];
        assert_eq!(assessment.severity, Severity::ActionNeeded);
        assert_eq!(
            assessment.text,
            "預測有 2 個月份活期低於紅線 HK$20,000.00（2027-01、2027-02），最低 HK$18,500.00（2027-02）。"
        );
        assert_eq!(assessment.figures["low_months"], 2.0);
        assert_eq!(assessment.figures["lowest"], 18_500.0);

        // Every month comfortable — quiet.
        let mut full = input();
        full.forecast_cash = vec![ForecastCashFacts {
            month: day("2026-12-01"),
            cash: Some(20_000.0),
        }];
        assert_quiet(&assess(&full), "cashflow.forecast_cash_low");
    }

    #[test]
    fn forecast_cash_low_uses_the_forecast_response_threshold() {
        let mut case = input();
        case.forecast_cash_red = 25_000.0;
        case.forecast_cash = vec![ForecastCashFacts {
            month: day("2027-01-01"),
            cash: Some(22_000.0),
        }];
        let results = assess(&case);
        assert_fired(
            &results,
            "cashflow.forecast_cash_low",
            Severity::ActionNeeded,
            "預測有 1 個月份活期低於紅線 HK$25,000.00（2027-01），最低 HK$22,000.00（2027-01）。",
        );
    }

    #[test]
    fn money_master_gap_fires_only_above_salary() {
        let mut case = input();
        case.money_master = MoneyMasterFacts {
            coming_save: Some(42_000.0),
            salary: Some(40_000.0),
        };
        let results = assess(&case);
        assert_fired(
            &results,
            "cashflow.money_master_gap",
            Severity::Watch,
            "Money Master 的每月應存 HK$42,000.00 已高於薪金 HK$40,000.00。",
        );
        // At or below salary, or without a stored salary — quiet.
        let mut even = input();
        even.money_master = MoneyMasterFacts {
            coming_save: Some(40_000.0),
            salary: Some(40_000.0),
        };
        assert_quiet(&assess(&even), "cashflow.money_master_gap");
        assert_quiet(&assess(&input()), "cashflow.money_master_gap");
    }

    #[test]
    fn eta_after_target_fires_per_late_goal() {
        let mut case = input();
        case.goal_etas = vec![GoalEtaFacts {
            name: GoalName::One,
            eta: Some(day("2028-01-15")),
            target_date: Some(day("2026-12-31")),
            eta_after_target: true,
        }];
        let results = assess(&case);
        let fired = fired_keys(&results, "goals.eta_after_target");
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0].severity, Severity::ActionNeeded);
        assert_eq!(
            fired[0].text,
            "1st 目標的預測日期 2028-01-15 已晚於目標日期 2026-12-31（遲 13 個月）。"
        );

        // Two late rows fire one assessment each — the rule fires "for each
        // goal row whose `eta_after_target` is true".
        let mut two_late = input();
        two_late.goal_etas = vec![
            GoalEtaFacts {
                name: GoalName::One,
                eta: Some(day("2029-03-21")),
                target_date: Some(day("2028-12-31")),
                eta_after_target: true,
            },
            GoalEtaFacts {
                name: GoalName::Final,
                eta: Some(day("2031-04-03")),
                target_date: Some(day("2030-12-31")),
                eta_after_target: true,
            },
        ];
        let results = assess(&two_late);
        let fired = fired_keys(&results, "goals.eta_after_target");
        let texts: Vec<&str> = fired.iter().map(|goal| goal.text.as_str()).collect();
        assert_eq!(
            texts,
            vec![
                "1st 目標的預測日期 2029-03-21 已晚於目標日期 2028-12-31（遲 3 個月）。",
                "最終目標的預測日期 2031-04-03 已晚於目標日期 2030-12-31（遲 4 個月）。",
            ],
            "both late rows are named, in row order"
        );

        // All on schedule: a row carrying both dates but an eta on its target
        // date stays quiet — the spec's scenario is about a present row, not
        // an absent one.
        let mut on_time = input();
        on_time.goal_etas = vec![
            GoalEtaFacts {
                name: GoalName::Two,
                eta: Some(day("2027-01-01")),
                target_date: Some(day("2027-01-01")),
                eta_after_target: false,
            },
            GoalEtaFacts {
                name: GoalName::Final,
                eta: Some(day("2040-01-01")),
                target_date: None,
                eta_after_target: false,
            },
        ];
        assert_quiet(&assess(&on_time), "goals.eta_after_target");
    }

    /// The delta's round-up scenario pins the sentence verbatim, so these cases
    /// assert sentences; the main spec carries them once this change archives.
    #[test]
    fn eta_after_target_sentence_pins_the_rounded_month_count() {
        let sentence = |name: GoalName, eta: &str, target: &str| {
            let mut case = input();
            case.goal_etas = vec![GoalEtaFacts {
                name,
                eta: Some(day(eta)),
                target_date: Some(day(target)),
                eta_after_target: true,
            }];
            let results = assess(&case);
            let fired = fired_keys(&results, "goals.eta_after_target");
            assert_eq!(fired.len(), 1);
            fired[0].text.clone()
        };

        // 2 months 21 days late rounds up to 3.
        assert_eq!(
            sentence(GoalName::One, "2029-03-21", "2028-12-31"),
            "1st 目標的預測日期 2029-03-21 已晚於目標日期 2028-12-31（遲 3 個月）。"
        );
        // Exactly 2 calendar months (2028-12-31 + 2 months clamps to 02-28) stays 2.
        assert_eq!(
            sentence(GoalName::Two, "2029-02-28", "2028-12-31"),
            "2nd 目標的預測日期 2029-02-28 已晚於目標日期 2028-12-31（遲 2 個月）。"
        );
        // A five-day overshoot is still a whole month, never zero.
        assert_eq!(
            sentence(GoalName::Three, "2027-01-05", "2026-12-31"),
            "3rd 目標的預測日期 2027-01-05 已晚於目標日期 2026-12-31（遲 1 個月）。"
        );
        // `最終目標` is the advice's own name for the row the card labels
        // `Final` — the one name a sentence here has to carry itself.
        assert_eq!(
            sentence(GoalName::Final, "2031-04-03", "2030-12-31"),
            "最終目標的預測日期 2031-04-03 已晚於目標日期 2030-12-31（遲 4 個月）。"
        );
    }

    /// The month-end and calendar-limit steps a sentence cannot show.
    #[test]
    fn whole_months_late_clamps_month_ends_and_stops_at_the_calendar_limit() {
        // 2029-01-31 + 1 month clamps to 2029-02-28 — the anniversary itself.
        assert_eq!(whole_months_late(day("2029-01-31"), day("2029-02-28")), 1);
        // The same day-of-month anniversary where no clamp is needed.
        assert_eq!(whole_months_late(day("2026-12-31"), day("2027-01-31")), 1);
        // `NaiveDate::MAX` has no next month, so the first step fails and the
        // helper returns the count it reached rather than panicking (no stored
        // date reaches it).
        assert_eq!(whole_months_late(NaiveDate::MAX, NaiveDate::MAX), 1);
    }

    #[test]
    fn living_budget_red_fires_only_above_the_floor() {
        let mut case = input();
        case.living_budget = Some(12_000.0);
        case.living_budget_floor = 11_000.0;
        case.living_budget_low = false;
        let results = assess(&case);
        assert_fired(
            &results,
            "goals.living_budget_red",
            Severity::Watch,
            "生活預算 HK$12,000.00 已高出紅線 HK$11,000.00，留意開支。",
        );
        // Below the floor (the page's green state) — quiet.
        let mut green = input();
        green.living_budget = Some(9_000.0);
        green.living_budget_floor = 11_000.0;
        green.living_budget_low = true;
        assert_quiet(&assess(&green), "goals.living_budget_red");
        // Equality is not "exceeds" — quiet even when the page flag is false.
        let mut equal = input();
        equal.living_budget = Some(11_000.0);
        equal.living_budget_floor = 11_000.0;
        equal.living_budget_low = false;
        assert_quiet(&assess(&equal), "goals.living_budget_red");
        // Budget absent — quiet even with a floor.
        assert_quiet(&assess(&input()), "goals.living_budget_red");
    }

    #[test]
    fn invest_target_pace_fires_behind_the_annual_target() {
        let mut case = input();
        case.invest_targets = vec![
            InvestTargetFacts {
                year: 2025,
                invested: Some(190_000.0),
                target: Some(180_000.0),
                remain: None,
            },
            InvestTargetFacts {
                year: 2026,
                invested: Some(150_000.0),
                target: Some(200_000.0),
                remain: Some(50_000.0),
            },
        ];
        let results = assess(&case);
        assert_fired(
            &results,
            "goals.invest_target_pace",
            Severity::Watch,
            "2026 年投資目標 HK$200,000.00，已投入 HK$150,000.00，尚差 HK$50,000.00。",
        );
        // Target met — quiet; no current-year row — quiet.
        let mut met = input();
        met.invest_targets = vec![InvestTargetFacts {
            year: 2026,
            invested: Some(250_000.0),
            target: Some(200_000.0),
            remain: None,
        }];
        assert_quiet(&assess(&met), "goals.invest_target_pace");
        assert_quiet(&assess(&input()), "goals.invest_target_pace");
    }

    #[test]
    fn assessments_sort_severity_first_then_domain_then_insertion() {
        let mut case = input();
        case.cards = vec![CardFacts {
            id: 1,
            label: "信用卡".to_string(),
            amount: -100.0,
        }]; // 留意 / 流動性
        case.markets = vec![market(
            vec![
                stock("03988", Some(26_000.0), Some(-0.18)),
                stock("00005", Some(74_000.0), Some(0.27)),
            ],
            vec![],
            Some(100_000.0),
        )]; // 需行動 (stock) + 留意 (worst) + 正面 (best)
        case.goal_etas = vec![GoalEtaFacts {
            name: GoalName::One,
            eta: Some(day("2028-01-15")),
            target_date: Some(day("2026-12-31")),
            eta_after_target: true,
        }]; // 需行動 / 目標
        let results = assess(&case);
        let order: Vec<(&str, Severity, Domain)> = results
            .iter()
            .map(|assessment| {
                (
                    assessment.rule_key.as_str(),
                    assessment.severity,
                    assessment.domain,
                )
            })
            .collect();
        assert_eq!(
            order,
            vec![
                (
                    "stocks.concentration",
                    Severity::ActionNeeded,
                    Domain::Stocks
                ),
                (
                    "stocks.concentration",
                    Severity::ActionNeeded,
                    Domain::Stocks
                ),
                (
                    "goals.eta_after_target",
                    Severity::ActionNeeded,
                    Domain::Goals
                ),
                ("cash.card_outstanding", Severity::Watch, Domain::Liquidity),
                ("stocks.unrealized_worst", Severity::Watch, Domain::Stocks),
                ("stocks.unrealized_best", Severity::Positive, Domain::Stocks),
            ]
        );
    }

    #[test]
    fn money_formats_thousands_and_two_decimals() {
        assert_eq!(money(240_000.0), "HK$240,000.00");
        assert_eq!(money(3_250.5), "HK$3,250.50");
        assert_eq!(money(-3_250.5), "−HK$3,250.50");
        assert_eq!(money(0.0), "HK$0.00");
        assert_eq!(money(1_000_000.0), "HK$1,000,000.00");
        assert_eq!(pct(0.26), "26.000%");
        assert_eq!(pct(-0.18), "-18.000%");
        assert_eq!(pct(1.0), "100.000%");
    }

    #[test]
    fn reference_and_receipt_kinds_keep_their_wire_names() {
        assert_eq!(
            serde_json::to_value(AssessmentRefKind::CashAccount).expect("serialize ref kind"),
            serde_json::Value::String("cash_account".to_string())
        );
        assert_eq!(
            serde_json::to_value(ReceiptKind::Coupon).expect("serialize receipt kind"),
            serde_json::Value::String("coupon".to_string())
        );
    }

    /// A quiet catalog — the all-clear contract: nothing fires.
    #[test]
    fn the_full_catalog_is_quiet_on_the_empty_input() {
        assert_eq!(assess(&input()), Vec::<Assessment>::new());
    }
}
