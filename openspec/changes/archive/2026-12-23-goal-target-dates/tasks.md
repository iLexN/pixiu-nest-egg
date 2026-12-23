# Tasks

## 1. Settings persistence and validation

- [x] 1.1 Extend `backend/src/store/settings.rs` and `backend/src/models/settings.rs` with the four target-date fields/keys and patch semantics, and verify the settings route round-trip test covers set, clear, absent-untouched, and past-date acceptance with `cargo test update_settings_round_trips_the_goal_settings`
- [x] 1.2 Add canonical `YYYY-MM-DD` validation for the four fields in `backend/src/service/settings.rs` (calendar-valid and round-tripping to the same string), and verify invalid, impossible, and non-zero-padded dates are rejected with field errors in the inline settings tests

## 2. Overview target dates and late comparison

- [x] 2.1 Extend `backend/src/calc/overview.rs` goal input/output structs and ETA calculation to echo `target_date` and compute `eta_after_target` once for milestone and formula rows, and verify calc tests cover independence from derived figures, strict-after, equal-date, missing-ETA, reached-goal, and formula-goal cases with `cargo test calc::overview`
- [x] 2.2 Parse the four stored dates in `backend/src/service/overview.rs` at the overview point of use using the stored-date corruption path, and verify a service test returns `StoreError::Corrupt` for a manually corrupted target date while valid dates compose into `OverviewGoalsInput`
- [x] 2.3 Extend the overview route test so stored target-date settings propagate into `GET /api/overview` even when derived figures are absent, and verify it with `cargo test overview_reports_the_goals_block`

## 3. Generated types and frontend rendering

- [x] 3.1 Run `cd frontend && pnpm gen:api` after the backend response/model changes and verify the generated types contain the new settings fields, `target_date`, and `eta_after_target` without hand-editing generated files
- [x] 3.2 Add the four `<DateInput>` fields, drafts, save mapping, and conditional target-date summary line to `frontend/src/views/SettingsView.vue`, and verify `cd frontend && pnpm exec vue-tsc --noEmit` accepts the form/types
- [x] 3.3 Update `frontend/src/views/OverviewView.vue` with the 預測日期/目標日期 columns, backend-flag red styling, screen-reader-only late note, corrected colspans, and corrected 設定 captions, and verify `cd frontend && pnpm exec vue-tsc --noEmit` accepts the template/types

## 4. Domain documentation

- [x] 4.1 Update `GLOSSARY.md` and `.agents/skills/wealth-api/references/glossary.md` with distinct 預測日期 and 目標日期 terms, and verify both files use the same canonical definitions
- [x] 4.2 Update `docs/overview.md` and the `app_meta` portion of `docs/database.md` with the new keys, response fields, display rule, and late-comparison rule, and verify the documented flow matches the delta specs

## 5. Review hardening

- [x] 5.1 Share canonical `YYYY-MM-DD` parsing across backend request validation, month parsing, derived-date parsing, and stored-date corruption handling; verify unit/service tests reject non-zero-padded input and conflict on non-canonical stored target dates
- [x] 5.2 Replace the anonymous ETA/flag tuple with a named internal forecast struct in `backend/src/calc/overview.rs`, and extract the duplicated accessible late-forecast cell into `frontend/src/components/GoalEtaCell.vue`
- [x] 5.3 Record in `design.md` why the four parallel settings fields and whole-section PATCH behavior intentionally remain the established settings contract

## 6. Integration verification

- [x] 6.1 Run `cargo test`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo fmt --check`, `cd frontend && pnpm build`, and `cd frontend && pnpm exec vue-tsc --noEmit`; verify all pass
- [x] 6.2 Run a scratch-database backend on a spare port and verify with API requests that settings set/clear/invalid-date behavior and overview `target_date`/`eta_after_target` propagation match the specs without mutating `data/wealth.db`
- [x] 6.3 Restart the live backend required by `AGENTS.md` and verify `http://127.0.0.1:8787/` plus read-only `GET /api/settings` and `GET /api/overview` responses are serving the new build

## Workflow follow-up

- Run the OpenSpec verification workflow before archiving.
- Archive the change and sync delta specs into the main specs.
- Run `trail check` before any commit/branch/PR step.
