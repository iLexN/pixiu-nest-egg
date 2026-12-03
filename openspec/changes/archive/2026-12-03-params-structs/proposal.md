# Proposal

## Why

14 functions in `backend/` carry `#[allow(clippy::too_many_arguments)]` to suppress the >7-param lint. Most are store `insert_*`/`update_*`/`upsert_*` functions whose parameter lists mirror table columns, plus `calc::overview::liquidity_tiers`. The positional lists are a real hazard: e.g. `insert_stock` takes four consecutive `Option<f64>` args (`pe`, `eps`, `high52`, `low52`) and three consecutive `Option<String>` args (`ticker`, `exchange`, `sector`), so a transposed call compiles silently and stores wrong data. Three of the allows are vestigial — the functions are already at or under 7 params. With `-D warnings` the lint is already an error, so the allows are the only thing standing between the codebase and the params-struct pattern `trades::insert_trade(&ValidatedTrade)` and `calc`'s `*Input` structs already use.

## What Changes

- Introduce 8 params structs; each lives `pub` in the same module as its function:
  - `store::stocks::StockFields` — shared by `insert_stock`/`update_stock` (11 writable columns; `market`/`sort_order`/`id`/`is_active` stay regular args)
  - `store::months::MonthFields` — shared by `insert_month`/`update_month` (all 9 params incl. `month_key`/`now`)
  - `store::months::MonthItemFields` — `insert_item`
  - `store::mpf::MpfAccountFields` — shared by `insert_account`/`update_account` (`sort_order`/`id` stay args)
  - `store::cash_accounts::CashAccountFields` — shared by `insert`/`update` (`id` stays arg)
  - `store::aia::AiaEventFields` — `insert_event`
  - `store::year_review::YearReviewFields` — `upsert_record`
  - `calc::overview::LiquidityTiersInput` — `liquidity_tiers`, matching `MoneyMasterInput`/`LiveTotalsInput`
- Delete all 14 `#[allow(clippy::too_many_arguments)]` attributes; `trades::update_trade` (6 args) and `forecast::insert_item` (7 args) get no signature change — their allows are just removed.
- Add `too_many_arguments = "forbid"` under `[workspace.lints.clippy]` so the attribute cannot be reintroduced (a nested `#[allow]` cannot override `forbid`, unlike `deny` or `-D warnings`).

## Capabilities

### New Capabilities

_(None — pure refactor; `.openspec.yaml` sets `skip_specs: true`.)_

### Modified Capabilities

_(None — all HTTP contracts, stored data, and calculated values remain unchanged.)_

## Impact

- **Backend store**: `store/{stocks,months,mpf,cash_accounts,aia,year_review,forecast,trades}.rs` — new structs, slimmer signatures.
- **Backend service**: `service/{stocks,aia,cash_accounts,months/write,months/book,mpf,year_review,overview,yearly}.rs` — call sites build named structs.
- **Backend calc**: `calc/overview.rs` — `LiquidityTiersInput` + test call sites.
- **Workspace**: `Cargo.toml` gains the `forbid` lint entry.
- **Frontend / OpenAPI / DB / specs / docs**: No changes.
