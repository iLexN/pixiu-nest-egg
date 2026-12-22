//! The dividend write seam: create freezes the holding/cost snapshots, and
//! the PATCH transition owns the merge (stock resolution, snapshot refresh,
//! gross↔net tax resolution, un-receive tax clearing, the 現價 snapshot on
//! 收訖), the row update, the receipt credit/reversal, and the `div:<id>`
//! month item.

use chrono::Datelike;
use serde::Serialize;
use sqlx::SqlitePool;

use crate::calc::{
    DividendFacts, DividendInput, DividendYearRollup, FieldError, dividend_year_rollups,
    history_years, holdings_snapshot, net_from_gross, validate_dividend,
};
use crate::models::{Currency, Dividend, DividendPatch, Market, NewDividend};
use crate::patch::{merge_num, merge_text};
use crate::service::months::candidates;
use crate::service::{ServiceError, cash_movement, stocks};
use crate::store::{StoreError, dividends, now_timestamp, today};

/// The credit currency a dividend banks in: HK stocks credit HKD, US stocks
/// land in the USD (IBKR) account.
fn credit_currency(market: Market) -> Currency {
    match market {
        Market::Hk => Currency::Hkd,
        Market::Us => Currency::Usd,
    }
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct DividendSummaryResponse {
    /// The date the response was generated.
    pub today: String,
    /// Pending dividends (no received amount), earliest pay date first.
    pub pending: Vec<Dividend>,
    /// Per-year totals of received amounts, with a per-stock breakdown.
    pub years: Vec<DividendYearRollup>,
    /// Distinct pay-date years in the data plus the current year.
    pub history_years: Vec<i32>,
}

/// The 派息 page read model — every figure derived from the stored dividends
/// on each read. `market` restricts to one market; `None` covers both.
pub async fn summary(
    pool: &SqlitePool,
    market: Option<Market>,
) -> Result<DividendSummaryResponse, StoreError> {
    let today = today();
    let all = dividends::list_for_market(pool, market).await?;
    let facts: Vec<DividendFacts<'_>> = all
        .iter()
        .map(dividends::facts_of)
        .collect::<Result<_, _>>()?;

    let pending: Vec<Dividend> = all
        .iter()
        .filter(|dividend| dividend.received_amount.is_none())
        .cloned()
        .collect();

    Ok(DividendSummaryResponse {
        today: today.to_string(),
        pending,
        years: dividend_year_rollups(&facts),
        history_years: history_years(facts.iter().map(|fact| fact.pay_date.year()), today),
    })
}

/// Derive the point-in-time snapshots for a stock as of a pay date. The
/// callers own the date parse — a request `pay_date` validates, a stored
/// one is `stored_date`/`Corrupt` (ADR-0005).
async fn derive_snapshots(
    pool: &SqlitePool,
    stock_id: i64,
    as_of: chrono::NaiveDate,
) -> Result<(f64, f64), ServiceError> {
    let facts = dividends::dated_trade_facts(pool, stock_id).await?;
    Ok(holdings_snapshot(&facts, as_of))
}

/// A `pay_date` supplied by the request: `YYYY-MM-DD` or a `FieldError`.
fn request_pay_date(raw: &str) -> Result<chrono::NaiveDate, ServiceError> {
    chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d").map_err(|_| {
        ServiceError::Validation(vec![FieldError::new(
            "pay_date",
            "派息日 must be a calendar date in YYYY-MM-DD form",
        )])
    })
}

/// Create a dividend: resolve the stock, freeze the holding/cost snapshots
/// (explicit values win over the trade-derived ones, per field), validate
/// and insert. Returns the stored row.
pub async fn create(pool: &SqlitePool, body: &NewDividend) -> Result<Dividend, ServiceError> {
    let (stock_id, _market) =
        stocks::resolve_field(pool, body.stock_id, body.market, body.code.as_deref()).await?;

    // Snapshots come from the request when given, else from trades on or
    // before the pay date — the values are then frozen on the record.
    let (shares_held, buy_cost) =
        if let (Some(shares), Some(cost)) = (body.shares_held, body.buy_cost) {
            (shares, cost)
        } else {
            let (shares, cost) =
                derive_snapshots(pool, stock_id, request_pay_date(&body.pay_date)?).await?;
            (
                body.shares_held.unwrap_or(shares),
                body.buy_cost.unwrap_or(cost),
            )
        };

    let validated = validate_dividend(&DividendInput {
        pay_date: &body.pay_date,
        per_share: body.per_share,
        shares_held: Some(shares_held),
        buy_cost: Some(buy_cost),
        estimated_amount: body.estimated_amount,
        received_amount: None,
        received_price: None,
        withholding_tax: None,
        gross_amount: None,
    })
    .map_err(ServiceError::Validation)?;

    let id = dividends::insert_dividend(pool, stock_id, &validated, body.note.as_deref()).await?;
    Ok(dividends::load_one(pool, id).await?)
}

/// The dividend PATCH transition: load, merge, validate, then one
/// transaction — the row update plus the (`received_amount` before, after)
/// pair driving credit vs reversal and the `div:<id>` month item.
/// `Err(NotFound)` while `id` names no dividend. Returns the reloaded row.
#[expect(
    clippy::too_many_lines,
    reason = "one merge/validate/transition sequence; splitting it would scatter the receipt logic"
)]
pub async fn update(
    pool: &SqlitePool,
    id: i64,
    patch: &DividendPatch,
) -> Result<Dividend, ServiceError> {
    let existing = dividends::load_one(pool, id).await?;

    let (stock_id, market) = match patch.stock_id {
        Some(stock_id) => stocks::resolve_field(pool, Some(stock_id), None, None).await?,
        None => (existing.stock_id, existing.market),
    };
    let pay_date = patch.pay_date.clone().unwrap_or(existing.pay_date);

    // Snapshot fields: explicit patch values win; `refresh_snapshots`
    // re-derives from trades; otherwise the stored snapshots stay frozen.
    let (shares_held, buy_cost) = if patch.refresh_snapshots {
        // A patch-supplied date is request input; the stored one is
        // `stored_date`/`Corrupt` per ADR-0005.
        let as_of = match &patch.pay_date {
            Some(raw) => request_pay_date(raw)?,
            // `pay_date` is the stored `existing.pay_date` on this arm.
            None => crate::store::stored_date("pay_date", &pay_date)?,
        };
        let (shares, cost) = derive_snapshots(pool, stock_id, as_of).await?;
        (Some(shares), Some(cost))
    } else {
        (
            merge_num(patch.shares_held, existing.shares_held),
            merge_num(patch.buy_cost, existing.buy_cost),
        )
    };

    if patch.gross_amount.is_some() && patch.received_amount.is_some() {
        return Err(ServiceError::Validation(vec![FieldError::new(
            "gross_amount",
            "supply 派息 or 實收派息, not both",
        )]));
    }

    // Gross input resolves to the net amount before the merge/validate/transition
    // logic; the stored tax wins over a request that omits it.
    let mut withholding_tax = merge_num(patch.withholding_tax, existing.withholding_tax);
    let received_amount = match patch.gross_amount {
        Some(gross) => Some(net_from_gross(gross, withholding_tax)),
        None => merge_num(patch.received_amount, existing.received_amount),
    };
    // Un-receive clears the tax too, so a re-receive starts clean.
    if existing.received_amount.is_some() && received_amount.is_none() {
        withholding_tax = None;
    }
    let mut received_price = merge_num(patch.received_price, existing.received_price);
    // 收訖 with no price supplied snapshots the stock's current 現價;
    // clearing the price on an already-received record stays cleared.
    if existing.received_amount.is_none() && received_amount.is_some() && received_price.is_none() {
        received_price = crate::store::stocks::manual_price(pool, stock_id).await?;
    }
    let note = merge_text(patch.note.clone(), existing.note);

    let validated = validate_dividend(&DividendInput {
        pay_date: &pay_date,
        per_share: merge_num(patch.per_share, existing.per_share),
        shares_held,
        buy_cost,
        estimated_amount: merge_num(patch.estimated_amount, existing.estimated_amount),
        received_amount,
        received_price,
        withholding_tax,
        gross_amount: patch.gross_amount,
    })
    .map_err(ServiceError::Validation)?;

    // A received amount can't be edited in place: the credit and month item
    // would keep describing the old amount. The correction path is clearing
    // the receipt first, then re-receiving. A bit-identical resubmission is a
    // no-op and stays legal — received rows remain editable otherwise.
    if let (Some(before), Some(after)) = (existing.received_amount, validated.received_amount) {
        #[expect(
            clippy::float_cmp,
            reason = "validation rejects non-finite input; an exact resubmission is a no-op"
        )]
        if before != after {
            return Err(ServiceError::Validation(vec![FieldError::new(
                "received_amount",
                "clear 實收派息 before correcting a received amount",
            )]));
        }
    }

    let now = now_timestamp();
    let mut tx = pool.begin().await.map_err(StoreError::from)?;
    // Zero rows means the receipt changed since `existing` was loaded — a
    // concurrent receive or clearing; the rollback undoes any cash movement
    // this transaction already made on the stale basis.
    if dividends::update_dividend(
        &mut tx,
        id,
        stock_id,
        &validated,
        note,
        &now,
        existing.received_amount,
    )
    .await?
        == 0
    {
        return Err(ServiceError::Conflict(format!(
            "dividend {id} receipt changed; retry"
        )));
    }

    // 收訖: received_amount NULL → set banks the amount (HK → the chosen or
    // default HKD account; US → the chosen or default USD/IBKR account) and
    // records the div:<id> month item — the HK-only rule lives in the
    // loader, which returns no event for US. Clearing received_amount
    // reverses the credit and retires the item in whichever month it sits.
    // Some → Some is always the unchanged amount here: a change was rejected
    // above, so no cash movement is due.
    match (existing.received_amount, validated.received_amount) {
        (None, Some(amount)) => {
            let credit = cash_movement::credit(
                &mut tx,
                credit_currency(market),
                amount,
                patch
                    .bank_in
                    .map_or(cash_movement::BankIn::Bank, cash_movement::BankIn::from),
                patch.account_id,
                &now,
            )
            .await?;
            dividends::set_credit(&mut tx, id, credit).await?;
            candidates::record(&mut tx, candidates::WriteCandidateKey::Div(id)).await?;
        }
        (Some(_), None) => {
            candidates::unrecord(&mut tx, candidates::WriteCandidateKey::Div(id), &now).await?;
            dividends::set_credit(&mut tx, id, None).await?;
        }
        (None, None) | (Some(_), Some(_)) => {}
    }
    tx.commit().await?;

    Ok(dividends::load_one(pool, id).await?)
}

/// Delete a dividend in one transaction: reverse any recorded credit (a
/// since-deleted account is skipped), retire the `div:<id>` month item and
/// its dismissal tombstones in whichever month they sit, then remove the
/// row. `Err(NotFound)` while `id` names no dividend.
pub async fn delete(pool: &SqlitePool, id: i64) -> Result<(), StoreError> {
    let now = now_timestamp();
    let mut tx = pool.begin().await?;
    candidates::unrecord(&mut tx, candidates::WriteCandidateKey::Div(id), &now).await?;
    dividends::delete_dividend(&mut tx, id).await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connect_memory;
    use crate::models::MonthItemCategory;
    use crate::test_support::*;
    use std::collections::HashSet;

    async fn seed_dividend(
        pool: &SqlitePool,
        stock_id: i64,
        pay_date: &str,
        estimated: Option<f64>,
    ) -> i64 {
        sqlx::query_scalar(
            "INSERT INTO dividends (stock_id, pay_date, estimated_amount, created_at, updated_at) \
             VALUES (?, ?, ?, '2026-01-01T00:00:00', '2026-01-01T00:00:00') RETURNING id",
        )
        .bind(stock_id)
        .bind(pay_date)
        .bind(estimated)
        .fetch_one(pool)
        .await
        .unwrap()
    }

    /// The suggestion seen before 收訖 and the item the 收訖 stores agree on
    /// key, month, category and label, with the amount at the 收訖 figure.
    #[tokio::test]
    async fn parity_div() {
        let pool = connect_memory().await.expect("memory db");
        let month = this_month();
        seed_month(&pool, &month.to_string()).await;
        let stock_id = seed_stock(&pool, "HK", "中國銀行").await;
        let pay_date = format!("{}-05", &month.to_string()[..7]);
        let id = seed_dividend(&pool, stock_id, &pay_date, Some(500.0)).await;

        let events = crate::service::months::load_events(&pool, month)
            .await
            .unwrap();
        let suggestions = crate::calc::build_suggestions(
            &month.to_string(),
            &events,
            &HashSet::new(),
            &HashSet::new(),
        );
        let suggestion = suggestions
            .iter()
            .find(|suggestion| suggestion.auto_key == format!("div:{id}"))
            .expect("div suggestion");
        assert_eq!(suggestion.category, MonthItemCategory::Adjustment);
        assert_eq!(suggestion.label.as_deref(), Some("中國銀行"));
        assert_eq!(suggestion.amount, 500.0);

        update(
            &pool,
            id,
            &DividendPatch {
                received_amount: Some(Some(500.0)),
                bank_in: Some(false),
                ..Default::default()
            },
        )
        .await
        .unwrap();

        let (item_month, category, label, amount): (String, String, String, f64) = sqlx::query_as(
            "SELECT month, category, label, amount FROM month_items WHERE auto_key = ?",
        )
        .bind(format!("div:{id}"))
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(
            (
                item_month.as_str(),
                category.as_str(),
                label.as_str(),
                amount
            ),
            (month.to_string().as_str(), "adjustment", "中國銀行", 500.0)
        );
    }

    /// One PATCH moving `pay_date` and clearing `received_amount` retires the
    /// `div:<id>` item in whichever month it sits; a US dividend never
    /// records one.
    #[tokio::test]
    async fn clearing_after_the_pay_date_moved_leaves_no_item() {
        let pool = connect_memory().await.expect("memory db");
        let month = this_month();
        let next = month + chrono::Months::new(1);
        seed_month(&pool, &month.to_string()).await;
        seed_month(&pool, &next.to_string()).await;
        let stock_id = seed_stock(&pool, "HK", "中國銀行").await;
        let pay_date = format!("{}-05", &month.to_string()[..7]);
        let id = seed_dividend(&pool, stock_id, &pay_date, Some(500.0)).await;

        update(
            &pool,
            id,
            &DividendPatch {
                received_amount: Some(Some(500.0)),
                bank_in: Some(false),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let item_month: String =
            sqlx::query_scalar("SELECT month FROM month_items WHERE auto_key = ?")
                .bind(format!("div:{id}"))
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(item_month, month.to_string());

        update(
            &pool,
            id,
            &DividendPatch {
                pay_date: Some(format!("{}-20", &next.to_string()[..7])),
                received_amount: Some(None),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM month_items WHERE auto_key = ?")
            .bind(format!("div:{id}"))
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 0);

        // A US dividend 收訖 still records no item.
        let us_stock = seed_stock(&pool, "US", "AAPL").await;
        let us_id = seed_dividend(&pool, us_stock, &pay_date, Some(200.0)).await;
        update(
            &pool,
            us_id,
            &DividendPatch {
                received_amount: Some(Some(200.0)),
                bank_in: Some(false),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM month_items WHERE auto_key = ?")
            .bind(format!("div:{us_id}"))
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 0);
    }

    /// 收訖 `amount` on the seeded dividend, banking into the default
    /// account (`bank_in` defaults on).
    async fn receive_dividend(pool: &SqlitePool, id: i64, amount: f64) {
        update(
            pool,
            id,
            &DividendPatch {
                received_amount: Some(Some(amount)),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    }

    /// Editing the amount of a received dividend is rejected with a
    /// `received_amount` validation error, and nothing — row, credit, or
    /// month item — moves. Re-submitting the same amount, or editing other
    /// fields while the amount stays, remains legal.
    #[tokio::test]
    async fn editing_the_amount_of_a_received_dividend_is_rejected() {
        let pool = connect_memory().await.expect("memory db");
        let month = this_month();
        seed_month(&pool, &month.to_string()).await;
        let hs = seed_bank(&pool, "HS", 0.0, IsDefault::Yes).await;
        let stock_id = seed_stock(&pool, "HK", "中國銀行").await;
        let pay_date = format!("{}-05", &month.to_string()[..7]);
        let id = seed_dividend(&pool, stock_id, &pay_date, Some(500.0)).await;
        receive_dividend(&pool, id, 500.0).await;
        let key = format!("div:{id}");

        let err = update(
            &pool,
            id,
            &DividendPatch {
                received_amount: Some(Some(600.0)),
                ..Default::default()
            },
        )
        .await
        .expect_err("direct edit");
        match err {
            ServiceError::Validation(fields) => assert_eq!(fields[0].field, "received_amount"),
            other => panic!("expected validation, got {other}"),
        }
        assert_eq!(account_amount(&pool, hs).await, 500.0);
        assert_eq!(key_rows(&pool, &key).await, (1, 0));
        assert_eq!(
            dividends::load_one(&pool, id)
                .await
                .unwrap()
                .received_amount,
            Some(500.0)
        );

        update(
            &pool,
            id,
            &DividendPatch {
                received_amount: Some(Some(500.0)),
                note: Some(Some("corrected".to_string())),
                ..Default::default()
            },
        )
        .await
        .expect("same amount is a no-op");
        assert_eq!(account_amount(&pool, hs).await, 500.0);

        update(
            &pool,
            id,
            &DividendPatch {
                note: Some(Some("again".to_string())),
                ..Default::default()
            },
        )
        .await
        .expect("note-only edit");
    }

    /// A gross + tax input that would change the net of a received US
    /// dividend is rejected the same way; one recomputing to the unchanged
    /// net is accepted.
    #[tokio::test]
    async fn editing_a_received_us_dividend_through_gross_is_rejected() {
        let pool = connect_memory().await.expect("memory db");
        let stock_id = seed_stock(&pool, "US", "AAPL").await;
        let id = seed_dividend(&pool, stock_id, "2099-11-10", Some(200.0)).await;
        update(
            &pool,
            id,
            &DividendPatch {
                gross_amount: Some(200.0),
                withholding_tax: Some(Some(30.0)),
                bank_in: Some(false),
                ..Default::default()
            },
        )
        .await
        .expect("receive at net 170");

        let err = update(
            &pool,
            id,
            &DividendPatch {
                gross_amount: Some(250.0),
                bank_in: Some(false),
                ..Default::default()
            },
        )
        .await
        .expect_err("gross edit changing the net");
        match err {
            ServiceError::Validation(fields) => assert_eq!(fields[0].field, "received_amount"),
            other => panic!("expected validation, got {other}"),
        }
        assert_eq!(
            dividends::load_one(&pool, id)
                .await
                .unwrap()
                .received_amount,
            Some(170.0)
        );

        let unchanged = update(
            &pool,
            id,
            &DividendPatch {
                gross_amount: Some(200.0),
                withholding_tax: Some(Some(30.0)),
                bank_in: Some(false),
                ..Default::default()
            },
        )
        .await
        .expect("same net is accepted");
        assert_eq!(unchanged.received_amount, Some(170.0));
    }

    /// Deleting a received HK dividend reverses the recorded HKD credit and
    /// retires the `div:<id>` item plus every dismissal of the key.
    #[tokio::test]
    async fn delete_a_received_dividend_reverses_and_retires() {
        let pool = connect_memory().await.expect("memory db");
        let month = this_month();
        seed_month(&pool, &month.to_string()).await;
        let hs = seed_bank(&pool, "HS", 0.0, IsDefault::Yes).await;
        let stock_id = seed_stock(&pool, "HK", "中國銀行").await;
        let pay_date = format!("{}-05", &month.to_string()[..7]);
        let id = seed_dividend(&pool, stock_id, &pay_date, Some(500.0)).await;

        receive_dividend(&pool, id, 500.0).await;
        assert_eq!(account_amount(&pool, hs).await, 500.0);
        let key = format!("div:{id}");
        assert_eq!(key_rows(&pool, &key).await, (1, 0));
        seed_dismissal(&pool, "2099-01-01", &key).await;

        delete(&pool, id).await.unwrap();

        assert_eq!(account_amount(&pool, hs).await, 0.0);
        assert_eq!(key_rows(&pool, &key).await, (0, 0));
        assert!(matches!(
            dividends::load_one(&pool, id).await,
            Err(StoreError::NotFound(_))
        ));
    }

    /// Snapshot refresh picks the error by provenance: a stored `pay_date`
    /// that won't parse is `Corrupt` (409), while a malformed `pay_date` in
    /// the request stays a `Validation` naming the field (ADR-0005).
    #[tokio::test]
    async fn refresh_snapshots_splits_corrupt_stored_date_from_bad_request_date() {
        let pool = connect_memory().await.expect("memory db");
        let stock_id = seed_stock(&pool, "HK", "中國銀行").await;
        let id = seed_dividend(&pool, stock_id, "garbage", Some(500.0)).await;

        let err = update(
            &pool,
            id,
            &DividendPatch {
                refresh_snapshots: true,
                ..Default::default()
            },
        )
        .await
        .expect_err("corrupt stored pay_date");
        assert!(matches!(err, ServiceError::Store(StoreError::Corrupt(_))));

        let err = update(
            &pool,
            id,
            &DividendPatch {
                refresh_snapshots: true,
                pay_date: Some("also-garbage".to_string()),
                ..Default::default()
            },
        )
        .await
        .expect_err("bad request pay_date");
        assert!(matches!(
            err,
            ServiceError::Validation(fields) if fields[0].field == "pay_date"
        ));
    }

    /// Deleting a received US dividend reverses the recorded IBKR USD broker
    /// credit; no month item was ever recorded.
    #[tokio::test]
    async fn delete_a_received_us_dividend_reverses_the_broker_credit() {
        let pool = connect_memory().await.expect("memory db");
        let stock_id = seed_stock(&pool, "US", "AAPL").await;
        let id = seed_dividend(&pool, stock_id, "2099-11-10", Some(200.0)).await;
        let ibkr: i64 = sqlx::query_scalar(
            "SELECT id FROM cash_accounts WHERE role = 'broker' AND currency = 'USD'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        receive_dividend(&pool, id, 200.0).await;
        assert_eq!(account_amount(&pool, ibkr).await, 200.0);

        delete(&pool, id).await.unwrap();

        assert_eq!(account_amount(&pool, ibkr).await, 0.0);
        assert!(matches!(
            dividends::load_one(&pool, id).await,
            Err(StoreError::NotFound(_))
        ));
    }

    /// Deleting an unreceived dividend still retires an accepted `div:<id>`
    /// item and its dismissal tombstones; no cash moves.
    #[tokio::test]
    async fn delete_an_unreceived_dividend_retires_the_key() {
        let pool = connect_memory().await.expect("memory db");
        let month = this_month();
        seed_month(&pool, &month.to_string()).await;
        let hs = seed_bank(&pool, "HS", 0.0, IsDefault::Yes).await;
        let stock_id = seed_stock(&pool, "HK", "中國銀行").await;
        let pay_date = format!("{}-05", &month.to_string()[..7]);
        let id = seed_dividend(&pool, stock_id, &pay_date, Some(500.0)).await;
        let key = format!("div:{id}");
        seed_item(&pool, &month.to_string(), &key).await;
        seed_dismissal(&pool, "2099-01-01", &key).await;

        delete(&pool, id).await.unwrap();

        assert_eq!(account_amount(&pool, hs).await, 0.0);
        assert_eq!(key_rows(&pool, &key).await, (0, 0));
        assert!(matches!(
            dividends::load_one(&pool, id).await,
            Err(StoreError::NotFound(_))
        ));
    }

    /// Deleting a received dividend whose credited account was later removed
    /// touches no other account and still retires `div:<id>`.
    #[tokio::test]
    async fn delete_after_the_credited_account_was_removed() {
        let pool = connect_memory().await.expect("memory db");
        let month = this_month();
        seed_month(&pool, &month.to_string()).await;
        let hs = seed_bank(&pool, "HS", 0.0, IsDefault::Yes).await;
        let sc: i64 = sqlx::query_scalar(
            "INSERT INTO cash_accounts (label, currency, role, amount, is_default_receipt, \
             sort_order, updated_at) VALUES ('渣打', 'HKD', 'bank', 42.0, 0, 2, \
             '2026-01-01T00:00:00') RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let stock_id = seed_stock(&pool, "HK", "中國銀行").await;
        let pay_date = format!("{}-05", &month.to_string()[..7]);
        let id = seed_dividend(&pool, stock_id, &pay_date, Some(500.0)).await;

        receive_dividend(&pool, id, 500.0).await;
        assert_eq!(account_amount(&pool, hs).await, 500.0);
        crate::store::cash_accounts::delete(&pool, hs)
            .await
            .unwrap();

        delete(&pool, id).await.unwrap();

        assert_eq!(account_amount(&pool, sc).await, 42.0);
        assert_eq!(key_rows(&pool, &format!("div:{id}")).await, (0, 0));
        assert!(matches!(
            dividends::load_one(&pool, id).await,
            Err(StoreError::NotFound(_))
        ));
    }

    #[tokio::test]
    async fn delete_an_unknown_dividend_is_not_found() {
        let pool = connect_memory().await.expect("memory db");
        let err = delete(&pool, 9999).await.expect_err("unknown id");
        assert!(matches!(err, StoreError::NotFound(_)));
    }

    fn new_dividend(stock_id: i64, pay_date: &str) -> NewDividend {
        NewDividend {
            stock_id: Some(stock_id),
            market: None,
            code: None,
            pay_date: pay_date.to_string(),
            per_share: None,
            estimated_amount: Some(500.0),
            shares_held: None,
            buy_cost: None,
            note: None,
        }
    }

    /// Create derives the snapshots from trades on or before `pay_date`;
    /// explicit request values win per field.
    #[tokio::test]
    async fn create_derives_snapshots_and_explicit_values_win() {
        let pool = connect_memory().await.expect("memory db");
        let stock_id = seed_stock(&pool, "HK", "中國銀行").await;
        add_hk_buy(&pool, stock_id, "2026-01-01", 1000.0, 3000.0).await;
        add_hk_buy(&pool, stock_id, "2026-03-01", 500.0, 1600.0).await;

        let derived = create(&pool, &new_dividend(stock_id, "2026-02-01"))
            .await
            .expect("created");
        assert_eq!(derived.shares_held, Some(1000.0));
        assert_eq!(derived.buy_cost, Some(3000.0));

        // Only shares_held given: buy_cost still derives.
        let partial = create(
            &pool,
            &NewDividend {
                shares_held: Some(42.0),
                ..new_dividend(stock_id, "2026-02-02")
            },
        )
        .await
        .expect("created");
        assert_eq!(partial.shares_held, Some(42.0));
        assert_eq!(partial.buy_cost, Some(3000.0));

        // Both given: nothing derives.
        let explicit = create(
            &pool,
            &NewDividend {
                shares_held: Some(42.0),
                buy_cost: Some(7.0),
                ..new_dividend(stock_id, "2026-02-03")
            },
        )
        .await
        .expect("created");
        assert_eq!(explicit.shares_held, Some(42.0));
        assert_eq!(explicit.buy_cost, Some(7.0));
    }

    /// `refresh_snapshots` re-derives against the (possibly edited) pay date
    /// and wins over explicit patch values; without it or explicit values
    /// the stored snapshots stay frozen.
    #[tokio::test]
    async fn update_refresh_rederives_and_absent_fields_freeze() {
        let pool = connect_memory().await.expect("memory db");
        let stock_id = seed_stock(&pool, "HK", "中國銀行").await;
        add_hk_buy(&pool, stock_id, "2026-01-01", 1000.0, 3000.0).await;
        let id = seed_dividend(&pool, stock_id, "2026-02-01", Some(500.0)).await;
        sqlx::query("UPDATE dividends SET shares_held = 42.0, buy_cost = 7.0 WHERE id = ?")
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();

        // An unrelated patch leaves the stored snapshots frozen.
        let frozen = update(
            &pool,
            id,
            &DividendPatch {
                note: Some(Some("keep".to_string())),
                ..Default::default()
            },
        )
        .await
        .expect("patched");
        assert_eq!(frozen.shares_held, Some(42.0));
        assert_eq!(frozen.buy_cost, Some(7.0));

        // refresh wins over explicit patch values.
        add_hk_buy(&pool, stock_id, "2026-01-15", 500.0, 1600.0).await;
        let refreshed = update(
            &pool,
            id,
            &DividendPatch {
                shares_held: Some(Some(9.0)),
                refresh_snapshots: true,
                ..Default::default()
            },
        )
        .await
        .expect("refreshed");
        assert_eq!(refreshed.shares_held, Some(1500.0));
        assert_eq!(refreshed.buy_cost, Some(4600.0));
    }

    /// A gross 派息 resolves to the net 實收派息 through the stored tax;
    /// supplying both gross and net is a `gross_amount` validation error.
    #[tokio::test]
    async fn update_resolves_gross_to_net_and_rejects_both() {
        let pool = connect_memory().await.expect("memory db");
        let stock_id = seed_stock(&pool, "US", "AAPL").await;
        let id = seed_dividend(&pool, stock_id, "2099-11-10", Some(200.0)).await;
        sqlx::query("UPDATE dividends SET withholding_tax = 30.0 WHERE id = ?")
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();

        let received = update(
            &pool,
            id,
            &DividendPatch {
                gross_amount: Some(200.0),
                bank_in: Some(false),
                ..Default::default()
            },
        )
        .await
        .expect("gross receive");
        assert_eq!(received.received_amount, Some(170.0));
        assert_eq!(received.withholding_tax, Some(30.0));
        assert_eq!(received.gross_amount, Some(200.0));

        // Un-receive clears the stored tax too.
        let cleared = update(
            &pool,
            id,
            &DividendPatch {
                received_amount: Some(None),
                ..Default::default()
            },
        )
        .await
        .expect("un-receive");
        assert_eq!(cleared.received_amount, None);
        assert_eq!(cleared.withholding_tax, None);

        let err = update(
            &pool,
            id,
            &DividendPatch {
                gross_amount: Some(200.0),
                received_amount: Some(Some(170.0)),
                ..Default::default()
            },
        )
        .await
        .expect_err("both supplied");
        match err {
            ServiceError::Validation(fields) => {
                assert_eq!(fields[0].field, "gross_amount");
            }
            other => panic!("expected validation, got {other}"),
        }
    }

    /// 收訖 with no price supplied snapshots the stock's current 現價.
    #[tokio::test]
    async fn update_receive_snapshots_the_manual_price() {
        let pool = connect_memory().await.expect("memory db");
        let stock_id: i64 = sqlx::query_scalar(
            "INSERT INTO stocks (market, code, manual_price) VALUES ('HK', '中國銀行', 4.46) \
             RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let id = seed_dividend(&pool, stock_id, "2099-11-10", Some(500.0)).await;

        let received = update(
            &pool,
            id,
            &DividendPatch {
                received_amount: Some(Some(500.0)),
                bank_in: Some(false),
                ..Default::default()
            },
        )
        .await
        .expect("received");
        assert_eq!(received.received_price, Some(4.46));
    }

    /// An unknown dividend id is `Err(NotFound)` before anything merges.
    #[tokio::test]
    async fn update_an_unknown_dividend_is_not_found() {
        let pool = connect_memory().await.expect("memory db");
        let err = update(&pool, 9999, &DividendPatch::default())
            .await
            .expect_err("unknown id");
        assert!(matches!(err, ServiceError::Store(StoreError::NotFound(_))));
    }
}
