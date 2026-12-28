use sqlx::SqlitePool;

use crate::calc::{FieldError, TradeInput, ValidatedTrade, validate_trade};
use crate::models::{Currency, InputMode, Market, NewTrade, Trade, TradePatch, TradeType};
use crate::patch::merge_text;
use crate::service::ServiceError;
use crate::store::{StoreError, now_timestamp, trades as store};

/// US trades settle inside IBKR; HK trades settle at the HS bank and keep
/// the 活期 suggestion model. The signed amount a trade applies to the USD
/// broker account: BUY subtracts the total, SELL adds it. Zero-share rows
/// are 加權平均買入單價 corrections, not cash events.
fn settlement(trade: &ValidatedTrade, market: Market) -> Option<f64> {
    if market != Market::Us || trade.shares <= 0.0 {
        return None;
    }
    Some(match trade.trade_type {
        TradeType::Buy => -trade.total,
        TradeType::Sell => trade.total,
    })
}

/// Create a trade: resolve the stock, default `input_mode`, validate, then
/// settle and write in one transaction. The market's totals are recorded
/// post-commit (ADR-0007). Returns the reloaded row.
pub async fn create(pool: &SqlitePool, body: &NewTrade) -> Result<Trade, ServiceError> {
    let (stock_id, market) =
        super::stocks::resolve_field(pool, body.stock_id, body.market, body.code.as_deref())
            .await?;
    let input_mode = body.input_mode.unwrap_or(market.default_input_mode());
    let validated = validate_trade(&TradeInput {
        trade_type: &body.trade_type,
        trade_date: &body.trade_date,
        shares: body.shares,
        unit_price: body.unit_price,
        total: body.total,
        fee: body.fee,
        input_mode,
        note: body.note.as_deref(),
    })
    .map_err(ServiceError::Validation)?;

    create_validated(pool, stock_id, market, &validated, body.note.as_deref()).await
}

/// The settlement half of [`create`]: apply the signed amount to the USD
/// broker account when the rule applies — recording the applied amount on the
/// row so a later edit or delete reverses exactly it — then reload the row.
async fn create_validated(
    pool: &SqlitePool,
    stock_id: i64,
    market: Market,
    trade: &ValidatedTrade,
    note: Option<&str>,
) -> Result<Trade, ServiceError> {
    let applied = settlement(trade, market);
    let now = now_timestamp();
    let mut tx = pool.begin().await.map_err(StoreError::from)?;
    let id = store::insert_trade(&mut *tx, stock_id, trade, note, applied).await?;
    if let Some(amount) = applied {
        super::cash_movement::apply_to_broker(&mut tx, Currency::Usd, amount, &now).await?;
    }
    tx.commit().await?;
    super::summary::record_market(pool, market).await?;
    Ok(store::load_one(pool, id).await?)
}

/// Update a trade: load (`Err(NotFound)` while `id` names no trade), resolve
/// the stock — a trade's market is fixed at creation, so a repoint into the
/// other market is a `stock_id` validation error — merge the patch (note
/// trims, blank clears; `input_mode` defaults to the stored mode; the mode's
/// authoritative money figure re-derives the other), validate, then reverse
/// the recorded settlement and apply the new one in the same transaction. A
/// trade with no recorded settlement moves no cash — NULL stays NULL for
/// every row written before settlement existed. The market's totals are
/// recorded post-commit (ADR-0007). Returns the reloaded row.
pub async fn update(pool: &SqlitePool, id: i64, patch: &TradePatch) -> Result<Trade, ServiceError> {
    let existing = store::load_one(pool, id).await?;

    let (stock_id, market) = match patch.stock_id {
        Some(stock_id) => super::stocks::resolve_field(pool, Some(stock_id), None, None).await?,
        None => (existing.stock_id, existing.market),
    };
    // US trades settle inside IBKR and HK trades at the HS bank, so a
    // trade's market is fixed at creation — wrong market means recreate it.
    if market != existing.market {
        return Err(ServiceError::Validation(vec![FieldError::new(
            "stock_id",
            "cannot change a trade's market",
        )]));
    }

    let input_mode = patch.input_mode.unwrap_or(if market == existing.market {
        existing.input_mode
    } else {
        market.default_input_mode()
    });
    let note = merge_text(patch.note.clone(), existing.note);

    // Re-derive from whichever money figure the mode treats as authoritative,
    // falling back to the stored value when the patch does not carry it.
    let (total, fee) = match input_mode {
        InputMode::HkTotal => (Some(patch.total.unwrap_or(existing.total)), None),
        InputMode::UsFee => (None, Some(patch.fee.unwrap_or(existing.fee))),
    };

    let trade_type = patch
        .trade_type
        .clone()
        .unwrap_or_else(|| existing.trade_type.as_str().to_string());
    let trade_date = patch.trade_date.clone().unwrap_or(existing.trade_date);

    let validated = validate_trade(&TradeInput {
        trade_type: &trade_type,
        trade_date: &trade_date,
        shares: patch.shares.unwrap_or(existing.shares),
        unit_price: patch.unit_price.unwrap_or(existing.unit_price),
        total,
        fee,
        input_mode,
        note: note.as_deref(),
    })
    .map_err(ServiceError::Validation)?;

    let now = now_timestamp();
    let mut tx = pool.begin().await.map_err(StoreError::from)?;
    let recorded = store::settled_amount(&mut *tx, id).await?;
    let applied = recorded.and_then(|_| settlement(&validated, market));
    if let Some(amount) = recorded {
        super::cash_movement::apply_to_broker(&mut tx, Currency::Usd, -amount, &now).await?;
    }
    store::update_trade(&mut *tx, id, stock_id, &validated, note, applied).await?;
    if let Some(amount) = applied {
        super::cash_movement::apply_to_broker(&mut tx, Currency::Usd, amount, &now).await?;
    }
    tx.commit().await?;
    super::summary::record_market(pool, market).await?;
    Ok(store::load_one(pool, id).await?)
}

/// Delete a trade, reversing its recorded settlement in the same
/// transaction, then record the market's totals post-commit (ADR-0007).
/// `Err(NotFound)` while `id` names no trade.
pub async fn remove(pool: &SqlitePool, id: i64) -> Result<(), ServiceError> {
    let market = store::load_one(pool, id).await?.market;
    let now = now_timestamp();
    let mut tx = pool.begin().await.map_err(StoreError::from)?;
    let recorded = store::settled_amount(&mut *tx, id).await?;
    store::delete_trade(&mut *tx, id).await?;
    if let Some(amount) = recorded {
        super::cash_movement::apply_to_broker(&mut tx, Currency::Usd, -amount, &now).await?;
    }
    tx.commit().await?;
    super::summary::record_market(pool, market).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connect_memory;
    use crate::models::InputMode;
    use crate::test_support::*;

    fn validated(
        trade_type: TradeType,
        shares: f64,
        unit_price: f64,
        total: f64,
    ) -> ValidatedTrade {
        ValidatedTrade {
            trade_type,
            trade_date: "2026-11-05".to_string(),
            shares,
            unit_price,
            fee: 0.0,
            total,
            input_mode: InputMode::UsFee,
        }
    }

    /// A trade written before settlement existed: `settled_amount` NULL.
    async fn seed_legacy_trade(pool: &SqlitePool, stock_id: i64) -> i64 {
        sqlx::query_scalar(
            "INSERT INTO trades (stock_id, trade_type, trade_date, shares, unit_price, fee, \
             total, input_mode, created_at, updated_at) \
             VALUES (?, 'BUY', '2020-01-01', 1, 100, 0, 1000, 'US_FEE', \
             '2020-01-01T00:00:00', '2020-01-01T00:00:00') RETURNING id",
        )
        .bind(stock_id)
        .fetch_one(pool)
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn create_us_buy_debits_usd_cash() {
        let pool = connect_memory().await.expect("memory db");
        let voo = seed_stock(&pool, "US", "VOO").await;
        set_broker_cash(&pool, Currency::Usd, 5000.0).await;
        let trade = validated(TradeType::Buy, 3.0, 696.04, 2089.12);

        create_validated(&pool, voo, Market::Us, &trade, None)
            .await
            .unwrap();

        assert!((broker_cash_amount(&pool, Currency::Usd).await - 2910.88).abs() < 1e-6);
        assert_eq!(
            store::settled_amount(&pool, 1).await.unwrap(),
            Some(-2089.12)
        );
    }

    #[tokio::test]
    async fn create_us_sell_credits_usd_cash() {
        let pool = connect_memory().await.expect("memory db");
        let voo = seed_stock(&pool, "US", "VOO").await;
        set_broker_cash(&pool, Currency::Usd, 500.0).await;

        create_validated(
            &pool,
            voo,
            Market::Us,
            &validated(TradeType::Sell, 1.0, 700.0, 1200.0),
            None,
        )
        .await
        .unwrap();

        assert_eq!(broker_cash_amount(&pool, Currency::Usd).await, 1700.0);
    }

    #[tokio::test]
    async fn create_allows_negative_usd_cash() {
        let pool = connect_memory().await.expect("memory db");
        let voo = seed_stock(&pool, "US", "VOO").await;
        set_broker_cash(&pool, Currency::Usd, 1200.0).await;

        create_validated(
            &pool,
            voo,
            Market::Us,
            &validated(TradeType::Buy, 10.0, 500.0, 5000.0),
            None,
        )
        .await
        .unwrap();

        assert_eq!(broker_cash_amount(&pool, Currency::Usd).await, -3800.0);
    }

    #[tokio::test]
    async fn hk_trade_and_zero_share_move_no_cash() {
        let pool = connect_memory().await.expect("memory db");
        let hk = seed_stock(&pool, "HK", "0005").await;
        let voo = seed_stock(&pool, "US", "VOO").await;
        set_broker_cash(&pool, Currency::Usd, 100.0).await;
        set_broker_cash(&pool, Currency::Hkd, 765.42).await;

        create_validated(
            &pool,
            hk,
            Market::Hk,
            &validated(TradeType::Buy, 30000.0, 3.2, 96523.15),
            None,
        )
        .await
        .unwrap();
        // A zero-share US row is a price correction, not a cash event.
        create_validated(
            &pool,
            voo,
            Market::Us,
            &validated(TradeType::Buy, 0.0, 0.0, 50.0),
            Some("adj"),
        )
        .await
        .unwrap();

        assert_eq!(broker_cash_amount(&pool, Currency::Usd).await, 100.0);
        assert_eq!(broker_cash_amount(&pool, Currency::Hkd).await, 765.42);
        assert_eq!(store::settled_amount(&pool, 2).await.unwrap(), None);
    }

    #[tokio::test]
    async fn update_reverses_recorded_then_applies_new() {
        let pool = connect_memory().await.expect("memory db");
        let voo = seed_stock(&pool, "US", "VOO").await;
        set_broker_cash(&pool, Currency::Usd, 5000.0).await;
        let id = create_validated(
            &pool,
            voo,
            Market::Us,
            &validated(TradeType::Buy, 3.0, 696.04, 2000.0),
            None,
        )
        .await
        .unwrap()
        .id;

        update(
            &pool,
            id,
            &TradePatch {
                fee: Some(11.88),
                ..Default::default()
            },
        )
        .await
        .unwrap();

        assert_eq!(broker_cash_amount(&pool, Currency::Usd).await, 2900.0);
        assert_eq!(
            store::settled_amount(&pool, id).await.unwrap(),
            Some(-2100.0)
        );
    }

    #[tokio::test]
    async fn update_to_zero_shares_unwinds_settlement() {
        let pool = connect_memory().await.expect("memory db");
        let voo = seed_stock(&pool, "US", "VOO").await;
        set_broker_cash(&pool, Currency::Usd, 5000.0).await;
        let id = create_validated(
            &pool,
            voo,
            Market::Us,
            &validated(TradeType::Buy, 3.0, 696.04, 2000.0),
            None,
        )
        .await
        .unwrap()
        .id;

        update(
            &pool,
            id,
            &TradePatch {
                shares: Some(0.0),
                unit_price: Some(0.0),
                fee: Some(2000.0),
                note: Some(Some("price fix".to_string())),
                ..Default::default()
            },
        )
        .await
        .unwrap();

        assert_eq!(broker_cash_amount(&pool, Currency::Usd).await, 5000.0);
        assert_eq!(store::settled_amount(&pool, id).await.unwrap(), None);
    }

    #[tokio::test]
    async fn unsettled_trade_stays_inert_on_update_and_delete() {
        let pool = connect_memory().await.expect("memory db");
        let voo = seed_stock(&pool, "US", "VOO").await;
        set_broker_cash(&pool, Currency::Usd, 5000.0).await;
        let id = seed_legacy_trade(&pool, voo).await;

        update(
            &pool,
            id,
            &TradePatch {
                shares: Some(2.0),
                unit_price: Some(500.0),
                fee: Some(-1.0),
                note: Some(Some("adj".to_string())),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(broker_cash_amount(&pool, Currency::Usd).await, 5000.0);
        assert_eq!(store::settled_amount(&pool, id).await.unwrap(), None);

        remove(&pool, id).await.unwrap();
        assert_eq!(broker_cash_amount(&pool, Currency::Usd).await, 5000.0);
        let err = remove(&pool, id).await.expect_err("already deleted");
        assert!(matches!(err, ServiceError::Store(StoreError::NotFound(_))));
    }

    #[tokio::test]
    async fn delete_reverses_the_recorded_amount() {
        let pool = connect_memory().await.expect("memory db");
        let voo = seed_stock(&pool, "US", "VOO").await;
        set_broker_cash(&pool, Currency::Usd, 5000.0).await;
        let id = create_validated(
            &pool,
            voo,
            Market::Us,
            &validated(TradeType::Buy, 3.0, 696.04, 2089.12),
            None,
        )
        .await
        .unwrap()
        .id;

        remove(&pool, id).await.unwrap();

        assert!((broker_cash_amount(&pool, Currency::Usd).await - 5000.0).abs() < 1e-6);
    }

    /// Each write path records today's market totals post-commit — priced
    /// holdings only, same-day writes replace the row rather than append.
    #[tokio::test]
    async fn writes_record_market_history() {
        let pool = connect_memory().await.expect("memory db");
        let voo = sqlx::query_scalar(
            "INSERT INTO stocks (market, code, manual_price) VALUES ('US', 'VOO', 700.0) \
             RETURNING id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();

        let first = create_validated(
            &pool,
            voo,
            Market::Us,
            &validated(TradeType::Buy, 3.0, 696.04, 2000.0),
            None,
        )
        .await
        .unwrap()
        .id;
        assert_eq!(
            market_history_rows(&pool, "US").await,
            vec![(crate::store::today().to_string(), 2000.0, 2100.0)]
        );

        let second = create_validated(
            &pool,
            voo,
            Market::Us,
            &validated(TradeType::Buy, 4.0, 700.0, 2800.0),
            None,
        )
        .await
        .unwrap()
        .id;
        assert_eq!(
            market_history_rows(&pool, "US").await,
            vec![(crate::store::today().to_string(), 4800.0, 4900.0)]
        );

        update(
            &pool,
            first,
            &TradePatch {
                unit_price: Some(700.0),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(
            market_history_rows(&pool, "US").await,
            vec![(crate::store::today().to_string(), 4900.0, 4900.0)]
        );

        remove(&pool, second).await.unwrap();
        assert_eq!(
            market_history_rows(&pool, "US").await,
            vec![(crate::store::today().to_string(), 2100.0, 2100.0)]
        );
    }

    #[tokio::test]
    async fn remove_missing_is_not_found() {
        let pool = connect_memory().await.expect("memory db");

        let err = remove(&pool, 9999).await.expect_err("missing trade");
        assert!(matches!(err, ServiceError::Store(StoreError::NotFound(_))));
    }

    /// A repoint into the other market is a `stock_id` validation error; the
    /// same market repoints fine and an unknown id names `stock_id` too.
    #[tokio::test]
    async fn update_guards_market_immutability() {
        let pool = connect_memory().await.expect("memory db");
        let voo = seed_stock(&pool, "US", "VOO").await;
        let qqq = seed_stock(&pool, "US", "QQQ").await;
        let hsbc = seed_stock(&pool, "HK", "0005").await;
        let id = create_validated(
            &pool,
            voo,
            Market::Us,
            &validated(TradeType::Buy, 3.0, 696.04, 2000.0),
            None,
        )
        .await
        .unwrap()
        .id;

        for wrong in [hsbc, 9999] {
            let err = update(
                &pool,
                id,
                &TradePatch {
                    stock_id: Some(wrong),
                    ..Default::default()
                },
            )
            .await
            .expect_err("rejected repoint");
            match err {
                ServiceError::Validation(fields) => {
                    assert_eq!(fields[0].field, "stock_id");
                }
                other => panic!("expected validation, got {other}"),
            }
        }

        let repointed = update(
            &pool,
            id,
            &TradePatch {
                stock_id: Some(qqq),
                ..Default::default()
            },
        )
        .await
        .expect("same-market repoint");
        assert_eq!(repointed.stock_id, qqq);

        let err = update(&pool, 9999, &TradePatch::default())
            .await
            .expect_err("missing trade");
        assert!(matches!(err, ServiceError::Store(StoreError::NotFound(_))));
    }

    /// `input_mode` defaults to the stored mode; whichever figure the mode
    /// treats as authoritative re-derives the other. Notes trim and blank
    /// clears.
    #[tokio::test]
    async fn update_rederives_the_modes_authoritative_figure() {
        let pool = connect_memory().await.expect("memory db");
        let hk = seed_stock(&pool, "HK", "0005").await;
        let hk_total = ValidatedTrade {
            input_mode: InputMode::HkTotal,
            ..validated(TradeType::Buy, 30000.0, 3.2, 96523.15)
        };
        let id = create_validated(&pool, hk, Market::Hk, &hk_total, None)
            .await
            .unwrap()
            .id;

        // HK_TOTAL: total is authoritative, fee derives; absent input_mode
        // keeps the stored mode.
        let patched = update(
            &pool,
            id,
            &TradePatch {
                total: Some(97000.0),
                ..Default::default()
            },
        )
        .await
        .expect("patched");
        assert_eq!(patched.total, 97000.0);
        assert!((patched.fee - (97000.0 - 30000.0 * 3.2)).abs() < 1e-6);
        assert_eq!(patched.input_mode, InputMode::HkTotal);

        // Switching modes flips the authoritative figure: now fee wins.
        let switched = update(
            &pool,
            id,
            &TradePatch {
                input_mode: Some(InputMode::UsFee),
                fee: Some(10.0),
                ..Default::default()
            },
        )
        .await
        .expect("switched");
        assert!((switched.total - (30000.0 * 3.2 + 10.0)).abs() < 1e-6);
        assert_eq!(switched.fee, 10.0);
        assert_eq!(switched.input_mode, InputMode::UsFee);

        // A note trims; blank clears it.
        let noted = update(
            &pool,
            id,
            &TradePatch {
                note: Some(Some("  adjust  ".to_string())),
                ..Default::default()
            },
        )
        .await
        .expect("noted");
        assert_eq!(noted.note.as_deref(), Some("adjust"));
        let cleared = update(
            &pool,
            id,
            &TradePatch {
                note: Some(Some("   ".to_string())),
                ..Default::default()
            },
        )
        .await
        .expect("cleared");
        assert_eq!(cleared.note, None);
    }
}
