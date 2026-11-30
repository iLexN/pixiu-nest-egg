# Design

## Context

See `proposal.md` for motivation and scope. Under ADR-0005, `routes/` holds thin HTTP adapters and `service/` owns domain rules and multi-store workflows. The dividends, bonds, trades, and deposits resources still leak their PATCH merges (and in places their whole write composition) into `routes/`: `service::dividends::update` and `service::bonds::update_coupon` accept pre-merged `DividendUpdate`/`CouponUpdate` structs, while `routes/deposits.rs::update`, `routes/bonds.rs::{create, update}`, `routes/dividends.rs::create`, and `routes/bonds.rs::create_coupon` bypass `service/` and call `store::`/`calc::` directly.

Patch input types (`DividendPatch`, `TradePatch`, `DepositPatch`, `BondPatch`, `BondCouponPatch`) already live in `models/` and validators (`calc::{validate_dividend, validate_coupon, validate_trade, validate_deposit, validate_bond}`) in `calc/` — both importable from `service/` without layering violations. `service::stocks::{create, update}` (from `stock-write-seam`) is the shape template.

## Goals / Non-Goals

**Goals:**

- Every write for dividends, bonds (bond + coupons), trades, and deposits crosses `service/` with a `pool, [id,] &Input -> Result<Row, ServiceError>` signature; the service loads `existing`, merges, validates, transacts, and returns the reloaded row.
- Routes for these resources contain zero `store::`, `calc::`, or `crate::patch` merge references.
- Preserve every HTTP status code, `FieldError` message, conflict payload, and OpenAPI schema byte-for-byte.

**Non-Goals:**

- `family`, `aia`, `forecast`, `fx`, `yearly`, `months` route→`store::` write bypasses — plain CRUD composition, no domain-merge depth; logged as a follow-up candidate.
- Receipt lifecycle semantics (`cash_movement` credit/reverse, Candidate record/retire) — unchanged, they already live in `service::`.
- Any behavior change to gross↔net resolution, snapshotting, `rate_derived`, market immutability, or HkTotal/UsFee derivation — moved verbatim.

## Decisions

### 1. Signature: `service::X::{create, update}(pool, [id,] &Input) -> Result<Row, ServiceError>`

**Rationale:** The service loads `existing` (`StoreError::NotFound` → `ServiceError::NotFound`), performs the merge + `calc::validate_*` (`Vec<FieldError>` → `ServiceError::Validation`), runs the write/transaction, and returns `store::load_one`/`load_bond`/`load_coupon` reloaded. `bank_in`/`account_id`/`refresh_snapshots`/`gross_amount` stay as `Option` fields on the patch; `service::stocks::update` is the established shape.

**Alternatives considered:**
- Keeping resolved/validated input structs (`DividendUpdate`, `CouponUpdate`) — rejected: leaves the merge reachable only through HTTP, which is the depth problem this change closes. Both structs are deleted.

### 2. Per-resource logic that moves

- **`service::dividends`** — `create(pool, &NewDividend) -> Result<Dividend, ServiceError>`: `service::stocks::resolve` + snapshot derivation (explicit `shares_held`/`buy_cost` win, else derived from trades ≤ `pay_date`) + `validate_dividend` + `store::insert_dividend` + reload. `update(pool, id, &DividendPatch)`: additionally `refresh_snapshots` re-derivation, gross+received mutual exclusion (`Validation` on `gross_amount`), gross→net via stored-or-patched `withholding_tax`, un-receive clearing `withholding_tax`, 現價 snapshot on NULL→Some 收訖 (`store::stocks::manual_price`), `merge_num`/`merge_text` for the rest, then the existing transaction (row update + `match (before, after)` credit/reverse + Candidate record/retire). Helpers `derive_snapshots`/`net_from_gross` move from `routes/dividends.rs` into `service/dividends.rs` (or `calc/` if they are already pure — follow the current definition).
- **`service::bonds`** — new `create(pool, &NewBond)` and `update(pool, id, &BondPatch)` wrap validate + `store::{insert_bond, update_bond}`; new `create_coupon(pool, &NewBondCoupon)` wraps bond existence + `validate_coupon` + `store::insert_coupon`; `update_coupon(pool, id, &BondCouponPatch)` absorbs the `CouponUpdate` merge (bond existence, `merge_text`/`merge_num` fields) then runs the existing credit/reverse transaction.
- **`service::trades::update(pool, id, &TradePatch) -> Result<Trade, ServiceError>`** — absorbs `service::stocks::resolve` for `stock_id`, market immutability (`Validation` on `stock_id`, "cannot change a trade's market"), `input_mode` default, note trim, and the `InputMode::{HkTotal,UsFee}` authoritative-figure re-derivation, then the existing reverse-then-apply settlement transaction.
- **`service::deposits::update(pool, id, &DepositPatch) -> Result<Deposit, ServiceError>`** — new; absorbs the `rate_derived` NULL preservation (`patch.rate` wins; absent keeps `None` when `existing.rate_derived`) and the `merge_text`/`merge_num` merges + `validate_deposit` + `store::update_deposit`.

### 3. Error mapping stays identical

Every `ApiError::field` / `ApiError::Validation` the routes produce becomes `ServiceError::Validation(Vec<FieldError>)` with the same field names and message strings; `StoreError::NotFound` propagates as `ServiceError::NotFound` with unchanged messages. The `backend/tests/` HTTP suite and `routes/` unit tests asserting 400/404/409 behavior stay green unmodified — where a `routes/` test only exercises moved merge logic through the HTTP layer, it stays; new coverage goes into `service/` inline tests.

## Risks / Trade-offs

- **`service::trades::update` signature churn** — gains `&TradePatch` instead of resolved inputs; its `record_market` post-commit call is unaffected (market still resolved before the tx).
- **Route unit tests calling `service::` internals** — `routes/trades.rs` tests exercise market-immutability via HTTP and keep passing since `ServiceError::Validation` maps to the same 400 body.
- **Reload-on-return doubles a query** — same pattern as `service::stocks`; the route previously reloaded anyway, so the wire behavior is unchanged.
