# Tasks

## 1. Backend: year-scoped history read

- [x] 1.1 Add `store::mpf::load_history_year(pool, year, account_id)` (a `recorded_on` range for the year, optional `account_id`, ordered `recorded_on DESC, id DESC`, reusing `row_to_history`), and verify with an inline `#[cfg(test)]` test that rows from 2025-12-31, 2026-01-31 and 2026-02-28 give exactly the two 2026 rows newest first, and that the account filter keeps only that account's rows
- [x] 1.2 Add `service::mpf::history(pool, year, account_id)`, which checks the account with `store::mpf::load_stored` when an id is given and then calls `load_history_year`, and verify with an inline service test that an unknown account id is `Err(ServiceError::NotFound)` and a year with no rows is `Ok(vec![])`
- [x] 1.3 Remove `history` from `MpfResponse` and add `history_years: Vec<i32>`, built in `overview` with `calc::history_years` from the already-loaded history's `recorded_on` years; verify with an inline service test that history in 2025 and 2026 gives `[2025, 2026]` and an empty history gives `[today.year()]`, and that the existing overview, last-month and max tests still pass
- [x] 1.4 Add the `routes::mpf::history` handler (`operation_id = "mpf_history"`, `GET /api/mpf/history`, `Query<HistoryQuery { year: i32, account_id: Option<i64> }>`, 200 `[MpfHistoryRow]`, 404 `ErrorBody`), register it with its own `utoipa_axum::routes!(mpf::history)` call in `api_router`, add `("/api/mpf/history", "get")` to the pinned list in `openapi_documents_every_api_operation`, and update the `overview` handler's 200 description (no history); verify that `cargo test` passes, including the pinned-route test
- [x] 1.5 Verify the HTTP contract against a scratch backend (`WEALTH_DB=/tmp/wealth-test.db WEALTH_ADDR=127.0.0.1:8797`): `GET /api/mpf` has `history_years` and no `history`; `GET /api/mpf/history?year=2026` is 200; `GET /api/mpf/history` with no year and with `?year=abc` are plain-text 400s; `GET /api/mpf/history?year=2026&account_id=999` is 404
- [x] 1.6 Update `docs/investments.md` (the MPF flow: `GET /api/mpf` reloads accounts, totals, note and `history_years`; deleting via MPF → 記錄 → 刪除; the year/account history read via `GET /api/mpf/history`) and verify that no remaining text says `/api/mpf` returns history
- [x] 1.7 Update `.agents/skills/wealth-api/SKILL.md`: add `GET /api/mpf/history?year=YYYY` (optional `&account_id=`) to the MPF row and list `mpf/history` under the `?year=` shared list params, noting that the year is required and that `history_years` comes from `GET /api/mpf`; verify that the table's MPF endpoints match the pinned route list

## 2. Frontend: 記錄 tab and 總覽 cleanup

- [x] 2.1 Run `cd frontend && pnpm gen:api` to regenerate `api-types.ts` and `api-paths.ts`, add the `api.mpfHistory({ year, account_id })` one-line `call('mpf_history', { query })` wrapper in `api.ts`, and verify that `mpf_history` appears in `api-paths.ts` and that `MpfResponse` has `history_years` and no `history`
- [x] 2.2 Create `frontend/src/views/MpfHistoryView.vue`: it loads `api.mpfOverview()` for `history_years` and the account labels, then `api.mpfHistory`; it has an account select (`全部帳戶` + accounts in `sort_order`) and a year select in the card heading with class `year-filter`, starting on 全部帳戶 and the current year; changing either one refetches through `run(…, { reload: false })`; the table has the current columns, including the `月末補記` marker, the 帳戶 column (always shown) and 刪除 with the existing confirm text (refetching after delete); an empty result shows `沒有記錄`. Verify with `pnpm exec vue-tsc --noEmit`
- [x] 2.3 In `App.vue`, add `'mpfHistory'` to `Tab`, set the MPF tabs to `總覽, 記錄`, import and render `MpfHistoryView` under `tab === 'mpfHistory'`; verify that `pnpm build` passes
- [x] 2.4 In `MpfView.vue`, remove `accountLabel`, `historyRows`, `removeHistory`, the 記錄 card, the `手動步驟提醒` card and the `.hints` CSS; verify that `pnpm build` and `vue-tsc` pass and that no `history` reference remains in the file

## 3. Integration checks

- [x] 3.1 Run the full gate: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`, and `cd frontend && pnpm build && pnpm exec vue-tsc --noEmit`, and verify that all pass
- [x] 3.2 Restart the real backend per the AGENTS working rule (`lsof -ti :8787 | xargs kill`, then the `nohup cargo run … &; disown` start) and verify from a separate shell that `GET http://127.0.0.1:8787/api/mpf` returns `history_years` and that `GET /api/mpf/history?year=2026` returns the 2026 rows newest first
- [x] 3.3 Verify follow-up: add an inline `routes::mpf` test that sends `GET /api/mpf/history` and `?year=abc` through `api_router` and asserts 400 for both, and drop the unneeded fallback in `MpfHistoryView.vue` that switched to the last listed year (the current year is always in `history_years`); verify with `cargo test`, clippy, fmt, `pnpm build` and `vue-tsc`
- [x] 3.4 Review follow-up: share a `HISTORY_COLUMNS` const between `load_history` and `load_history_year`; drop the `StoreError::NotFound → ServiceError::NotFound` re-map in `service::mpf::history` (plain `?`, like `remove`; the service test asserts the `mpf account 9999 not found` message instead of the variant); add a named `MpfHistoryFilters` interface for `api.mpfHistory` like the other list wrappers; seed `MpfHistoryView`'s year from the overview's `today` instead of the browser clock. Verify with `cargo test`, clippy, fmt, `pnpm build` and `vue-tsc`

## Workflow follow-up

- Archive the change with `openspec-archive-change` (syncing the `mpf-accounts` and `app-navigation` delta specs) after review.
- Run `trail check` before committing.
