# Tasks

## 1. Store params structs

- [x] 1.1 `store/stocks.rs`: add `StockFields<'a>` (code, ticker, exchange, sector, manual_price, price_updated_at, pe, eps, high52, low52, note); `insert_stock(pool, market, sort_order, &StockFields)`, `update_stock(pool, id, is_active, &StockFields)`; update `service/stocks.rs` create+update and `service/yearly.rs` `seed_stock_with_buy`.
- [x] 1.2 `store/months.rs`: add `MonthFields<'a>` (month_key, start_cash, salary, total_assets, liquid_assets, pool_input, end_cash_override, note, now) shared by `insert_month`/`update_month`, and `MonthItemFields<'a>` (month, category, label, amount, exclude_from_living, auto_key, note) for `insert_item`; update `service/months/write.rs` (upsert + create_item) and `service/months/book.rs` test sites.
- [x] 1.3 `store/mpf.rs`: add `MpfAccountFields<'a>` (label, trustee, contributions, balance, plan_name, member_no); `insert_account(pool, &fields, sort_order)`, `update_account(conn, id, &fields)`; update `service/mpf.rs` create/update + test sites.
- [x] 1.4 `store/cash_accounts.rs`: add `CashAccountFields<'a>` (label, currency, role, amount, is_default_receipt, sort_order) shared by `insert`/`update`; update `service/cash_accounts.rs`.
- [x] 1.5 `store/aia.rs`: add `AiaEventFields<'a>` (policy_id, kind, event_date, amount_usd, note, prev_next_pay_date, prev_remaining_years, now) for `insert_event`; update `service/aia.rs` `create_event`.
- [x] 1.6 `store/year_review.rs`: add `YearReviewFields` (year + 7 `Option<f64>` figures) for `upsert_record`; update `service/year_review.rs` update.
- [x] 1.7 Delete the vestigial `#[allow]` on `trades::update_trade` (6 args) and `forecast::insert_item` (7 args) — no signature changes.

## 2. Calc input struct

- [x] 2.1 `calc/overview.rs`: add `LiquidityTiersInput` (salary, semi_total, hk, bonds, ibkr, aia, mpf, manual_short, manual_long); `liquidity_tiers(&input)`; update `service/overview.rs` call site + the 3 test sites in `calc/overview.rs`.

## 3. Enforce

- [x] 3.1 Add `too_many_arguments = "forbid"` to `[workspace.lints.clippy]` in `Cargo.toml`; confirm a temporary `#[allow(clippy::too_many_arguments)]` fails to compile, then revert it; `rg "too_many_arguments" backend/` returns zero hits.

## 4. Verification

- [x] 4.1 Run `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`; restart the detached `wealth-backend` on `http://127.0.0.1:8787` and confirm the API answers.

## Workflow follow-up

- Archive the change with `openspec-archive-change` once implementation and verification pass.
