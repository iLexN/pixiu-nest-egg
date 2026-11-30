# Design

## Context

See `proposal.md`. `patch-merge-seam` established the shape: `service::X::{create, update}(pool, [id,] &Input) -> Result<Row, ServiceError>` — load `existing` (`StoreError::NotFound` → `ServiceError::NotFound`), merge/validate (`Vec<FieldError>` → `ServiceError::Validation`), write, return the reloaded row. Deletes follow `service::dividends::delete`: load for `NotFound` then delete (replacing the routes' `== 0` NotFound checks). `service::months::write` already exists (`upsert`, `create_item`, `update_item`); `service::{family, aia, yearly, forecast, mpf, settings}` exist as read/other-domain modules — this change adds their write fns, no new modules.

## Goals / Non-Goals

**Goals:**

- After this change, `grep "store::" routes/*.rs` shows no write calls (`insert_*`, `update_*`, `delete_*`, `mark_received`, `dismiss_*`, `set_*`, `fx::set/clear`, `upsert_*`, `next_sort_order`) outside `#[cfg(test)]` — reads per convention stay.
- Identical HTTP contract: same status codes, `FieldError` names/messages, `NotFound` strings (`format!("forecast item {id} not found")` etc.).

**Non-Goals:**

- Read handlers (`list`/`load_*`/`summary` reads) — established convention, stay.
- `routes/` test-only `store::` fixtures — stay.
- `service::deposits::convert_plan` and other already-seamed paths — untouched.
- Frontend, specs, docs, migrations.

## Decisions

### 1. Placement: domain ownership

Each write lands in its resource's service module. `set_family_note`/`set_aia_note`/`set_mpf_note` become `service::{family,aia,mpf}::set_note` (delegating to `store::settings::set_*_note`) — the note is part of the domain's page contract even though it lives in the settings table. The fx rate write goes to `service::settings` (fx is a settings-domain value per the earlier cash/fx consolidation): `set_rate(currency, rate)`/`clear`-style fn — exact name follows `service::settings`'s existing shape; USD-only (`Validation` on `currency`, "only USD is supported") and positive/finite (`Validation` on `rate`, "rate must be greater than 0") checks move in.

### 2. Per-resource moves

- **`service::family`** — `create` absorbs `next_sort_order` + `validate` + `insert_family_deposit`; `update` absorbs merge + validate + `update_family_deposit`; `remove` loads (`NotFound`) + `delete_family_deposit` (replacing `== 0`); `mark_received` absorbs the `received_at`/`interest` write; `set_note` wraps `store::settings::set_family_note` returning the note.
- **`service::aia`** — `create` absorbs `next_sort_order` + `insert_policy`; `update` absorbs merge + `validate` + the `value_updated_at` stamp rule (stamp when the reported value changes — same family as `service::stocks`' `price_updated_at`); `remove` loads + `delete_with_events`; `set_note` wraps `store::settings::set_aia_note`. Event writes (`create_event`/`remove_event`) already live here — untouched.
- **`service::forecast`** — `create_item` absorbs month parse, `validate_amount`, `validate_return_month`, note trim, `next_sort_order`, `insert_item` (collected `errors` → `ServiceError::Validation`); `update_item` absorbs the kind/amount/note merge + the return_month-vs-kind rule (explicit value validated against resulting kind; switching to a non-deposit kind clears a stored override); `remove_item` loads + `delete_item`. `build` untouched; `convert` route already delegates to `service::deposits::convert_plan`.
- **`service::yearly`** — `update` absorbs the `upsert_snapshot` merge (existing snapshot + patch fields); `freeze` absorbs `buy_cost_sum` + `upsert_frozen` (the frozen market-value/cost computation is domain logic); `remove` loads + `delete_snapshot` (replacing `== 0`).
- **`service::months::write`** — `delete_month`, `remove_item`, `dismiss`, `undismiss` each resolve existence (`NotFound`) before the store call, replacing `== 0` checks in the routes.
- **`service::mpf`** — `set_note` wraps `store::settings::set_mpf_note`.

### 3. Routes become delegates

Each write handler shrinks to extract → `service::X::fn(...)` → `Json`/`StatusCode`; `#[utoipa::path]` untouched. `routes::tests::openapi_documents_every_api_operation` stays green.

## Risks / Trade-offs

- **NotFound message parity** — routes' `format!("{resource} {id} not found")` strings must be reproduced exactly in the service load errors; check each `== 0` branch's message when moving.
- **`service::forecast` mixes read + write** — acceptable; the file already owns the grid read, items are the same domain (alternative `service::forecast_write` rejected: splits one domain across two modules for no depth gain).
- **`aia` `value_updated_at` semantics** — move the rule verbatim; a service test pins stamp-vs-preserve.
