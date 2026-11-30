# Design

## Context

See `proposal.md` for motivation and scope. Under ADR-0005 and ADR-0010, multi-store write workflows belong in `service/` behind `ServiceError`, `service::cash_movement` owns Cash account mutations (`credit`, `reverse`, `refund`, `shift`, `debit_bank`, `apply_to_broker`), and `store::months::retire_candidate` deletes a keyed month item in whichever month it sits plus every dismissal tombstone for that key.

Today, `service::deposits::delete` enforces this pattern: `store::deposits::delete_deposit` accepts only `&mut sqlx::SqliteConnection`, so `routes/deposits.rs` must call `service::deposits::delete`. By contrast, `routes/dividends.rs::remove`, `routes/bonds.rs::remove`, and `routes/bonds.rs::remove_coupon` call pool-taking store delete functions directly, bypassing both `cash_movement::reverse` and `months::retire_candidate`.

## Goals / Non-Goals

**Goals:**

- Close all three receipt-domain delete paths (`派息`, `票面息`, `債券`) behind transaction-owning `service/` entry points that atomically reverse recorded Cash account credits and retire Candidates + dismissals before deleting rows.
- Prevent future bypasses structurally by making the underlying `store/` delete functions `&mut sqlx::SqliteConnection`-only (matching `store::deposits::delete_deposit`).
- Keep HTTP status codes (`204 No Content`, `404 Not Found`), OpenAPI schemas, and frontend behavior unchanged.

**Non-Goals:**

- Merging `service::cash_movement` with `store::months` Candidate sync, or adding a generic async-closure transition wrapper across `dividends::update` and `bonds::update_coupon`.
- Changing `(Some, Some)` `received_amount` edits on already-received dividends or coupons.
- Changing `DELETE /api/deposits/{id}` (which deliberately refuses received deposits with `409`) or frontend delete confirmation copy.

## Decisions

### 1. Keep `service::cash_movement` strictly cash-only; compose cash reversal + Candidate retirement directly in `service::dividends` and `service::bonds`

**Rationale:** The Cash movement and Candidate catalogue modules are intentionally separate because event × cash × item combinations vary across domains (e.g., US dividends credit IBKR USD with no month item; HK trades suggest month items with no cash movement). A generic async-closure transition helper across just two update call sites (`dividends::update` and `bonds::update_coupon`) would have an interface nearly as complex as the 20-line `match` it replaces. Composing `cash_movement::reverse` and `months::retire_candidate` directly inside `service::dividends::delete`, `service::bonds::delete_coupon`, and `service::bonds::delete` keeps each seam narrow and explicit.

**Alternatives considered:**
- Unifying cash credit/reversal and Candidate recording/retirement in a single receipt-lifecycle module — rejected: couples `cash_movement` to `store::months`/`calc::Candidate` and adds closure boilerplate for two call sites.

### 2. Allow deleting received records and undo recorded side effects (rather than refusing `409`)

**Rationale:** Both `bonds` ("editable and deletable regardless of status", "deletion is always permitted") and `stock-dividends` already allow deleting received records, and every receipt already stores `credited_account_id`/`credited_amount` specifically for exact reversal (ADR-0010). Undoing the recorded credit (skipping deleted accounts via `cash_movement::reverse`) and retiring the Candidate (`months::retire_candidate`) honors existing UX while fixing the accounting leak.

**Alternatives considered:**
- Refusing received deletes with `409 Conflict` to mirror `定期` — rejected: breaks existing delete-regardless-of-status behavior in `bonds` and `stock-dividends` specs.

### 3. Connection-only store delete functions + targeted credit loaders

**Rationale:**
- `store::dividends::delete_dividend(conn: &mut SqliteConnection, id: i64)` (replaces pool-taking version). `service::dividends::delete(pool, id)` opens a transaction, calls `dividends::credit(&mut tx, id)` (which already returns `StoreError::NotFound("dividend {id} not found")`), runs `cash_movement::reverse(&mut tx, credit, &now)`, calls `months::retire_candidate(&mut tx, &CandidateKey::Div(id))`, calls `dividends::delete_dividend(&mut tx, id)`, and commits.
- `store::bonds::delete_coupon(conn: &mut SqliteConnection, id: i64)` (replaces pool-taking version). `service::bonds::delete_coupon(pool, id)` opens a transaction, calls `bonds::coupon_credit(&mut tx, id)` (returns `StoreError::NotFound("coupon {id} not found")`), runs `cash_movement::reverse`, retires `CandidateKey::Coupon(id)`, calls `bonds::delete_coupon(&mut tx, id)`, and commits.
- `store::bonds::delete_with_coupons(conn: &mut SqliteConnection, id: i64)` replaces both `delete_with_coupons(pool, id)` and `delete_with_coupons_tx(conn, id)` with a single connection-taking entry point. Add `store::bonds::bond_credit(&mut tx, id) -> Result<Option<Credit>, StoreError>` (returns `StoreError::NotFound("bond {id} not found")` if absent) and `store::bonds::coupon_credits_for_bond(&mut tx, bond_id) -> Result<Vec<(i64, Option<Credit>)>, StoreError>` (ordered by `id`) so `service::bonds::delete(pool, id)` reverses the bond credit, retires `CandidateKey::BondEnd(id)`, then loops every child `(coupon_id, credit)` to reverse its credit and retire `CandidateKey::Coupon(coupon_id)` before deleting coupons and the bond in one transaction.

Because ADR-0005 forbids `pool.begin()` in `routes/`, removing the pool-taking delete functions makes bypassing `service/` a compile error.

### 4. Return `Result<(), ServiceError>` (or `StoreError`) from the three delete entry points

`service::dividends::delete`, `service::bonds::delete_coupon`, and `service::bonds::delete` only perform `StoreError`-producing operations (`cash_movement::reverse`, `months::retire_candidate`, and `store::*` all return `StoreError`). Returning `Result<(), StoreError>` avoids unnecessary error wrapping while mapping cleanly into `ApiError` in `routes/` (`NotFound` → 404).

## Risks / Trade-offs

- **Bond with many coupons in one transaction** → SQLite handles tens of coupon reversals/retirements in a single transaction effortlessly; every credit reversal uses the same `now` timestamp and rolls back atomically if any query fails.
- **Reversal can move a Cash account balance negative** → Deliberate and already specified by `cash-accounts` ("receipt reversals adjust it without that check"); `cash_movement::reverse` already implements this rule.
- **Retiring an already-absent Candidate on unreceived deletes** → `months::retire_candidate` is an idempotent `DELETE WHERE auto_key = ?`; safe no-op when nothing was accepted or dismissed, and cleans up accepted-pending items or tombstones when present.
