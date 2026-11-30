# Proposal

## Why

`patch-merge-seam` deepened the dividends/bonds/trades/deposits write paths but left the rest of `routes/` composing `store::` writes directly: `family` (create/update/delete/`mark_received`/note), `aia` (create/update/`delete_with_events`/note), `forecast` items (insert/update/delete — `convert` already delegates), `yearly` (`upsert_snapshot`, `delete_snapshot`, `buy_cost_sum`+`upsert_frozen` freeze), `months` (`delete_month`/`delete_item`/`dismiss_item`/`undismiss_item`), `mpf` (`set_mpf_note`), and `fx` (USD-only + positive-rate validation + set/clear). Until the sweep is complete, "writes never call `store::` from `routes/`" stays an opt-in convention rather than a structural guarantee.

## What Changes

- Extend existing service modules — no new modules — each fn following the `patch-merge-seam` shape (`pool, [id,] &Input -> Result<Row, ServiceError>`: load `existing` → `NotFound`, merge/validate, write, reload):
  - `service::family`: `create`, `update`, `remove`, `mark_received`, `set_note`
  - `service::aia`: `create`, `update` (incl. `value_updated_at` stamping), `remove`, `set_note`
  - `service::forecast`: `create_item`, `update_item` (incl. the return_month-vs-kind rule), `remove_item`
  - `service::yearly`: `update` (snapshot merge/upsert), `freeze` (`buy_cost_sum`+`upsert_frozen`), `remove`
  - `service::months::write`: `delete_month`, `remove_item`, `dismiss`, `undismiss`
  - `service::mpf`: `set_note`
  - `service::settings`: fx rate set/clear (USD-only + positive/finite validation)
- Routes collapse to delegates with identical `ApiError`/`FieldError`/`NotFound` messages; `store::` **reads** (`list`, `load_*`) in read handlers stay per convention.

## Capabilities

### New Capabilities

_(None — pure refactor; `.openspec.yaml` sets `skip_specs: true`.)_

### Modified Capabilities

_(None — all HTTP contracts, status codes, and messages remain unchanged.)_

## Impact

- **Backend service**: `service/{family,aia,forecast,yearly,months/write,mpf,settings}.rs` extended.
- **Backend routes**: `routes/{family,aia,forecast,yearly,months,mpf,fx}.rs` slimmed.
- **Frontend / OpenAPI / DB**: No changes.
