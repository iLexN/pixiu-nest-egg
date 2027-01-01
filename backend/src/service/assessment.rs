//! The 評估 read (`GET /api/assessment`): the rule catalog evaluated over the
//! same builder outputs the pages render, so an assessment never cites a figure
//! a page contradicts. Derived on read like every service read model —
//! nothing here is stored.

use serde::Serialize;
use sqlx::SqlitePool;
use utoipa::ToSchema;

use crate::calc::{
    AiaNextPayFacts, CardFacts, ForecastCashFacts, FormulaGoal, GoalEtaFacts, GoalMilestone,
    GoalName, InvestTargetFacts, MarketStocksFacts, MoneyMasterFacts, OverviewGoals,
    PendingReceiptFacts, ReceiptKind, ReceivableFacts, RulesInput, StockFacts,
};
use crate::models::{CashRole, Market};
use crate::store::{StoreError, stored_date};

/// `GET /api/assessment`: the fired assessments in display order; empty while
/// every rule is quiet — the page renders its 「一切如常 — 無需行動」 line.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AssessmentResponse {
    pub assessments: Vec<crate::calc::Assessment>,
}

/// The three fields the advice reads off any 總覽 goal row, so the row travels
/// as one value and no call site passes a bare flag.
#[derive(Debug, Clone, Copy)]
struct GoalEtaRow<'a> {
    eta: Option<&'a str>,
    target_date: Option<&'a str>,
    eta_after_target: bool,
}

impl<'a> From<&'a GoalMilestone> for GoalEtaRow<'a> {
    fn from(milestone: &'a GoalMilestone) -> Self {
        Self {
            eta: milestone.eta.as_deref(),
            target_date: milestone.target_date.as_deref(),
            eta_after_target: milestone.eta_after_target,
        }
    }
}

impl<'a> From<&'a FormulaGoal> for GoalEtaRow<'a> {
    fn from(goal: &'a FormulaGoal) -> Self {
        Self {
            eta: goal.eta.as_deref(),
            target_date: goal.target_date.as_deref(),
            eta_after_target: goal.eta_after_target,
        }
    }
}

fn goal_eta_facts<'a>(
    name: GoalName,
    row: impl Into<GoalEtaRow<'a>>,
) -> Result<GoalEtaFacts, StoreError> {
    let row = row.into();
    Ok(GoalEtaFacts {
        name,
        eta: row.eta.map(|date| stored_date("eta", date)).transpose()?,
        target_date: row
            .target_date
            .map(|date| stored_date("target_date", date))
            .transpose()?,
        eta_after_target: row.eta_after_target,
    })
}

/// The four goal rows the advice sentence names, in 總覽 order.
fn goal_eta_rows(goals: &OverviewGoals) -> Result<Vec<GoalEtaFacts>, StoreError> {
    // The card paints exactly two milestone rows (1st, 2nd); a third would
    // have no advice name, so it is left out rather than mislabelled.
    let milestones = goals.milestones.iter().zip([GoalName::One, GoalName::Two]);
    let mut rows = Vec::with_capacity(4);
    for (milestone, name) in milestones {
        rows.push(goal_eta_facts(name, milestone)?);
    }
    rows.push(goal_eta_facts(GoalName::Three, &goals.third)?);
    rows.push(goal_eta_facts(GoalName::Final, &goals.final_goal)?);
    Ok(rows)
}

/// The one 評估 read: pages' builders for figures, `calc::assess` for the
/// rules.
#[expect(
    clippy::too_many_lines,
    reason = "the input assembly is one pass over the composed builders"
)]
pub async fn build(pool: &SqlitePool) -> Result<AssessmentResponse, StoreError> {
    let today = crate::store::today();
    let ctx = super::wealth::LiveContext::open(pool).await?;
    let overview = super::overview::build_with_ctx(pool, &ctx).await?;
    let forecast = super::forecast::build_with_ctx(pool, &ctx).await?;

    // Per-market stock facts plus the USD exposure the fx rule cites.
    let mut markets = Vec::new();
    let mut us_exposure = false;
    for market in [Market::Hk, Market::Us] {
        let (rows, _sectors, totals) = super::summary::summarize_market(pool, market).await?;
        if market == Market::Us {
            us_exposure = rows
                .iter()
                .any(|row| row.stock.is_active && row.summary.shares_held > 0.0);
        }
        let active_market_value = rows
            .iter()
            .filter(|row| row.stock.is_active)
            .filter_map(|row| row.summary.market_value)
            .reduce(|total, value| total + value);
        markets.push(MarketStocksFacts {
            market,
            stocks: rows
                .iter()
                .map(|row| StockFacts {
                    code: row.stock.code.clone(),
                    is_active: row.stock.is_active,
                    current_price: row.summary.current_price,
                    market_value: row.summary.market_value,
                    unrealized_return: row.summary.unrealized_return,
                })
                .collect(),
            excluded_codes: totals.excluded_codes,
            total_market_value: active_market_value,
        });
    }

    let deposits = super::deposits::summary(pool).await?;
    let bonds = super::bonds::summary(pool).await?;
    let aia = super::aia::summary(pool).await?;
    let dividends = super::dividends::summary(pool, None).await?;

    let unreceived_deposits = deposits
        .upcoming
        .iter()
        .map(|deposit| {
            Ok(ReceivableFacts {
                id: deposit.id,
                label: deposit.label.clone(),
                date: stored_date("end_date", &deposit.end_date)?,
                principal: deposit.principal.unwrap_or(0.0),
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;

    let active_bonds = bonds
        .active
        .iter()
        .map(|bond| {
            Ok(ReceivableFacts {
                id: bond.bond.id,
                label: Some(bond.bond.label.clone()),
                date: stored_date("maturity_date", &bond.bond.maturity_date)?,
                principal: bond.bond.principal,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;

    // 待定 — an unreceived coupon or dividend with no amount yet known.
    let mut pending_receipts: Vec<PendingReceiptFacts> = Vec::new();
    for bond in bonds.active.iter().chain(&bonds.matured) {
        for coupon in &bond.coupons {
            if coupon.received_amount.is_none() && coupon.expected.is_none() {
                pending_receipts.push(PendingReceiptFacts {
                    id: coupon.id,
                    kind: ReceiptKind::Coupon,
                    label: bond.bond.label.clone(),
                });
            }
        }
    }
    for dividend in &dividends.pending {
        if dividend.amount.is_none() {
            pending_receipts.push(PendingReceiptFacts {
                id: dividend.id,
                kind: ReceiptKind::Dividend,
                label: dividend.code.clone(),
            });
        }
    }

    let aia_next_pay: Vec<AiaNextPayFacts> = aia
        .policies
        .iter()
        .filter(|policy| !policy.policy.excluded && policy.policy.in_account)
        .map(|policy| {
            Ok(AiaNextPayFacts {
                id: policy.policy.id,
                label: policy.policy.label.clone(),
                next_pay_date: policy
                    .policy
                    .next_pay_date
                    .as_deref()
                    .map(|date| stored_date("next_pay_date", date))
                    .transpose()?,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;

    let cards = overview
        .semi_liquid
        .cash_rows
        .iter()
        .filter(|account| matches!(account.role, CashRole::Card))
        .map(|account| CardFacts {
            id: account.id,
            label: account.label.clone(),
            amount: account.amount,
        })
        .collect();

    let mut usd_exposures = Vec::new();
    if us_exposure {
        usd_exposures.push("美股".to_string());
    }
    if aia.policies.iter().any(|policy| {
        !policy.policy.excluded
            && (policy.policy.premium_usd > 0.0 || policy.policy.value_usd > 0.0)
    }) {
        usd_exposures.push("AIA".to_string());
    }
    let ibkr_usd_exposure = overview.ibkr.usd_cash.is_some_and(|cash| cash != 0.0);
    if ibkr_usd_exposure {
        usd_exposures.push("IBKR USD 現金".to_string());
    }
    // AIA is a USD exposure but is not part of 流動資產; only US stocks and
    // IBKR USD cash make the ref-check comparison unavailable without a rate.
    let ref_check_needs_usd_rate = us_exposure || ibkr_usd_exposure;

    let goal_etas = goal_eta_rows(&overview.goals)?;

    let invest_targets = overview
        .invest_targets
        .rows
        .iter()
        .map(|row| InvestTargetFacts {
            year: row.year,
            invested: row.invested,
            target: row.target,
            remain: row.remain,
        })
        .collect();

    // Forecast deliberately anchors an account-free book at zero. That
    // synthetic zero is not a cash-dip signal when the database is empty, but
    // any actual forecast input — including a manually planned row — is one.
    let has_forecast_input = forecast.bill_amount != crate::store::months::DEFAULT_BILL_AMOUNT
        || forecast.months.iter().any(|month| {
            month.salary.is_some()
                || month.spend.is_some()
                || month.deposit_finish != 0.0
                || month.cells.iter().any(|cell| {
                    !cell.plan_items.is_empty()
                        || !cell.placements.is_empty()
                        || !cell.trade_lines.is_empty()
                        || !cell.ibkr_lines.is_empty()
                })
        });
    let has_rule_source = has_forecast_input
        || !ctx.book.months().is_empty()
        || !overview.semi_liquid.cash_rows.is_empty()
        || markets.iter().any(|market| !market.stocks.is_empty())
        || !deposits.upcoming.is_empty()
        || !bonds.active.is_empty()
        || !aia.policies.is_empty()
        || !dividends.pending.is_empty();
    let forecast_cash = if has_rule_source {
        forecast
            .months
            .iter()
            .map(|month| {
                Ok(ForecastCashFacts {
                    month: stored_date("month", &month.month)?,
                    cash: month.cash,
                })
            })
            .collect::<Result<Vec<_>, StoreError>>()?
    } else {
        Vec::new()
    };

    let input = RulesInput {
        today,
        ref_check: (overview.rate.is_some() || !ref_check_needs_usd_rate)
            .then_some(overview.semi_liquid.vs_quarter_liquid),
        semi_liquid_total: overview.semi_liquid.total,
        semi_liquid_target: overview.semi_liquid_target,
        cards,
        usd_rate: overview.rate,
        usd_exposures,
        unreceived_deposits,
        active_bonds,
        aia_next_pay,
        pending_receipts,
        markets,
        forecast_cash,
        forecast_cash_red: forecast.cash_red_line,
        money_master: MoneyMasterFacts {
            coming_save: overview.money_master.coming_save,
            salary: overview.salary,
        },
        goal_etas,
        living_budget: overview.averages.living_budget,
        living_budget_floor: overview.averages.living_budget_floor,
        living_budget_low: overview.averages.living_budget_low,
        invest_targets,
    };

    Ok(AssessmentResponse {
        assessments: crate::calc::assess(&input),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc::{Assessment, AssessmentRefKind, Domain, Severity};
    use crate::db::connect_memory;
    use crate::test_support::*;
    use chrono::{Datelike, NaiveDate};
    use sqlx::SqlitePool;
    use std::collections::BTreeMap;

    /// The settings the two reads need, applied through the store patch.
    async fn seed_settings(pool: &SqlitePool, salary: f64) {
        let mut conn = pool.acquire().await.unwrap();
        crate::store::settings::SettingsPatch {
            salary: Some(Some(salary)),
            money_master_coming_save: Some(Some(1_000.0)),
            ..Default::default()
        }
        .apply(&mut conn)
        .await
        .unwrap();
        drop(conn);
    }

    /// One month row with the start/salary and the 調整+income items the
    /// trailing averages read.
    async fn seed_living_month(pool: &SqlitePool, month: &str, start_cash: f64) {
        seed_month(pool, month).await;
        sqlx::query("UPDATE month_stats SET start_cash = ?, salary = 900 WHERE month = ?")
            .bind(start_cash)
            .bind(month)
            .execute(pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO month_items (month, category, label, amount, created_at) \
             VALUES (?, 'adjustment', 'seeded adjust', 50000, '2026-01-01T00:00:00')",
        )
        .bind(month)
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO month_items (month, category, label, amount, created_at) \
             VALUES (?, 'income', 'seeded income', 70000, '2026-01-01T00:00:00')",
        )
        .bind(month)
        .execute(pool)
        .await
        .unwrap();
    }

    /// The stocks, cash, bonds, deposit, AIA and month rows the rule reads
    /// share, placed relative to today so every rule keeps its seed on any
    /// date: AIA pays in 5 days; the silver bond + SC-9999 stay past due; the
    /// marine bond stays active with a 待定 coupon; last year's heavy buy
    /// targets this year's 投資目標; the month rows end on the current month.
    async fn seed_base(pool: &SqlitePool) {
        let today = crate::store::today();
        let this_year = today.year();
        let last_year = this_year - 1;
        let current_month = this_month();
        let completed_month = current_month
            .checked_sub_months(chrono::Months::new(1))
            .expect("a month before the current one");
        seed_settings(pool, 900.0).await;
        seed_bank(pool, "HS", 10_000.0, IsDefault::Yes).await;
        seed_card(pool, "信用卡", -3_250.5).await;
        seed_matured_deposit(pool).await;
        seed_matured_bond(pool).await;

        // An active bond with a 待定 coupon (no rate fixed, no amount) —
        // maturing three years out, the coupon three months out.
        let marine = sqlx::query_scalar::<_, i64>(
            "INSERT INTO bonds (label, principal, maturity_date, sort_order, created_at, \
             updated_at) VALUES ('marine bond', 10000, ?, 2, 'x', 'x') \
             RETURNING id",
        )
        .bind((today + chrono::Duration::days(1_095)).to_string())
        .fetch_one(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO bond_coupons (bond_id, pay_date, created_at, updated_at) \
             VALUES (?, ?, 'x', 'x')",
        )
        .bind(marine)
        .bind((today + chrono::Duration::days(90)).to_string())
        .execute(pool)
        .await
        .unwrap();

        // AIA policy paying in five days, counted in and in account.
        let due = (today + chrono::Duration::days(5)).to_string();
        sqlx::query(
            "INSERT INTO aia_policies (label, next_pay_date, premium_usd, value_usd, \
             excluded, in_account, sort_order, created_at, updated_at) \
             VALUES ('年金 - 2024', ?, 1000, 20000, 0, 1, 1, 'x', 'x')",
        )
        .bind(due)
        .execute(pool)
        .await
        .unwrap();

        // The calendar dates the seeds share: last year's June (the heavy buy
        // and the month row) and this year's January and February.
        let last_june = format!("{last_year}-06-01");
        let this_jan = format!("{this_year}-01-01");
        let this_feb = format!("{this_year}-02-01");

        // HK: last year's heavy buy (which targets this year's 投資目標), a
        // buy this year, a loser priced, an active winner, and an unpriced
        // stock.
        let heavy = seed_priced_stock(pool, "HK", "03988", 13.0).await;
        add_hk_buy(pool, heavy, &last_june, 40_000.0, 200_000.0).await;
        add_hk_buy(pool, heavy, &this_jan, 1_000.0, 10_030.0).await;
        let loser = seed_priced_stock(pool, "HK", "00005", 10.0).await;
        add_hk_buy(pool, loser, &this_feb, 1_000.0, 77_000.0).await;
        let unpriced = seed_stock(pool, "HK", "99999").await;
        add_hk_buy(pool, unpriced, &this_jan, 100.0, 1_000.0).await;

        // US: a holding without a price (the fx rule's 美股 exposure).
        let goog = seed_stock(pool, "US", "GOOG").await;
        add_hk_buy(pool, goog, &this_jan, 10.0, 5_000.0).await;

        // Month rows ending on the current month: the completed one before it
        // carries the trailing averages (the current month closes its
        // end-cash chain), and last year's row is what gives last year a
        // year-review row, so this year's target chains off last year's
        // invested.
        seed_living_month(pool, &last_june, 900.0).await;
        seed_living_month(pool, &completed_month.to_string(), 10_000.0).await;
        seed_living_month(pool, &current_month.to_string(), 900.0).await;
    }

    /// HK stock value creates a real semi-liquid shortfall without any USD input.
    async fn seed_hk_shortfall(pool: &SqlitePool) {
        seed_bank(pool, "HS", 1_000.0, IsDefault::Yes).await;
        let hk = seed_priced_stock(pool, "HK", "03988", 10.0).await;
        add_buy(pool, hk, 1_000.0, 10_000.0).await;
    }

    fn key_of<'a>(results: &'a [Assessment], rule_key: &str) -> Option<&'a Assessment> {
        results
            .iter()
            .find(|assessment| assessment.rule_key == rule_key)
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one deliberate table of complete per-rule envelope expectations"
    )]
    fn assert_seeded_envelope(assessment: &Assessment, domain: Domain, severity: Severity) {
        let key = assessment.rule_key.as_str();
        assert_eq!(assessment.domain, domain, "{key} domain");
        assert_eq!(assessment.severity, severity, "{key} severity");
        assert!(!assessment.text.is_empty(), "{key} text");
        assert!(
            assessment.figures.values().all(|figure| figure.is_finite()),
            "{key} figures are finite"
        );
        assert!(
            assessment
                .refs
                .iter()
                .all(|reference| !reference.label.is_empty()),
            "{key} refs have labels"
        );

        match key {
            "cash.card_outstanding" => {
                assert_eq!(
                    assessment.text,
                    "信用卡仍欠 HK$3,250.50，留意簽帳至發薪日找清。"
                );
                assert_eq!(
                    assessment.figures,
                    BTreeMap::from([("owed".to_string(), 3_250.5)])
                );
                assert_eq!(assessment.refs.len(), 1);
                assert_eq!(assessment.refs[0].kind, AssessmentRefKind::CashAccount);
                assert!(assessment.refs[0].id.is_some());
                assert_eq!(assessment.refs[0].label, "信用卡");
            }
            "cash.fx_unset" => {
                assert_eq!(
                    assessment.text,
                    "未設定 USD→HKD 匯率，美股、AIA 的金額未能以 HKD 顯示。"
                );
                assert!(assessment.figures.is_empty());
                assert_eq!(assessment.refs, Vec::new());
            }
            "receivables.matured_unreceived" => {
                assert_eq!(
                    assessment.text,
                    "有 2 筆已到期未收（定期／債券）合共 HK$160,000.00，盡快安排收訖。"
                );
                assert_eq!(
                    assessment.figures,
                    BTreeMap::from([
                        ("count".to_string(), 2.0),
                        ("principal".to_string(), 160_000.0),
                    ])
                );
                assert_eq!(assessment.refs.len(), 2);
                assert_eq!(assessment.refs[0].kind, AssessmentRefKind::Deposit);
                assert_eq!(assessment.refs[0].label, "SC-9999");
                assert_eq!(assessment.refs[1].kind, AssessmentRefKind::Bond);
                assert_eq!(assessment.refs[1].label, "silver bond");
                assert!(
                    assessment
                        .refs
                        .iter()
                        .all(|reference| reference.id.is_some())
                );
            }
            "receivables.aia_next_pay" => {
                let due = crate::store::today() + chrono::Duration::days(5);
                assert_eq!(
                    assessment.text,
                    format!("AIA 保單 年金 - 2024 將於 {due} 繳費。")
                );
                assert!(assessment.figures.is_empty());
                assert_eq!(assessment.refs.len(), 1);
                assert_eq!(assessment.refs[0].kind, AssessmentRefKind::AiaPolicy);
                assert!(assessment.refs[0].id.is_some());
                assert_eq!(assessment.refs[0].label, "年金 - 2024");
            }
            "receivables.pending_unknown" => {
                assert_eq!(
                    assessment.text,
                    "以下應收金額仍未定：marine bond 的票面息。"
                );
                assert_eq!(
                    assessment.figures,
                    BTreeMap::from([("count".to_string(), 1.0)])
                );
                assert_eq!(assessment.refs.len(), 1);
                assert_eq!(assessment.refs[0].kind, AssessmentRefKind::Coupon);
                assert!(assessment.refs[0].id.is_some());
                assert_eq!(assessment.refs[0].label, "marine bond");
            }
            "stocks.concentration" => {
                assert_eq!(
                    assessment.text,
                    "港股 中 03988 市值佔 98.158%，高於 20.000% 集中線，留意單一持倉風險。"
                );
                assert_eq!(
                    assessment.figures,
                    BTreeMap::from([
                        ("share".to_string(), 533_000.0 / 543_000.0),
                        ("threshold".to_string(), 0.2),
                    ])
                );
                assert_eq!(assessment.refs.len(), 1);
                assert_eq!(assessment.refs[0].kind, AssessmentRefKind::Stock);
                assert_eq!(assessment.refs[0].id, None);
                assert_eq!(assessment.refs[0].label, "03988");
            }
            "stocks.unrealized_worst" => {
                assert_eq!(
                    assessment.text,
                    "港股 未實現最差：00005 -87.013%，留意倉位安排。"
                );
                assert_eq!(
                    assessment.figures,
                    BTreeMap::from([("worst".to_string(), 10_000.0 / 77_000.0 - 1.0)])
                );
                assert_eq!(assessment.refs.len(), 1);
                assert_eq!(assessment.refs[0].kind, AssessmentRefKind::Stock);
                assert_eq!(assessment.refs[0].id, None);
                assert_eq!(assessment.refs[0].label, "00005");
            }
            "stocks.unrealized_best" => {
                assert_eq!(
                    assessment.text,
                    "港股 未實現最佳：03988 +153.773%，目前表現最好。"
                );
                assert_eq!(
                    assessment.figures,
                    BTreeMap::from([("best".to_string(), 533_000.0 / 210_030.0 - 1.0)])
                );
                assert_eq!(assessment.refs.len(), 1);
                assert_eq!(assessment.refs[0].kind, AssessmentRefKind::Stock);
                assert_eq!(assessment.refs[0].id, None);
                assert_eq!(assessment.refs[0].label, "03988");
            }
            "stocks.excluded_count" => {
                assert_eq!(assessment.refs.len(), 1);
                assert_eq!(assessment.refs[0].kind, AssessmentRefKind::Stock);
                assert_eq!(assessment.refs[0].id, None);
                let (market, code) = match assessment.refs[0].label.as_str() {
                    "99999" => ("港股", "99999"),
                    "GOOG" => ("美股", "GOOG"),
                    other => panic!("unexpected excluded stock {other}"),
                };
                assert_eq!(
                    assessment.text,
                    format!("有 1 隻{market}股票未設現價，未計入市值：{code}。")
                );
                assert_eq!(
                    assessment.figures,
                    BTreeMap::from([("count".to_string(), 1.0)])
                );
            }
            "cashflow.forecast_cash_low" => {
                assert!(
                    assessment
                        .text
                        .starts_with("預測有 7 個月份活期低於紅線 HK$20,000.00（"),
                    "{}",
                    assessment.text
                );
                assert!(
                    assessment.text.contains("），最低 −HK$"),
                    "{}",
                    assessment.text
                );
                assert_eq!(assessment.figures.len(), 3);
                assert_eq!(assessment.figures["low_months"], 7.0);
                assert!(assessment.figures["lowest"] < 0.0);
                assert_eq!(assessment.figures["threshold"], 20_000.0);
                assert_eq!(assessment.refs, Vec::new());
            }
            "cashflow.money_master_gap" => {
                assert_eq!(
                    assessment.text,
                    "Money Master 的每月應存 HK$1,000.00 已高於薪金 HK$900.00。"
                );
                assert_eq!(
                    assessment.figures,
                    BTreeMap::from([
                        ("coming_save".to_string(), 1_000.0),
                        ("salary".to_string(), 900.0),
                    ])
                );
                assert_eq!(assessment.refs, Vec::new());
            }
            "goals.living_budget_red" => {
                assert_eq!(
                    assessment.text,
                    "生活預算 HK$53,500.00 已高出紅線 HK$11,159.25，留意開支。"
                );
                assert_eq!(
                    assessment.figures,
                    BTreeMap::from([
                        ("budget".to_string(), 53_500.0),
                        ("floor".to_string(), 11_159.248_5),
                    ])
                );
                assert_eq!(assessment.refs, Vec::new());
            }
            "goals.invest_target_pace" => {
                assert_eq!(
                    assessment.text,
                    format!(
                        "{} 年投資目標 HK$200,000.00，已投入 HK$88,030.00，尚差 HK$111,970.00。",
                        crate::store::today().year()
                    )
                );
                assert_eq!(
                    assessment.figures,
                    BTreeMap::from([
                        ("target".to_string(), 200_000.0),
                        ("invested".to_string(), 88_030.0),
                        ("remain".to_string(), 111_970.0),
                    ])
                );
                assert_eq!(assessment.refs, Vec::new());
            }
            other => panic!("unexpected seeded rule {other}"),
        }
    }

    #[tokio::test]
    async fn every_rate_independent_rule_fires_with_the_envelope() {
        let pool = connect_memory().await.expect("memory db");
        seed_base(&pool).await;

        let response = build(&pool).await.expect("assessments");
        let results = &response.assessments;

        // Thirteen rules fire on this seed. `cash.ref_check` stays quiet
        // because USD figures lack a rate; `goals.eta_after_target` has no
        // stored goal behind schedule. Their envelopes are pinned separately.
        for (rule_key, domain, severity) in [
            ("cash.card_outstanding", Domain::Liquidity, Severity::Watch),
            ("cash.fx_unset", Domain::Liquidity, Severity::Watch),
            (
                "receivables.matured_unreceived",
                Domain::Receivables,
                Severity::ActionNeeded,
            ),
            (
                "receivables.aia_next_pay",
                Domain::Receivables,
                Severity::Watch,
            ),
            (
                "receivables.pending_unknown",
                Domain::Receivables,
                Severity::Watch,
            ),
            (
                "stocks.concentration",
                Domain::Stocks,
                Severity::ActionNeeded,
            ),
            ("stocks.unrealized_worst", Domain::Stocks, Severity::Watch),
            ("stocks.unrealized_best", Domain::Stocks, Severity::Positive),
            ("stocks.excluded_count", Domain::Stocks, Severity::Watch),
            (
                "cashflow.forecast_cash_low",
                Domain::CashFlow,
                Severity::ActionNeeded,
            ),
            (
                "cashflow.money_master_gap",
                Domain::CashFlow,
                Severity::Watch,
            ),
            ("goals.living_budget_red", Domain::Goals, Severity::Watch),
            ("goals.invest_target_pace", Domain::Goals, Severity::Watch),
        ] {
            let fired: Vec<&Assessment> = results
                .iter()
                .filter(|assessment| assessment.rule_key == rule_key)
                .collect();
            assert!(!fired.is_empty(), "{rule_key} fired");
            for assessment in fired {
                assert_seeded_envelope(assessment, domain, severity);
            }
        }
        assert!(key_of(results, "cash.ref_check").is_none());
        assert!(key_of(results, "goals.eta_after_target").is_none());

        // Display order: severity ascending, domain ascending within it.
        for pair in results.windows(2) {
            assert!(
                (pair[0].severity, pair[0].domain) <= (pair[1].severity, pair[1].domain),
                "{} must not precede {}",
                pair[0].rule_key,
                pair[1].rule_key
            );
        }
    }

    #[tokio::test]
    async fn eta_after_target_fires_with_a_rate_and_a_goal_set() {
        let pool = connect_memory().await.expect("memory db");
        seed_base(&pool).await;
        sqlx::query(
            "INSERT INTO fx_rates (currency, rate_to_hkd, updated_at) VALUES ('USD', 7.8, 'x')",
        )
        .execute(&pool)
        .await
        .unwrap();
        let mut conn = pool.acquire().await.unwrap();
        crate::store::settings::SettingsPatch {
            goal1_amount: Some(Some(2_000_000.0)),
            goal1_target_date: Some(Some("2020-01-01".to_string())),
            ..Default::default()
        }
        .apply(&mut conn)
        .await
        .unwrap();
        drop(conn);

        let response = build(&pool).await.expect("assessments");
        let eta = key_of(&response.assessments, "goals.eta_after_target")
            .expect("1st goal behind schedule");
        assert_eq!(eta.domain, Domain::Goals);
        assert_eq!(eta.severity, Severity::ActionNeeded);
        // The 預測日期 is derived from today, so only the sentence's shape is
        // stable here — never its absolute date or month count.
        assert!(
            eta.text.starts_with("1st 目標的預測日期 "),
            "the milestone sentence: {}",
            eta.text
        );
        assert!(
            eta.text.contains("已晚於目標日期 2020-01-01（遲 "),
            "the milestone sentence: {}",
            eta.text
        );
        assert!(
            eta.text.ends_with(" 個月）。"),
            "the milestone sentence: {}",
            eta.text
        );
        let late_months: u32 = eta
            .text
            .split_once("（遲 ")
            .and_then(|(_, rest)| rest.split_once(" 個月）"))
            .and_then(|(months, _)| months.parse().ok())
            .expect("a whole month count in the sentence");
        assert!(
            late_months >= 1,
            "late months: {late_months} in {}",
            eta.text
        );
        assert!(eta.figures.is_empty());
        assert_eq!(eta.refs, Vec::new());
    }

    /// The four goal rows take the four advice names in 總覽 order; swapping
    /// any two names in `goal_eta_rows` fails here.
    #[test]
    fn goal_eta_rows_name_each_goal_the_advice_does() {
        let milestone = |target_date: &str| GoalMilestone {
            target_date: Some(target_date.to_string()),
            ..Default::default()
        };
        let goals = OverviewGoals {
            milestones: vec![milestone("2020-01-01"), milestone("2021-01-01")],
            third: FormulaGoal {
                target_date: Some("2022-01-01".to_string()),
                ..Default::default()
            },
            final_goal: FormulaGoal {
                target_date: Some("2023-01-01".to_string()),
                ..Default::default()
            },
            ..Default::default()
        };

        let rows = goal_eta_rows(&goals).expect("goal rows");
        let named: Vec<(GoalName, Option<NaiveDate>)> =
            rows.iter().map(|row| (row.name, row.target_date)).collect();
        let date = |raw: &str| Some(NaiveDate::parse_from_str(raw, "%Y-%m-%d").unwrap());
        assert_eq!(
            named,
            vec![
                (GoalName::One, date("2020-01-01")),
                (GoalName::Two, date("2021-01-01")),
                (GoalName::Three, date("2022-01-01")),
                (GoalName::Final, date("2023-01-01")),
            ]
        );
    }

    /// Three policies sharing a near due date: only the counted one fires —
    /// the spec's `excluded/in_account` scenario.
    #[tokio::test]
    async fn excluded_and_out_of_account_policies_stay_quiet_on_next_pay() {
        let pool = connect_memory().await.expect("memory db");
        let due = (crate::store::today() + chrono::Duration::days(5)).to_string();
        for (label, excluded, in_account) in [
            ("已剔除單", 1, 1),    // excluded — never fires
            ("未入賬單", 0, 0),    // out of account — never fires
            ("年金 - 2024", 0, 1), // the counted control
        ] {
            sqlx::query(
                "INSERT INTO aia_policies (label, next_pay_date, premium_usd, value_usd, \
                 excluded, in_account, sort_order, created_at, updated_at) \
                 VALUES (?, ?, 1000, 20000, ?, ?, 1, 'x', 'x')",
            )
            .bind(label)
            .bind(&due)
            .bind(excluded)
            .bind(in_account)
            .execute(&pool)
            .await
            .unwrap();
        }

        let response = build(&pool).await.expect("assessments");
        let fired: Vec<&str> = response
            .assessments
            .iter()
            .filter(|assessment| assessment.rule_key == "receivables.aia_next_pay")
            .map(|assessment| assessment.text.as_str())
            .collect();
        assert_eq!(
            fired,
            vec![format!("AIA 保單 年金 - 2024 將於 {due} 繳費。")],
            "only the counted policy fires at the shared near date"
        );
    }

    /// A card settling between two calls: the second read reflects it, and
    /// neither call persists or mutates anything.
    #[tokio::test]
    async fn the_read_is_live_and_writes_nothing() {
        let pool = connect_memory().await.expect("memory db");
        let id = seed_card(&pool, "信用卡", -1_000.0).await;
        let rows_before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM cash_accounts")
            .fetch_one(&pool)
            .await
            .unwrap();

        let first = build(&pool).await.expect("first assessments");
        assert!(key_of(&first.assessments, "cash.card_outstanding").is_some());

        sqlx::query("UPDATE cash_accounts SET amount = 0 WHERE id = ?")
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
        let second = build(&pool).await.expect("second assessments");
        assert!(key_of(&second.assessments, "cash.card_outstanding").is_none());

        // No side effects: the reads left the seeded card row in place.
        let rows_after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM cash_accounts")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(rows_after, rows_before);
    }

    #[tokio::test]
    async fn empty_database_is_all_clear() {
        let pool = connect_memory().await.expect("memory db");
        let response = build(&pool).await.expect("assessments");
        assert_eq!(response.assessments, Vec::new());
    }

    #[tokio::test]
    async fn forecast_items_alone_keep_the_low_cash_assessment() {
        let pool = connect_memory().await.expect("memory db");
        let first = crate::service::months::live_from();
        crate::service::forecast::create_item(
            &pool,
            &first.to_string(),
            &crate::models::NewForecastItem {
                kind: crate::models::ForecastItemKind::Other,
                amount: -30_000.0,
                return_month: None,
                note: None,
            },
        )
        .await
        .expect("forecast item");

        let response = build(&pool).await.expect("assessments");
        let assessment = key_of(&response.assessments, "cashflow.forecast_cash_low")
            .expect("a forecast item is a real cash-flow input");
        assert!(assessment.text.contains(&first.format("%Y-%m").to_string()));
    }

    #[tokio::test]
    async fn aia_only_usd_exposure_does_not_hide_a_computable_ref_check() {
        let pool = connect_memory().await.expect("memory db");
        seed_hk_shortfall(&pool).await;
        sqlx::query(
            "INSERT INTO aia_policies (label, premium_usd, value_usd, excluded, in_account, \
             sort_order, created_at, updated_at) \
             VALUES ('年金 - 2024', 1000, 20000, 0, 1, 1, 'x', 'x')",
        )
        .execute(&pool)
        .await
        .unwrap();

        let response = build(&pool).await.expect("assessments");
        let fx = key_of(&response.assessments, "cash.fx_unset").expect("AIA needs the FX rate");
        assert_eq!(fx.text, "未設定 USD→HKD 匯率，AIA 的金額未能以 HKD 顯示。");
        let ref_check = key_of(&response.assessments, "cash.ref_check")
            .expect("AIA is outside liquid assets, so ref check remains computable");
        assert!(ref_check.figures["shortfall"] > 0.0);
    }

    #[tokio::test]
    async fn negative_ibkr_usd_cash_is_an_fx_exposure_and_hides_ref_check() {
        let pool = connect_memory().await.expect("memory db");
        seed_hk_shortfall(&pool).await;
        set_broker_cash(&pool, crate::models::Currency::Usd, -50.0).await;

        let response = build(&pool).await.expect("assessments");
        let fx = key_of(&response.assessments, "cash.fx_unset")
            .expect("a USD debit balance still needs conversion");
        assert_eq!(
            fx.text,
            "未設定 USD→HKD 匯率，IBKR USD 現金 的金額未能以 HKD 顯示。"
        );
        assert!(key_of(&response.assessments, "cash.ref_check").is_none());
    }

    #[tokio::test]
    async fn pending_coupon_on_a_received_bond_still_fires() {
        let pool = connect_memory().await.expect("memory db");
        let bond = seed_matured_bond(&pool).await;
        let coupon = sqlx::query_scalar::<_, i64>(
            "INSERT INTO bond_coupons (bond_id, pay_date, created_at, updated_at) \
             VALUES (?, '2020-06-01', 'x', 'x') RETURNING id",
        )
        .bind(bond)
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query("UPDATE bonds SET received_at = '2026-01-01' WHERE id = ?")
            .bind(bond)
            .execute(&pool)
            .await
            .unwrap();

        let response = build(&pool).await.expect("assessments");
        let pending = key_of(&response.assessments, "receivables.pending_unknown")
            .expect("principal receipt does not settle an unknown coupon");
        assert_eq!(pending.text, "以下應收金額仍未定：silver bond 的票面息。");
        assert_eq!(pending.refs[0].id, Some(coupon));
    }

    #[tokio::test]
    async fn hk_holdings_alone_keep_forecast_cash_without_fx_unset() {
        let pool = connect_memory().await.expect("memory db");
        let stock = seed_priced_stock(&pool, "HK", "03988", 10.0).await;
        add_buy(&pool, stock, 100.0, 1_000.0).await;

        let response = build(&pool).await.expect("assessments");
        assert!(key_of(&response.assessments, "cash.fx_unset").is_none());
        assert!(
            key_of(&response.assessments, "cashflow.forecast_cash_low").is_some(),
            "a non-empty database keeps the forecast's zero cash figures"
        );
    }

    #[tokio::test]
    async fn ref_check_stays_quiet_while_usd_figures_lack_a_rate() {
        let pool = connect_memory().await.expect("memory db");
        seed_bank(&pool, "HS", 1_000.0, IsDefault::Yes).await;
        let hk = seed_priced_stock(&pool, "HK", "03988", 10.0).await;
        add_buy(&pool, hk, 1_000.0, 10_000.0).await;
        let us = seed_stock(&pool, "US", "GOOG").await;
        add_buy(&pool, us, 10.0, 5_000.0).await;

        let response = build(&pool).await.expect("assessments");
        assert!(key_of(&response.assessments, "cash.fx_unset").is_some());
        assert!(key_of(&response.assessments, "cash.ref_check").is_none());

        sqlx::query(
            "INSERT INTO fx_rates (currency, rate_to_hkd, updated_at) VALUES ('USD', 7.8, 'x')",
        )
        .execute(&pool)
        .await
        .unwrap();
        let priced = build(&pool).await.expect("assessments with USD rate");
        assert!(key_of(&priced.assessments, "cash.fx_unset").is_none());
        let ref_check = key_of(&priced.assessments, "cash.ref_check").expect("ref check fired");
        assert_eq!(ref_check.domain, Domain::Liquidity);
        assert_eq!(ref_check.severity, Severity::ActionNeeded);
        assert!(ref_check.text.starts_with("半流動資金 HK$"));
        assert!(ref_check.text.contains("，未達目標 HK$"));
        assert!(
            ref_check
                .text
                .contains("（流動資產的 25.000%）—— 需補回 HK$")
        );
        assert!(ref_check.text.ends_with('。'));
        assert_eq!(ref_check.figures.len(), 4);
        assert!(ref_check.figures["shortfall"] > 0.0);
        assert_eq!(
            ref_check.figures["target"],
            ref_check.figures["semi_liquid"] + ref_check.figures["shortfall"]
        );
        assert_eq!(ref_check.figures["target_ratio"], 0.25);
        assert_eq!(ref_check.refs, Vec::new());
    }

    #[tokio::test]
    async fn concentration_uses_only_active_stocks_in_its_denominator() {
        let pool = connect_memory().await.expect("memory db");
        let active = seed_priced_stock(&pool, "HK", "03988", 10.0).await;
        add_buy(&pool, active, 100.0, 1_000.0).await;
        let hidden = seed_inactive_stock(&pool, "HK", "00005").await;
        sqlx::query("UPDATE stocks SET manual_price = 10 WHERE id = ?")
            .bind(hidden)
            .execute(&pool)
            .await
            .unwrap();
        add_buy(&pool, hidden, 900.0, 9_000.0).await;

        let response = build(&pool).await.expect("assessments");
        let assessment = key_of(&response.assessments, "stocks.concentration")
            .expect("the sole active holding is 100% of the active market");
        assert_eq!(assessment.refs[0].label, "03988");
        assert_eq!(assessment.figures["share"], 1.0);
    }

    #[tokio::test]
    async fn priced_zero_holding_stocks_are_not_missing_price_assessments() {
        let pool = connect_memory().await.expect("memory db");
        seed_priced_stock(&pool, "HK", "03988", 10.0).await;

        let response = build(&pool).await.expect("assessments");
        assert!(key_of(&response.assessments, "stocks.excluded_count").is_none());
    }
}
