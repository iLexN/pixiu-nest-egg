# Design

## Context

See proposal.md (Why). Current state:

- `service::mpf::overview` loads every `mpf_history` row with `store::mpf::load_history(pool, None)`. It uses those rows to derive each account's `last_month`/`max` and the portfolio totals, then returns them as `MpfResponse.history`.
- `load_history` has two other callers that also need every row: `service::mpf::update` (per account) and `service::wealth::totals_input_with`.
- `MpfView.vue` is the only consumer of `MpfResponse.history`. It sorts the rows on the client and renders the 記錄 table under the 備註 card, followed by the `手動步驟提醒` card.
- 定期 already has a `總覽 | 記錄` pair. Its summary carries `history_years` (built by `calc::history_years`, which always includes the current year), and `DepositHistoryView` lists one year at a time from the server.
- Every `?year=` param in the API is an Axum `Query` field. A malformed or missing required field gets Axum's plain-text 400. Read endpoints do no range check.

## Goals / Non-Goals

**Goals:**

- Keep MPF history rows out of `GET /api/mpf` so agents reading the overview don't pay for the history log.
- Serve history one year at a time, optionally narrowed to one account.

**Non-Goals:**

- Changing how `last_month`, `max`, or the wealth totals are derived. They keep reading all history on the server.
- JSON error bodies for query-param errors. That would be a repo-wide change.
- Pagination, or reading history across several years in one call.
- Changing how history is written or deleted (`PATCH /api/mpf/accounts/{id}`, `DELETE /api/mpf/history/{id}`).

## Decisions

### Store: a new filtered query, `load_history` unchanged

Add `store::mpf::load_history_year(pool, year: i32, account_id: Option<i64>) -> Result<Vec<MpfHistoryRow>, StoreError>`. It selects with `recorded_on >= 'YYYY-01-01' AND recorded_on < '(YYYY+1)-01-01'` (dates are `YYYY-MM-DD` text, so string comparison on that range is correct), adds `AND account_id = ?` when an account is given, and orders by `recorded_on DESC, id DESC`. It reuses `row_to_history`, so `rate`/`gain` are derived exactly as they are today.

*Alternative:* add the filters to `load_history`. Rejected, because its three callers need every row in ascending order for the as-of calculation, and mixing in a display filter risks silently narrowing the derivation.

### Service: account existence check, then the filtered read

Add `service::mpf::history(pool, year, account_id) -> Result<Vec<MpfHistoryRow>, ServiceError>`. When `account_id` is `Some(id)`, it first calls `store::mpf::load_stored(pool, id)`, whose `StoreError::NotFound` becomes the 404 the same way the other MPF endpoints produce it. Then it calls `load_history_year`.

*Alternative:* return `[]` for an unknown account. Rejected, because a stale id held by an agent would look like "no history" instead of an error.

### `MpfResponse`: remove `history`, add `history_years`

`overview` still loads all history for the derivation. It builds `history_years` from that same vector using `calc::history_years`, taking each row's year from `recorded_on`, so no extra query is needed. The `history` field is removed from the struct.

*Alternative:* put `history_years` in the history response (`{ history_years, rows }`). Rejected to stay consistent with deposits, dividends, and family deposits, which all carry `history_years` on their summary. The 記錄 tab loads `/api/mpf` anyway, for the account labels.

### Route: required `year: i32`, plain-text 400

`routes::mpf::history` takes `Query<HistoryQuery { year: i32, account_id: Option<i64> }>`, which derives `Deserialize`, `utoipa::ToSchema`, and `utoipa::IntoParams`. The handler only delegates to the service. A missing or non-numeric `year` is rejected by Axum before the handler runs, with the plain-text 400 that `/api/summary` already uses for a missing `market`. The OpenAPI doc marks `year` as required. There's no range check: a year with no rows returns `[]`, like the other list endpoints.

Register it in `api_router` with its own `utoipa_axum::routes!(mpf::history)` call. `GET /api/mpf/history` and `DELETE /api/mpf/history/{id}` are different paths, so they must not share a call. Add `("/api/mpf/history", "get")` to the pinned list in `openapi_documents_every_api_operation`.

### Frontend: new `MpfHistoryView`, nav tab `mpfHistory`

- `App.vue`: add `'mpfHistory'` to `Tab`, set the MPF group's tabs to `[{ id: 'mpf', label: '總覽' }, { id: 'mpfHistory', label: '記錄' }]`, and render `MpfHistoryView` with the same `v-if="tab === …"` pattern as the other views. Views remount on tab switch, so 總覽 reloads fresh after a delete on 記錄.
- `MpfHistoryView.vue`, following the shape of `DepositHistoryView` and `usePage`:
  - It loads `api.mpfOverview()` for `history_years` and the accounts, then `api.mpfHistory({ year, account_id })`.
  - `year` starts at the year of the overview's `today` (the server's clock, not the browser's), which is always in `history_years`. `accountId` starts at `null` (全部帳戶).
  - Changing either select refetches only the history, through `run(…, { reload: false })`. Delete calls `api.deleteMpfHistory` behind the existing confirm text and then refetches the current selection.
  - Both selects sit in the card heading with the `year-filter` class, like the 派息 page's 已收記錄.
  - The 帳戶 column maps `account_id` to a label using the overview accounts (falling back to `#id`), and stays visible when one account is selected.
  - An empty result renders one `沒有記錄` row.
- `MpfView.vue`: remove the history computed values, `removeHistory`, the 記錄 card, the hints card, and the `.hints` CSS.
- `api.ts`: add `mpfHistory(query: { year: number; account_id?: number | null })`, a one-line `call('mpf_history', { query })` wrapper. The types come from `pnpm gen:api`.

## Risks / Trade-offs

- [Removing `history` breaks anything still reading it] → The only consumer in the repo is `MpfView`, and `vue-tsc` will flag any leftover use once the types are regenerated. The wealth-api skill table is updated in the same change so agents learn the new endpoint.
- [Plain-text 400 while the 404 is JSON] → This matches every existing endpoint; a client that branches on the status code is unaffected.
- [A filter that's never been used shows an empty current year (e.g. in January)] → `沒有記錄` makes this clear, and the year select lists the earlier years.

## Migration Plan

There's no schema change. Backend and frontend ship together, because the frontend is served from the same binary. Rolling back means reverting the change; no data migration is involved.
