# Tasks

## 1. `calc` types

- [x] 1.1 Add `pub struct InterestEvents { deposits, dividends, coupons }` above `SuggestionEvents` in `calc/suggestions.rs`; move the trio into `SuggestionEvents.interest`; re-type `interest_components`/`auto_interest` to `&InterestEvents` and update `build_suggestions`'s field access. Update the `suggestion_events()` test fixture. Verify: `cargo test calc::suggestions` green.
- [x] 1.2 `calc/forecast.rs`: `ForecastInput.events` → `&'a InterestEvents`; update the ~30 test literals/`::default()` sites. Verify: `cargo test calc::forecast` green.

## 2. Producers and call sites

- [x] 2.1 `service/months/book.rs`: `load_interest_events` returns `InterestEvents` (drop the empty-fields construction and its apologetic doc); `load_events` builds the trio nested under `interest`; `to_stat_rows`/`assemble`/`stat_rows_no_live` signatures re-typed. Verify: `cargo build` clean.
- [x] 2.2 `service/months/read.rs` passes `&events.interest` to `interest_components`; `service/forecast.rs` passes the `InterestEvents` to `ForecastInput`. Verify: `cargo build` clean.

## 3. Verify + restart

- [x] 3.1 `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` — all green; check `docs/` for `SuggestionEvents`/`load_interest_events` mentions and fix if stale. Restart the backend per AGENTS and confirm `GET /api/months`, `GET /api/months/{ym}`, and `GET /api/forecast` answer on the live DB.

## Workflow follow-up

- Archive the change after verification (`openspec archive`; `skip_specs: true` — no delta sync).
