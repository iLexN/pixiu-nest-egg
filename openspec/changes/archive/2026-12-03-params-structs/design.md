# Design

## Context

See `proposal.md`. Two precedents already exist in the codebase: `store::trades::insert_trade(pool, stock_id, &ValidatedTrade, note, settled)` passes a struct across the store boundary, and `calc/overview.rs` holds `LiveTotalsInput`, `MoneyMasterInput`, `OverviewGoalsInput` — named input structs for calc functions with many parameters. This change extends that pattern to the store write functions that still take flat column lists, and to `liquidity_tiers`, the last bare-args holdout in `calc/overview.rs`.

Current state per function (clippy fires at 8+ params):

| Function | Params | Disposition |
|---|---|---|
| `stocks::insert_stock` | 14 | `StockFields` |
| `stocks::update_stock` | 14 | `StockFields` (shared) |
| `months::insert_month` / `update_month` | 10 | `MonthFields` (shared) |
| `aia::insert_event` | 9 | `AiaEventFields` |
| `mpf::update_account` | 9 | `MpfAccountFields` (shared) |
| `year_review::upsert_record` | 9 | `YearReviewFields` |
| `calc::liquidity_tiers` | 9 | `LiquidityTiersInput` |
| `months::insert_item` | 8 | `MonthItemFields` |
| `mpf::insert_account` | 8 | `MpfAccountFields` (shared) |
| `cash_accounts::update` | 8 | `CashAccountFields` (shared) |
| `cash_accounts::insert` | 7 | `CashAccountFields` (shared) — under threshold, but takes the struct for symmetry with `update` |
| `forecast::insert_item` | 7 | vestigial — delete `#[allow]` only |
| `trades::update_trade` | 6 | vestigial — delete `#[allow]` only |

## Goals / Non-Goals

**Goals:**

- `rg "too_many_arguments" backend/` returns zero hits.
- `too_many_arguments = "forbid"` in `[workspace.lints.clippy]` — an `#[allow]` on this lint becomes a compile error, so the pattern cannot regress.
- Every new signature keeps the same SQL, same bind order, same stored values: zero behavior drift.

**Non-Goals:**

- No struct reuse of `models::New*` request bodies — they are the API contract (`Deserialize`/`ToSchema`) and mismatch store needs anyway (`NewCashAccount.amount` is `Option<f64>` where the store wants resolved `f64`; update paths carry derived/audit fields like `price_updated_at`, `now`, `prev_next_pay_date` that `New*` lacks). Store-local `*Fields` structs keep the layer boundary clean.
- No `AGENTS.md` rule — enforcement is mechanical (`forbid`), per decision.
- Frontend, specs, docs, migrations — untouched.

## Decisions

### 1. One `*Fields` struct per writable-column set, shared by insert/update pairs

Insert/update pairs write the same columns, so they share one struct rather than two near-identical `New*`/`Update*` types: `insert_stock(pool, market, sort_order, &StockFields)` and `update_stock(pool, id, is_active, &StockFields)`. Pair-specific scalars stay regular args — they are few, differently typed (`Market` vs `i64`), and identity/ordering concerns rather than row data. `months::insert_month`/`update_month` take identical params, so both collapse to `(pool, &MonthFields)` with `month_key` and `now` inside the struct — they are row data (the PK and the audit timestamp).

`cash_accounts::insert` is under the threshold (7 params) but takes `CashAccountFields` anyway: leaving it positional while `update` takes the struct would keep the hazard and look like an oversight.

### 2. Field types: borrowed strings, owned scalars

String fields normalize to `&'a str` / `Option<&'a str>` regardless of whether the old signature took `Option<String>`, `&Option<String>`, or `Option<&str>` — callers `.as_deref()` from `body`/locals without moving (AIA's `now` is reused by `apply_payment_to_policy` after the insert; `mpf::update_account`'s `trustee: &Option<String>` becomes `trustee: Option<&'a str>` inside `MpfAccountFields`). sqlx binds `Option<&str>` identically to `Option<String>`, so SQL is untouched. Scalars (`f64`, `bool`, `i64`, `i32`, `Market`, `Currency`, `CashRole`) copy by value. `YearReviewFields` and `LiquidityTiersInput` have no string fields and carry no lifetime.

### 3. Naming: `*Fields` in store, `*Input` in calc

`StockFields`, `MonthFields`, `MonthItemFields`, `MpfAccountFields`, `CashAccountFields`, `AiaEventFields`, `YearReviewFields` read as "the writable columns". `New*` would collide with `models::New*` request bodies; `*Input` follows the calc convention (`MoneyMasterInput`) and stays for `LiquidityTiersInput`.

### 4. Enforcement via `forbid`, not `deny`

`-D warnings` already made this lint an error — the `#[allow]`s exist precisely because an item-level `#[allow]` suppresses `deny`/`-D warnings`. `forbid` is the only lint level a nested `#[allow]` cannot override. It is stronger than the workspace's other clippy entries (`warn`-level editor-parity lints): deliberate, since the intent is "never this pattern again", not "prefer not". The verify step includes a temporary `#[allow]` smoke test that must fail to compile.

## Risks / Trade-offs

- **`sort_order` on `cash_accounts::update`** is written but never changes (service passes `existing.sort_order`). It stays in `CashAccountFields` so the UPDATE statement is byte-for-byte unchanged.
- **Call-site churn**: ~15 sites across `service/` + test modules; all mechanical — each positional arg becomes a named field. Test seeds in `service/yearly.rs`, `service/months/book.rs`, `service/mpf.rs` build structs with `..Default`-free literals (structs have no `Default`; every field is spelled out, matching current explicitness).
- **Lifetime noise**: six structs carry `<'a>`; the alternative (owned `String` fields) would force clones at call sites and consumes values callers still need.
