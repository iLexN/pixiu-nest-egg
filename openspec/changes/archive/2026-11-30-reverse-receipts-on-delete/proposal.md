# Proposal

## Why

Deleting a 收訖'd 派息 (`DELETE /api/dividends/{id}`), 票面息 (`DELETE /api/coupons/{id}`), or 債券 (`DELETE /api/bonds/{id}`) currently bypasses `service/` and runs a raw SQL `DELETE`, leaving phantom money in the credited Cash account and an orphaned `div:<id>`, `coupon:<id>`, or `bond-end:<id>` item (and dismissal tombstones) in 月結. Closing this delete seam brings all three deletes into line with ADR-0010 ("recorded with the event so it can be undone exactly") and makes bypassing the write seam impossible by construction.

## What Changes

- Route `DELETE /api/dividends/{id}`, `DELETE /api/coupons/{id}`, and `DELETE /api/bonds/{id}` through transaction-owning `service/` functions (`service::dividends::delete`, `service::bonds::delete_coupon`, `service::bonds::delete`) instead of raw SQL deletes.
- On dividend delete: atomically reverse any recorded Cash account credit (HK HKD or US IBKR USD, skipping a deleted account) and retire `div:<id>` items and dismissals in any month before deleting the row.
- On coupon delete: atomically reverse any recorded Cash account credit (skipping a deleted account) and retire `coupon:<id>` items and dismissals in any month before deleting the row.
- On bond delete: atomically reverse the bond's recorded principal credit and every child coupon's recorded credit (skipping deleted accounts), and retire `bond-end:<id>` plus every child `coupon:<cid>` item and dismissal in any month before deleting the coupons and bond.
- Unreceived deletes also retire any accepted-pending month item or dismissal tombstone for the deleted key(s).
- Make `store::dividends::delete_dividend`, `store::bonds::delete_coupon`, and `store::bonds::delete_with_coupons` `&mut sqlx::SqliteConnection`-only (dropping pool-taking wrappers, matching `store::deposits::delete_deposit`) so HTTP adapters in `routes/` cannot bypass the `service/` seam.
- Keep `service::cash_movement` strictly cash-only, leave `(Some, Some)` amount edits on already-received dividends/coupons untouched, and leave frontend delete confirmation copy unchanged.

## Capabilities

### New Capabilities

_(None — all behavior changes belong to existing capabilities.)_

### Modified Capabilities

- `bonds`: Deleting a bond or coupon SHALL atomically reverse any recorded Cash account credit(s) and retire the corresponding `bond-end:<id>` / `coupon:<id>` month item(s) and dismissals (cascading across all child coupons when deleting a bond).
- `stock-dividends`: Deleting a dividend SHALL atomically reverse any recorded Cash account credit and retire any `div:<id>` month item and dismissals.

## Impact

- **Backend store**: `backend/src/store/dividends.rs` (`delete_dividend` becomes `&mut SqliteConnection`-only), `backend/src/store/bonds.rs` (add `bond_credit` and `coupon_credits_for_bond`; make `delete_coupon` and `delete_with_coupons` `&mut SqliteConnection`-only, removing the pool-taking wrapper).
- **Backend service**: `backend/src/service/dividends.rs` (add `delete`), `backend/src/service/bonds.rs` (add `delete` and `delete_coupon`).
- **Backend routes**: `backend/src/routes/dividends.rs` (`remove`), `backend/src/routes/bonds.rs` (`remove`, `remove_coupon`) delegate to `service::*`; HTTP status codes (`204` / `404`) and OpenAPI schemas are unchanged.
- **Docs**: `docs/investments.md` and `docs/stocks.md` updated to describe delete reversal/retirement wiring.
- **Frontend**: No changes (`api-types.ts`, `api.ts`, and views stay untouched).
