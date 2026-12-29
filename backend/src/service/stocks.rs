//! The 股票 write seam: every stock-mutating invariant (code trim, per-market
//! uniqueness, `price_updated_at` stamping, reorder completeness, the
//! trade/dividend delete guard) plus the post-commit `market_history`
//! snapshot ADR-0007 requires on writes.

use std::collections::HashSet;

use sqlx::SqlitePool;

use crate::calc::FieldError;
use crate::models::{Market, NewStock, Stock, StockPatch};
use crate::patch::{merge_num, merge_text};
use crate::service::ServiceError;
use crate::store::{StoreError, now_timestamp, stocks as store};

/// Resolve the stock a trade or dividend refers to — by `stock_id`, or by
/// market + 股票代碼 when the caller only has the code.
pub async fn resolve(
    pool: &SqlitePool,
    stock_id: Option<i64>,
    market: Option<Market>,
    code: Option<&str>,
) -> Result<(i64, Market), StoreError> {
    if let Some(stock_id) = stock_id {
        let stock = store::load_one(pool, stock_id)
            .await
            .map_err(|err| match err {
                StoreError::NotFound(_) => {
                    StoreError::NotFound(format!("stock {stock_id} is not registered"))
                }
                other => other,
            })?;
        return Ok((stock.id, stock.market));
    }

    match (market, code.map(str::trim).filter(|c| !c.is_empty())) {
        (Some(market), Some(code)) => {
            let stock = store::find_by_code(pool, market, code)
                .await?
                .ok_or_else(|| {
                    StoreError::NotFound(format!(
                        "{code} is not registered in market {}",
                        market.as_str()
                    ))
                })?;
            Ok((stock.id, stock.market))
        }
        _ => Err(StoreError::NotFound(
            "either stock_id, or market and 股票代碼, is required".to_string(),
        )),
    }
}

/// `resolve` with the field-error mapping the HTTP contract wants: a
/// `NotFound` becomes a `Validation` on `stock_id`, or on `code` when a
/// market+code pair carried the reference.
pub async fn resolve_field(
    pool: &SqlitePool,
    stock_id: Option<i64>,
    market: Option<Market>,
    code: Option<&str>,
) -> Result<(i64, Market), ServiceError> {
    resolve(pool, stock_id, market, code)
        .await
        .map_err(|err| match err {
            StoreError::NotFound(message) => {
                let field = if stock_id.is_some() {
                    "stock_id"
                } else if market.is_some() && code.is_some_and(|c| !c.trim().is_empty()) {
                    "code"
                } else {
                    "stock_id"
                };
                ServiceError::Validation(vec![FieldError::new(field, message)])
            }
            other => ServiceError::Store(other),
        })
}

fn trimmed(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

/// A concurrent write can trip the `UNIQUE (market, code)` constraint between
/// the friendly `find_by_code` pre-check and the actual insert/update. Re-map
/// that rare violation to the same precise `Conflict` the pre-check produces,
/// rather than the generic "duplicate key" text, so the client always sees the
/// offending 股票代碼.
fn conflict_on_unique(err: StoreError, code: &str, market: Market) -> ServiceError {
    if err.is_unique_violation() {
        ServiceError::Conflict(format!(
            "{code} already exists in market {}",
            market.as_str()
        ))
    } else {
        ServiceError::Store(err)
    }
}

/// A manually entered 現價: negative is rejected — it would subtract from
/// every market-value total. Zero stays legal and follows the no-現價
/// exclusion. Only the incoming input is checked, never the merged state, so
/// a stock carrying a legacy bad price stays editable otherwise.
fn validate_manual_price(price: Option<f64>) -> Result<(), ServiceError> {
    if let Some(price) = price
        && (!price.is_finite() || price < 0.0)
    {
        return Err(ServiceError::Validation(vec![FieldError::new(
            "manual_price",
            "現價 must not be negative",
        )]));
    }
    Ok(())
}

/// Create a stock: trim and validate 股票代碼, enforce per-market uniqueness,
/// stamp `price_updated_at` when a 現價 comes with it, take the next
/// `sort_order`, then record the market's totals post-commit.
pub async fn create(pool: &SqlitePool, body: &NewStock) -> Result<Stock, ServiceError> {
    let code = body.code.trim().to_string();
    if code.is_empty() {
        return Err(ServiceError::Validation(vec![FieldError::new(
            "code",
            "股票代碼 is required",
        )]));
    }
    if store::find_by_code(pool, body.market, &code)
        .await?
        .is_some()
    {
        return Err(ServiceError::Conflict(format!(
            "{} already exists in market {}",
            code,
            body.market.as_str()
        )));
    }
    validate_manual_price(body.manual_price)?;

    let price_updated_at = body.manual_price.map(|_| now_timestamp());
    let sort_order = store::next_sort_order(pool, body.market).await?;
    let ticker = trimmed(body.ticker.as_deref());
    let exchange = trimmed(body.exchange.as_deref());
    let sector = trimmed(body.sector.as_deref());
    let note = trimmed(body.note.as_deref());
    let id = store::insert_stock(
        pool,
        body.market,
        sort_order,
        &store::StockFields {
            code: &code,
            ticker: ticker.as_deref(),
            exchange: exchange.as_deref(),
            sector: sector.as_deref(),
            manual_price: body.manual_price,
            price_updated_at: price_updated_at.as_deref(),
            pe: body.pe,
            eps: body.eps,
            high52: body.high52,
            low52: body.low52,
            note: note.as_deref(),
        },
    )
    .await
    .map_err(|err| conflict_on_unique(err, &code, body.market))?;
    super::summary::record_market(pool, body.market).await?;

    Ok(store::load_one(pool, id).await?)
}

/// Persist a complete ordering for one market. Requiring every stock prevents
/// a partial drag/drop request from silently dropping rows from the saved
/// order.
pub async fn reorder(
    pool: &SqlitePool,
    market: Market,
    stock_ids: &[i64],
) -> Result<Vec<Stock>, ServiceError> {
    let existing = store::load_stocks(pool, Some(market)).await?;
    let expected: HashSet<i64> = existing.iter().map(|stock| stock.id).collect();
    let provided: HashSet<i64> = stock_ids.iter().copied().collect();

    if provided.len() != stock_ids.len() || provided != expected {
        return Err(ServiceError::Validation(vec![FieldError::new(
            "stock_ids",
            format!(
                "must contain every {} stock id exactly once",
                market.as_str()
            ),
        )]));
    }

    store::reorder(pool, market, stock_ids).await?;

    Ok(store::load_stocks(pool, Some(market)).await?)
}

/// Update a stock. `Err(NotFound)` while `id` names no stock; `Err(Conflict)`
/// when the new 股票代碼 names another stock in the same market. Records the
/// market's totals post-commit.
pub async fn update(pool: &SqlitePool, id: i64, patch: &StockPatch) -> Result<Stock, ServiceError> {
    let existing = store::load_one(pool, id).await?;

    let code = match patch.code.as_deref().map(str::trim) {
        Some("") => {
            return Err(ServiceError::Validation(vec![FieldError::new(
                "code",
                "股票代碼 is required",
            )]));
        }
        Some(code) => {
            if code != existing.code
                && let Some(other) = store::find_by_code(pool, existing.market, code).await?
                && other.id != id
            {
                return Err(ServiceError::Conflict(format!(
                    "{} already exists in market {}",
                    code,
                    existing.market.as_str()
                )));
            }
            code.to_string()
        }
        None => existing.code.clone(),
    };

    validate_manual_price(patch.manual_price.flatten())?;

    // Touch the price timestamp only when the price field is supplied; `null`
    // clears both the price and its timestamp.
    let (manual_price, price_updated_at) = match patch.manual_price {
        Some(Some(price)) => (Some(price), Some(now_timestamp())),
        Some(None) => (None, None),
        None => (existing.manual_price, existing.price_updated_at.clone()),
    };

    let ticker = merge_text(patch.ticker.clone(), existing.ticker);
    let exchange = merge_text(patch.exchange.clone(), existing.exchange);
    let sector = merge_text(patch.sector.clone(), existing.sector);
    let note = merge_text(patch.note.clone(), existing.note);
    store::update_stock(
        pool,
        id,
        i64::from(patch.is_active.unwrap_or(existing.is_active)),
        &store::StockFields {
            code: &code,
            ticker: ticker.as_deref(),
            exchange: exchange.as_deref(),
            sector: sector.as_deref(),
            manual_price,
            price_updated_at: price_updated_at.as_deref(),
            pe: merge_num(patch.pe, existing.pe),
            eps: merge_num(patch.eps, existing.eps),
            high52: merge_num(patch.high52, existing.high52),
            low52: merge_num(patch.low52, existing.low52),
            note: note.as_deref(),
        },
    )
    .await
    .map_err(|err| conflict_on_unique(err, &code, existing.market))?;
    super::summary::record_market(pool, existing.market).await?;

    Ok(store::load_one(pool, id).await?)
}

/// Delete a stock the trades and dividends no longer reference, then record
/// the market's totals post-commit. `Err(NotFound)` while `id` names no
/// stock; `Err(Conflict)` while rows still depend on it.
pub async fn remove(pool: &SqlitePool, id: i64) -> Result<(), ServiceError> {
    let stock = store::load_one(pool, id).await?;
    let trades = store::count_trades(pool, id).await?;
    let dividends = store::count_dividends(pool, id).await?;
    if trades > 0 || dividends > 0 {
        return Err(ServiceError::Conflict(format!(
            "{} still has {trades} trade(s) and {dividends} dividend record(s); \
             delete them before deleting the stock",
            stock.code
        )));
    }
    store::delete_stock(pool, id).await?;
    super::summary::record_market(pool, stock.market).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::connect_memory;
    use crate::test_support::*;

    fn new_stock(market: Market, code: &str) -> NewStock {
        NewStock {
            market,
            code: code.to_string(),
            ticker: None,
            exchange: None,
            sector: None,
            manual_price: None,
            pe: None,
            eps: None,
            high52: None,
            low52: None,
            note: None,
        }
    }

    async fn add_dividend(pool: &SqlitePool, stock_id: i64) {
        sqlx::query(
            "INSERT INTO dividends (stock_id, pay_date, created_at, updated_at) \
             VALUES (?, '2026-01-01', 'x', 'x')",
        )
        .bind(stock_id)
        .execute(pool)
        .await
        .expect("insert dividend");
    }

    #[tokio::test]
    async fn create_trims_fields_and_assigns_sort_order() {
        let pool = connect_memory().await.expect("memory db");

        let first = create(
            &pool,
            &NewStock {
                code: "  VOO  ".to_string(),
                ticker: Some("   ".to_string()),
                note: Some("  core holding  ".to_string()),
                ..new_stock(Market::Us, "")
            },
        )
        .await
        .expect("created");
        assert_eq!(first.code, "VOO");
        assert_eq!(first.ticker, None);
        assert_eq!(first.note.as_deref(), Some("core holding"));
        assert!(first.is_active);
        assert_eq!(first.sort_order, 1);
        assert_eq!(first.price_updated_at, None);

        let second = create(&pool, &new_stock(Market::Us, "QQQ"))
            .await
            .expect("created");
        assert_eq!(second.sort_order, 2);
        // The other market numbers independently.
        let hk = create(&pool, &new_stock(Market::Hk, "0005"))
            .await
            .expect("created");
        assert_eq!(hk.sort_order, 1);
    }

    #[tokio::test]
    async fn create_rejects_a_blank_code() {
        let pool = connect_memory().await.expect("memory db");

        let err = create(&pool, &new_stock(Market::Us, "   "))
            .await
            .expect_err("blank code");
        assert_validation(&err, "code");
    }

    #[tokio::test]
    async fn create_rejects_a_duplicate_code_in_the_same_market() {
        let pool = connect_memory().await.expect("memory db");
        create(&pool, &new_stock(Market::Us, "VOO"))
            .await
            .expect("created");

        let err = create(&pool, &new_stock(Market::Us, "VOO"))
            .await
            .expect_err("duplicate");
        assert!(matches!(err, ServiceError::Conflict(_)));

        // The same code in the other market is a different stock.
        create(&pool, &new_stock(Market::Hk, "VOO"))
            .await
            .expect("other market");
    }

    #[tokio::test]
    async fn conflict_on_unique_remaps_the_rare_constraint_race() {
        let pool = connect_memory().await.expect("memory db");

        // A non-unique store error passes through untouched.
        let not_found = StoreError::NotFound("stock 1 not found".to_string());
        assert!(matches!(
            conflict_on_unique(not_found, "VOO", Market::Us),
            ServiceError::Store(StoreError::NotFound(_))
        ));

        // A direct store insert that trips the real UNIQUE (market, code)
        // constraint is re-mapped to the precise conflict the pre-check
        // produces, not the generic "duplicate key" text.
        let fields = store::StockFields {
            code: "VOO",
            ticker: None,
            exchange: None,
            sector: None,
            manual_price: None,
            price_updated_at: None,
            pe: None,
            eps: None,
            high52: None,
            low52: None,
            note: None,
        };
        store::insert_stock(&pool, Market::Us, 1, &fields)
            .await
            .expect("first");
        let err = store::insert_stock(&pool, Market::Us, 2, &fields)
            .await
            .expect_err("duplicate code");
        match conflict_on_unique(err, "VOO", Market::Us) {
            ServiceError::Conflict(message) => {
                assert_eq!(message, "VOO already exists in market US");
            }
            other => panic!("expected conflict, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn create_stamps_price_updated_at_only_with_a_price() {
        let pool = connect_memory().await.expect("memory db");

        let priced = create(
            &pool,
            &NewStock {
                manual_price: Some(700.5),
                ..new_stock(Market::Us, "VOO")
            },
        )
        .await
        .expect("created");
        assert_eq!(priced.manual_price, Some(700.5));
        assert!(priced.price_updated_at.is_some());

        let unpriced = create(&pool, &new_stock(Market::Us, "QQQ"))
            .await
            .expect("created");
        assert_eq!(unpriced.price_updated_at, None);
    }

    #[tokio::test]
    async fn create_and_update_reject_a_negative_price() {
        let pool = connect_memory().await.expect("memory db");

        let err = create(
            &pool,
            &NewStock {
                manual_price: Some(-1.0),
                ..new_stock(Market::Us, "VOO")
            },
        )
        .await
        .expect_err("negative create");
        assert_validation(&err, "manual_price");
        assert!(
            store::find_by_code(&pool, Market::Us, "VOO")
                .await
                .expect("lookup")
                .is_none()
        );

        let id = create(&pool, &new_stock(Market::Us, "QQQ"))
            .await
            .expect("created")
            .id;
        let err = update(
            &pool,
            id,
            &StockPatch {
                manual_price: Some(Some(-140.0)),
                ..Default::default()
            },
        )
        .await
        .expect_err("negative update");
        assert_validation(&err, "manual_price");
        assert_eq!(
            store::load_one(&pool, id)
                .await
                .expect("stored")
                .manual_price,
            None
        );

        // Zero stays legal: it follows the no-現價 exclusion from totals.
        update(
            &pool,
            id,
            &StockPatch {
                manual_price: Some(Some(0.0)),
                ..Default::default()
            },
        )
        .await
        .expect("zero is legal");
    }

    #[tokio::test]
    async fn create_records_market_history() {
        let pool = connect_memory().await.expect("memory db");
        let priced = seed_priced_stock(&pool, "HK", "中國銀行", 10.0).await;
        add_buy(&pool, priced, 100.0, 900.0).await;

        create(&pool, &new_stock(Market::Hk, "港燈"))
            .await
            .expect("created");

        assert_eq!(
            market_history_rows(&pool, "HK").await,
            vec![(crate::store::today().to_string(), 900.0, 1000.0)]
        );
        assert_eq!(
            market_history_rows(&pool, "US").await,
            Vec::<(String, f64, f64)>::new()
        );
    }

    #[tokio::test]
    async fn update_renames_and_guards_market_uniqueness() {
        let pool = connect_memory().await.expect("memory db");
        let boc = create(&pool, &new_stock(Market::Hk, "中國銀行"))
            .await
            .expect("created");
        create(&pool, &new_stock(Market::Hk, "港燈"))
            .await
            .expect("created");

        let renamed = update(
            &pool,
            boc.id,
            &StockPatch {
                code: Some("  中銀香港  ".to_string()),
                ..Default::default()
            },
        )
        .await
        .expect("renamed");
        assert_eq!(renamed.code, "中銀香港");

        // Re-saving the same code is not a conflict.
        update(
            &pool,
            boc.id,
            &StockPatch {
                code: Some("中銀香港".to_string()),
                ..Default::default()
            },
        )
        .await
        .expect("same code");

        let err = update(
            &pool,
            boc.id,
            &StockPatch {
                code: Some("港燈".to_string()),
                ..Default::default()
            },
        )
        .await
        .expect_err("taken code");
        assert!(matches!(err, ServiceError::Conflict(_)));

        // A code the other market uses is free here.
        create(&pool, &new_stock(Market::Us, "VOO"))
            .await
            .expect("created");
        update(
            &pool,
            boc.id,
            &StockPatch {
                code: Some("VOO".to_string()),
                ..Default::default()
            },
        )
        .await
        .expect("cross-market code");
    }

    #[tokio::test]
    async fn update_rejects_blank_code_and_missing_id() {
        let pool = connect_memory().await.expect("memory db");
        let stock = create(&pool, &new_stock(Market::Us, "VOO"))
            .await
            .expect("created");

        let err = update(
            &pool,
            stock.id,
            &StockPatch {
                code: Some("   ".to_string()),
                ..Default::default()
            },
        )
        .await
        .expect_err("blank code");
        assert_validation(&err, "code");

        let err = update(&pool, 9999, &StockPatch::default())
            .await
            .expect_err("missing stock");
        assert_not_found(&err);
    }

    #[tokio::test]
    async fn update_stamps_clears_and_preserves_price_updated_at() {
        let pool = connect_memory().await.expect("memory db");
        let stock = create(&pool, &new_stock(Market::Us, "VOO"))
            .await
            .expect("created");
        assert_eq!(stock.price_updated_at, None);

        // Supplying a price stamps the timestamp.
        let priced = update(
            &pool,
            stock.id,
            &StockPatch {
                manual_price: Some(Some(700.0)),
                ..Default::default()
            },
        )
        .await
        .expect("priced");
        let stamp = priced.price_updated_at.clone().expect("stamped");

        // A patch without the price field preserves both.
        let untouched = update(
            &pool,
            stock.id,
            &StockPatch {
                note: Some(Some("keep".to_string())),
                ..Default::default()
            },
        )
        .await
        .expect("patched");
        assert_eq!(untouched.manual_price, Some(700.0));
        assert_eq!(untouched.price_updated_at.as_deref(), Some(stamp.as_str()));

        // `null` clears the price and its timestamp together.
        let cleared = update(
            &pool,
            stock.id,
            &StockPatch {
                manual_price: Some(None),
                ..Default::default()
            },
        )
        .await
        .expect("cleared");
        assert_eq!(cleared.manual_price, None);
        assert_eq!(cleared.price_updated_at, None);
    }

    #[tokio::test]
    async fn update_merges_optional_fields() {
        let pool = connect_memory().await.expect("memory db");
        let stock = create(
            &pool,
            &NewStock {
                sector: Some("Banks".to_string()),
                pe: Some(6.9),
                ..new_stock(Market::Hk, "中國銀行")
            },
        )
        .await
        .expect("created");

        let patched = update(
            &pool,
            stock.id,
            &StockPatch {
                ticker: Some(Some("  3988  ".to_string())),
                pe: Some(Some(7.5)),
                note: Some(Some("  watch  ".to_string())),
                ..Default::default()
            },
        )
        .await
        .expect("patched");
        assert_eq!(patched.ticker.as_deref(), Some("3988"));
        assert_eq!(patched.sector.as_deref(), Some("Banks"));
        assert_eq!(patched.pe, Some(7.5));
        assert_eq!(patched.note.as_deref(), Some("watch"));

        // `null` clears an optional value; whitespace-only text clears too.
        let cleared = update(
            &pool,
            stock.id,
            &StockPatch {
                pe: Some(None),
                note: Some(Some("   ".to_string())),
                ..Default::default()
            },
        )
        .await
        .expect("cleared");
        assert_eq!(cleared.pe, None);
        assert_eq!(cleared.note, None);
        assert_eq!(cleared.ticker.as_deref(), Some("3988"));

        let deactivated = update(
            &pool,
            stock.id,
            &StockPatch {
                is_active: Some(false),
                ..Default::default()
            },
        )
        .await
        .expect("deactivated");
        assert!(!deactivated.is_active);
    }

    #[tokio::test]
    async fn update_records_market_history() {
        let pool = connect_memory().await.expect("memory db");
        let priced = seed_priced_stock(&pool, "HK", "中國銀行", 10.0).await;
        add_buy(&pool, priced, 100.0, 900.0).await;
        assert_eq!(
            market_history_rows(&pool, "HK").await,
            Vec::<(String, f64, f64)>::new()
        );

        update(
            &pool,
            priced,
            &StockPatch {
                note: Some(Some("watch".to_string())),
                ..Default::default()
            },
        )
        .await
        .expect("patched");

        assert_eq!(
            market_history_rows(&pool, "HK").await,
            vec![(crate::store::today().to_string(), 900.0, 1000.0)]
        );
    }

    #[tokio::test]
    async fn reorder_saves_the_complete_market_set() {
        let pool = connect_memory().await.expect("memory db");
        let first = create(&pool, &new_stock(Market::Hk, "第一"))
            .await
            .expect("created");
        let second = create(&pool, &new_stock(Market::Hk, "第二"))
            .await
            .expect("created");
        let third = create(&pool, &new_stock(Market::Hk, "第三"))
            .await
            .expect("created");

        let ordered = reorder(&pool, Market::Hk, &[third.id, first.id, second.id])
            .await
            .expect("reordered");
        let codes: Vec<&str> = ordered.iter().map(|stock| stock.code.as_str()).collect();
        assert_eq!(codes, vec!["第三", "第一", "第二"]);
        let orders: Vec<i64> = ordered.iter().map(|stock| stock.sort_order).collect();
        assert_eq!(orders, vec![1, 2, 3]);
    }

    #[tokio::test]
    async fn reorder_rejects_incomplete_duplicate_and_cross_market_sets() {
        let pool = connect_memory().await.expect("memory db");
        let first = create(&pool, &new_stock(Market::Hk, "第一"))
            .await
            .expect("created");
        let second = create(&pool, &new_stock(Market::Hk, "第二"))
            .await
            .expect("created");
        let us = create(&pool, &new_stock(Market::Us, "VOO"))
            .await
            .expect("created");

        for ids in [
            vec![first.id],                      // partial
            vec![first.id, first.id, second.id], // duplicate
            vec![first.id, second.id, us.id],    // another market's id
            vec![first.id, second.id, 9999],     // an id that exists nowhere
        ] {
            let err = reorder(&pool, Market::Hk, &ids)
                .await
                .expect_err("bad id set");
            assert_validation(&err, "stock_ids");
        }

        // The saved order survived the rejected requests.
        let listed = store::load_stocks(&pool, Some(Market::Hk))
            .await
            .expect("stocks");
        let codes: Vec<&str> = listed.iter().map(|stock| stock.code.as_str()).collect();
        assert_eq!(codes, vec!["第一", "第二"]);
    }

    #[tokio::test]
    async fn reorder_writes_no_market_history() {
        let pool = connect_memory().await.expect("memory db");
        let priced = seed_priced_stock(&pool, "HK", "中國銀行", 10.0).await;
        let other = seed_stock(&pool, "HK", "港燈").await;
        add_buy(&pool, priced, 100.0, 900.0).await;

        reorder(&pool, Market::Hk, &[other, priced])
            .await
            .expect("reordered");

        assert_eq!(
            market_history_rows(&pool, "HK").await,
            Vec::<(String, f64, f64)>::new()
        );
    }

    #[tokio::test]
    async fn remove_deletes_and_records_market_history() {
        let pool = connect_memory().await.expect("memory db");
        let priced = seed_priced_stock(&pool, "HK", "中國銀行", 10.0).await;
        let other = seed_stock(&pool, "HK", "港燈").await;
        add_buy(&pool, priced, 100.0, 900.0).await;

        remove(&pool, other).await.expect("removed");

        assert!(matches!(
            store::load_one(&pool, other).await,
            Err(StoreError::NotFound(_))
        ));
        assert_eq!(
            market_history_rows(&pool, "HK").await,
            vec![(crate::store::today().to_string(), 900.0, 1000.0)]
        );
    }

    #[tokio::test]
    async fn remove_guards_trades_and_dividends() {
        let pool = connect_memory().await.expect("memory db");
        let traded = create(&pool, &new_stock(Market::Hk, "港燈"))
            .await
            .expect("created");
        add_buy(&pool, traded.id, 100.0, 900.0).await;
        let err = remove(&pool, traded.id).await.expect_err("has trades");
        match err {
            ServiceError::Conflict(message) => {
                assert!(message.contains("港燈"));
                assert!(message.contains("1 trade(s)"));
            }
            other => panic!("expected conflict, got {other}"),
        }

        let dividended = create(&pool, &new_stock(Market::Hk, "中國銀行"))
            .await
            .expect("created");
        add_dividend(&pool, dividended.id).await;
        let err = remove(&pool, dividended.id)
            .await
            .expect_err("has dividends");
        assert!(matches!(err, ServiceError::Conflict(_)));
    }

    #[tokio::test]
    async fn remove_missing_is_not_found() {
        let pool = connect_memory().await.expect("memory db");

        let err = remove(&pool, 9999).await.expect_err("missing stock");
        assert_not_found(&err);
    }

    #[tokio::test]
    async fn resolve_finds_by_id_and_by_market_code() {
        let pool = connect_memory().await.expect("memory db");
        let voo = create(&pool, &new_stock(Market::Us, "VOO"))
            .await
            .expect("created");

        assert_eq!(
            resolve(&pool, Some(voo.id), None, None)
                .await
                .expect("by id"),
            (voo.id, Market::Us)
        );
        // A stock_id wins over a conflicting market+code pair.
        let hsbc = create(&pool, &new_stock(Market::Hk, "0005"))
            .await
            .expect("created");
        assert_eq!(
            resolve(&pool, Some(voo.id), Some(Market::Hk), Some("0005"))
                .await
                .expect("id wins"),
            (voo.id, Market::Us)
        );
        assert_eq!(
            resolve(&pool, None, Some(Market::Hk), Some(" 0005 "))
                .await
                .expect("by code"),
            (hsbc.id, Market::Hk)
        );
    }

    #[tokio::test]
    async fn resolve_reports_missing_stocks() {
        let pool = connect_memory().await.expect("memory db");
        create(&pool, &new_stock(Market::Us, "VOO"))
            .await
            .expect("created");

        let err = resolve(&pool, Some(9999), None, None)
            .await
            .expect_err("missing id");
        assert!(matches!(err, StoreError::NotFound(_)));
        assert!(err.to_string().contains("stock 9999 is not registered"));

        let err = resolve(&pool, None, Some(Market::Us), Some("QQQ"))
            .await
            .expect_err("missing code");
        assert!(matches!(err, StoreError::NotFound(_)));
        assert!(
            err.to_string()
                .contains("QQQ is not registered in market US")
        );

        // Neither handle supplied — or a blank code — is the same error.
        for (market, code) in [(None, None), (Some(Market::Us), Some("  "))] {
            let err = resolve(&pool, None, market, code)
                .await
                .expect_err("no handle");
            assert!(matches!(err, StoreError::NotFound(_)));
            assert!(err.to_string().contains("is required"));
        }
    }
}
