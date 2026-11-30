# Tasks

## 1. Family + AIA write seam

- [x] 1.1 Add `service::family::{create, update, remove, mark_received, set_note}` and `service::aia::{create, update, remove, set_note}` (aia `update` owns the `value_updated_at` stamp rule; `remove`s load for `NotFound` instead of the `== 0` checks); slim `routes/family.rs` and `routes/aia.rs` write handlers to delegates; verify `cargo test` for family/aia-related tests passes.
- [x] 1.2 Add/extend inline service tests covering the moved rules (aia `value_updated_at` stamp/preserve, NotFound paths, note set/get round-trip); verify `cargo test -p wealth-backend service::family` and `cargo test -p wealth-backend service::aia` pass.

## 2. Forecast items + yearly seam

- [x] 2.1 Add `service::forecast::{create_item, update_item, remove_item}` (owning month parse, `validate_amount`, `validate_return_month`, the return_month-vs-kind clear rule, `next_sort_order`) and `service::yearly::{update, freeze, remove}` (freeze owns `buy_cost_sum`+`upsert_frozen`); slim `routes/forecast.rs` and `routes/yearly.rs` write handlers; verify `cargo test` for forecast/yearly tests passes.
- [x] 2.2 Add/extend inline service tests (return_month-vs-kind clear, collected-`errors` `Validation`, freeze computation, `NotFound` paths); verify `cargo test -p wealth-backend service::forecast` and `cargo test -p wealth-backend service::yearly` pass.

## 3. Months + mpf + fx seam

- [x] 3.1 Add `service::months::write::{delete_month, remove_item, dismiss, undismiss}` (existence → `NotFound`), `service::mpf::set_note`, and the fx rate set/clear into `service::settings` (USD-only + positive/finite `Validation` on `currency`/`rate`); slim `routes/months.rs`, `routes/mpf.rs`, `routes/fx.rs` write handlers; verify `cargo test` passes.
- [x] 3.2 Add/extend inline service tests where the moved logic merits it (fx currency/rate `Validation`, dismiss/undismiss NotFound); verify `cargo test -p wealth-backend service::months` and `cargo test -p wealth-backend service::mpf` pass.

## 4. Verification

- [x] 4.1 Run `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`; grep `backend/src/routes/*.rs` — no `store::` write calls (`insert_*`, `update_*`, `delete_*`, `mark_received`, `dismiss_*`, `set_*`, `upsert_*`, `next_sort_order`, `fx::`) outside `#[cfg(test)]`; restart the detached `wealth-backend` on `http://127.0.0.1:8787` and verify API endpoints answer.

## Workflow follow-up

- Archive the change with `openspec-archive-change` once implementation and verification pass.
