# Design

## Context

See `proposal.md` for motivation and scope. Under ADR-0005, `routes/` holds thin HTTP adapters and `service/` owns domain rules and multi-store workflows. Under ADR-0007, `market_history` rows are written **after** a stock- or trade-mutating write commits via `service::summary::record_market`, never inside the write transaction and never on read.

Today `routes/stocks.rs` holds every 股票 write rule directly (code trim, per-market uniqueness, `price_updated_at` stamping/clearing, reorder completeness validation, trade/dividend delete guard, and three private patch helpers duplicating `crate::patch`), `service::trades::resolve_stock` sits in `service::trades` only because `service::stocks` did not exist, and all six stock/trade HTTP write routes remember to call `service::summary::record_market` by hand.

## Goals / Non-Goals

**Goals:**

- Put every 股票 write invariant and stock lookup behind one `service::stocks` module (`resolve`, `create`, `update`, `reorder`, `remove`), reusing `crate::patch` and matching `service::manual_assets` in shape.
- Enclose post-commit `service::summary::record_market` inside `service::stocks::{create, update, remove}` and `service::trades::{create, update, remove}` so HTTP adapters in `routes/` never call `record_market`.
- Preserve every HTTP status code, validation message, conflict payload, OpenAPI schema, and `market_history` behavior byte-for-byte.

**Non-Goals:**

- Relocating `backend/src/prices.rs` (shared with the `import_prices` CLI; already calls `record_market` per touched market).
- Moving `routes/trades.rs::update`'s PATCH merge/validation into `service::trades` (tracked separately with other route PATCH merges).
- Pulling `record_market` inside the write transaction (ADR-0007 explicitly keeps it post-commit).

## Decisions

### 1. Shape of `service::stocks` mirrors `service::manual_assets`

**Rationale:** `create(pool, body: &NewStock) -> Result<Stock, ServiceError>`, `update(pool, id, patch: &StockPatch) -> Result<Stock, ServiceError>`, `reorder(pool, market, stock_ids: &[i64]) -> Result<Vec<Stock>, ServiceError>`, and `remove(pool, id) -> Result<(), ServiceError>` each own their domain validation, store calls, post-commit `record_market` (except `reorder`, which only updates `sort_order`), and reload — so `routes/stocks.rs` shrinks to extract → parse market (where needed) → call → wrap `Json` / `StatusCode`.

`update` replaces `routes/stocks.rs`'s private `patched_optional` / `patched_trimmed` with `crate::patch::{merge_num, merge_text}`. `create` trims optional text via a small local helper (`trimmed`) or `merge_text(Some(opt), None)` — keeping exact whitespace-to-None semantics.

**Alternatives considered:**
- Keeping `routes/stocks.rs` calling `store::stocks` directly for `reorder` — rejected: `reorder` enforces the domain invariant "must contain every `{market}` stock id exactly once", which belongs in `service::stocks` alongside the other stock writes.

### 2. Move `resolve_stock` from `service::trades` to `service::stocks::resolve`

**Rationale:** `resolve_stock` only queries `store::stocks::{load_one, find_by_code}` and is used by both trades and dividends (via `routes/mod.rs::resolve_stock`). Moving it to `service::stocks::resolve` eliminates the awkward dependency from dividends onto `service::trades` with a single caller update in `routes/mod.rs`.

### 3. `service::trades::remove` returns `Result<(), ServiceError>` and owns `record_market`

**Rationale:** Today `service::trades::remove` returns `Result<bool, ServiceError>` without knowing the trade's `market`, forcing `routes/trades.rs::remove` to pre-load the trade just to call `record_market`. Loading `store::load_one(pool, id)` at the start of `service::trades::remove` yields `StoreError::NotFound` when missing (matching `service::deposits::delete`, `service::dividends::delete`, `service::bonds::delete`, and `service::stocks::remove`) and gives `market` for post-commit `record_market(pool, market)`. `service::trades::create` and `service::trades::update` already receive `market` and call `record_market(pool, market)` right after `tx.commit()`.

### 4. Narrow `service::summary::record_market` to `pub(crate)`

**Rationale:** Once `routes/stocks.rs` and `routes/trades.rs` stop calling `record_market`, its only callers are `service::stocks`, `service::trades`, and `crate::prices::apply`. Marking it `pub(crate)` removes it from the library's public surface while keeping `prices::apply` working unchanged.

## Risks / Trade-offs

- **Existing `service::trades` unit tests now invoke `record_market`** → When a stock has no `manual_price`, `record_market` is a cheap no-op (`totals.market_value` is `None`); when a stock is priced, tests can directly assert `market_history` rows at the `service::trades` seam.
- **`routes/trades.rs::remove` error message on 404** → `store::trades::load_one` already returns `StoreError::NotFound(format!("trade {id} not found"))`, identical to what `routes/trades.rs::remove` previously returned before calling `service::trades::remove`.
