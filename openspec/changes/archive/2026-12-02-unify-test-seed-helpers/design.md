# Design — unify test-seed helpers

## Shape

One `#[doc(hidden)] pub mod test_support` at `backend/src/test_support.rs`, compiled always. `pub` because `backend/tests/` binaries link the lib and cannot see `pub(crate)` or `#[cfg(test)]` items; doc-hidden because it is a test surface, not app API. Helpers take `&SqlitePool`; raw SQL inserts (the same statements the copies run today), `.unwrap()`/`.expect()` panic-on-failure, fixed `'2026-01-01T00:00:00'` timestamps — all matching current convention.

## The vocabulary

| Helper | Replaces |
|---|---|
| `this_month()`, `previous_month_end()`, `ym_add(ym, n)` | deposits/bonds/dividends `this_month`, summary `previous_month_end`, common `ym_add` |
| `seed_bank(pool, label, amount, is_default)` | 8 copies: deposits(4-param), bonds/dividends/store-ibkr(`pool` only, HS/0/true), service-ibkr/routes-forecast(label,amount), store-cash_accounts(label,default→`insert()`), common `seed_cash` |
| `account_amount(pool, id)` | deposits/bonds/dividends `account_amount`, ibkr `amount`, cash_movement `amount`, service-cash_accounts `balance`, common `cash_amount` |
| `broker_id(pool, currency)`, `set_broker_cash(pool, currency, amount)`, `broker_cash_amount(pool, currency)` | ibkr `broker_id`, cash_accounts `hkd_broker`, trades `set_cash`/`amount`, routes-overview `seed_broker` |
| `seed_stock(pool, market: &str, code)`, `seed_priced_stock(…, price)` | stocks/dividends/routes-trades `seed_stock`, stocks `seed_priced_stock`, summary `add_stock`, prices `add_stock` |
| `add_buy(pool, stock_id, shares, total)` (US_FEE, 2026-01-01) | stocks/summary/prices/export `add_buy` |
| `add_hk_buy(pool, stock_id, date, shares, total)` (HK_TOTAL) | dividends `seed_trade` |
| `seed_matured_deposit(pool)`, `seed_matured_bond(pool)` | deposits/routes-bonds `seed_matured_unreceived` (renamed by concept) |
| `seed_market_history(pool, market, recorded_on, cost, value)` | summary `seed_history` (HK-hardcoded → market param) |
| `market_history_rows(pool, market)`, `market_history_count(pool)` | summary/stocks/trades `history_rows`, common `history_rows`/`history_count` |
| `seed_month(pool, ym)`, `seed_months(pool, &[&str])` | 5 copies + deposits' plural; dividends' `NaiveDate` param → caller passes `&month.to_string()` |
| `seed_item`, `seed_dismissal`, `item_count`, `key_rows` | bonds/dividends/deposits/ibkr copies |
| `suggestion_of(pool, month: NaiveDate, auto_key)` | deposits/bonds copies (calls `months::load_events` + `calc::build_suggestions`) |
| `near(a, b)` | summary `near` |
| `assert_validation(err, field)`, `assert_not_found(err)` — `pub(crate)` | stocks copies; crate-only (tests/ don't assert on `ServiceError`) |

## Why raw SQL through `&SqlitePool`

Q2 grilling decision: one signature per concept, raw SQL stays — every copy already does this; the win is writing the column list once. The `store/cash_accounts` and `service/cash_accounts` copies that go through `insert`/`create` switch to raw SQL like the rest (one mechanism per concept).

## Visibility notes

- `test_support` internals may call `pub(crate)` items (`store::cash_accounts::{broker,set_amount}`, `store::today`, `service::months::load_events`) — all reachable from inside the crate.
- `service/months.rs`: `#[cfg(test)]` removed from `pub(crate) use book::load_events` — the fn is already compiled in prod (`months/read.rs` calls it); the gate only hid it from `test_support`.
- `assert_*` stay `pub(crate)`: `ServiceError` is assert-shaped for service tests, not HTTP tests.

## tests/common convergence

`common/mod.rs` keeps HTTP plumbing (`app`, `app_with_pool`, `send`, `create_stock`, `create_buy`, `create_deposit`, `create_family_deposit`, `set_price`, `buy_trade`, `approx`, `json!`/`StatusCode` re-exports) and gains `pub use wealth_backend::test_support::*`. Call sites: `seed_cash(&pool, "HS", x)` → `seed_bank(&pool, "HS", x, true)`, `seed_cash(&pool, "渣打", x)` → `seed_bank(&pool, "渣打", x, false)`, `cash_amount` → `account_amount`, `history_rows` → `market_history_rows`, `history_count` → `market_history_count`. `ym_add` keeps its name via the glob re-export.

## What does NOT move

Per-domain entity builders/readers (`new_bond`, `body`, `validated`, `new_dividend`, `seed_dividend`, `seed_bond`, `seed_coupon`, `receive_*`, `dep_start_amount`, `stored_debit`, `stored_rate`, `seed_plan`, `bond_end_item`, `deposit_count`, `insert_plan_item`, `add_dividend`, `empty_patch`, `item`, `candidate`, `forecast_input`, `stock`, `policy`, `figures`, `balance_patch`, `income_patch`, `history_count` in mpf, `stored`, `mv`, `fields`, `new_deposit`), `parity_*` seeders, `db.rs` migration fixtures (`unmigrated_memory`, `apply_versions`, `seed_0027_fixtures`, `assert_ts_normalized`, `table_names`), `book.rs` test internals (`insert`, `past`, `future`, `month_key`, `row`), `store/market_history`'s 4-column `history` reader, `routes/trades`' constant-valued `seed_trade`, `store/mpf`'s `insert_account`/`record`, `trades`' `seed_legacy_trade`.

## Risks

- `#[doc(hidden)] pub` puts test helpers in the lib surface — accepted (ADR-0001, local app).
- Merged signature `seed_bank(pool, label, amount, is_default)` computes `sort_order = MAX+1` (deposits' canonical body) — safe superset of the copies that hardcoded `1`.
