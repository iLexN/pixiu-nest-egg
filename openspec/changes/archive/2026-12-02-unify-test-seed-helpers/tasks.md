# Tasks

## 1. New module

- [x] Create `backend/src/test_support.rs` with the vocabulary in design.md; `#[doc(hidden)] pub mod test_support` in `lib.rs`.
- [x] Remove `#[cfg(test)]` from `pub(crate) use book::load_events` in `service/months.rs`.

## 2. service/ test modules

- [x] `service/deposits.rs`: delete `this_month`, `suggestion_of`, `seed_months`, `item_count`, `seed_bank`, `account_amount`, `seed_matured_unreceived` (call sites → `seed_matured_deposit`).
- [x] `service/bonds.rs`: delete `this_month`, `suggestion_of`, `seed_month`, `seed_bank`, `account_amount`, `key_rows`, `seed_item`, `seed_dismissal`, `seed_matured_unreceived` (→ `seed_matured_bond`).
- [x] `service/dividends.rs`: delete `this_month`, `seed_month`, `seed_bank`, `account_amount`, `key_rows`, `seed_item`, `seed_dismissal`, `seed_stock`, `seed_trade` (call sites → `add_hk_buy`); `seed_month` callers pass `&month.to_string()`.
- [x] `service/trades.rs`: delete `set_cash`, `amount`, `seed_stock`, `history_rows` (call sites → `set_broker_cash`, `broker_cash_amount`, `market_history_rows` mapped to `(cost, value)`).
- [x] `service/stocks.rs`: delete `seed_stock`, `seed_priced_stock`, `add_buy`, `history_rows`, `assert_validation`, `assert_not_found`.
- [x] `service/ibkr.rs`: delete `seed_bank`, `seed_month`, `amount`, `broker_id`, `item_count` (call sites → `seed_bank(.., false)` / `account_amount`).
- [x] `service/summary.rs`: delete `add_stock`, `add_buy`, `seed_history`, `previous_month_end`, `near`, `history_rows` (→ `seed_stock`/`seed_priced_stock`, `seed_market_history`, `market_history_rows`).
- [x] `service/cash_movement.rs`: delete `seed_account`, `amount` (→ `account_amount`).
- [x] `service/cash_accounts.rs`: delete `bank`, `card`, `balance`, `hkd_broker` (→ `seed_bank`, `account_amount`, `broker_id`); add `seed_card` to test_support if `card` is the only card-role seed.
- [x] `service/yearly.rs`: `seed_stock_with_buy` stays local as-is — it routes through `stocks::insert_stock`/`trades::insert_trade`, not raw SQL.
- [x] `service/export.rs`, `prices.rs`: delete `add_stock`/`add_buy` copies → `seed_stock`/`add_buy`.

## 3. store/ + routes/ test modules

- [x] `store/months.rs`: delete `seed_month`.
- [x] `store/ibkr.rs`: delete `seed_bank`, `broker_id`.
- [x] `store/cash_accounts.rs`: delete `seed_bank` (call sites → `seed_bank(&pool, label, 100.0, default)`).
- [x] `routes/forecast.rs`: delete `seed_bank`, `seed_month`.
- [x] `routes/bonds.rs`: delete `seed_matured_unreceived` (→ `seed_matured_bond`).
- [x] `routes/trades.rs`: delete `seed_stock` (keep local `seed_trade`).
- [x] `routes/overview.rs`: delete `seed_broker` (→ `set_broker_cash`).

## 4. tests/

- [x] `tests/common/mod.rs`: `seed_cash` kept as a thin delegate (encodes "HS = receipt default"); delete `cash_amount`, `history_rows`, `history_count`, `ym_add`; add `pub use wealth_backend::test_support::*`.
- [x] Call sites: `seed_cash` unchanged (delegate), `cash_amount` → `account_amount`, `history_rows` → `market_history_rows`, `history_count` → `market_history_count`.

## 5. Verify

- [x] `cargo test` green; `cargo clippy --all-targets -- -D warnings`; `cargo fmt --check`.
- [x] `rg 'fn seed_bank|fn seed_month|fn account_amount' backend/` returns only `test_support.rs`.
