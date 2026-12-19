# Proposal

## Why

`GET /api/mpf` returns every MPF history row on every read. When an agent (Hermes, over Signal) reads it for analysis, it pays tokens for the whole history log even though it usually only needs the current figures. The MPF page also puts the full 記錄 table and the `手動步驟提醒` card on the same page as the totals. That card says `Overview!B6` still reads the workbook `MPF` sheet, which stopped being true when the workbook was retired.

## What Changes

- **BREAKING** `GET /api/mpf` no longer returns `history`. It gains `history_years`: the distinct years that have history rows, plus the current year, sorted ascending. Accounts, totals, note, and the derived last-month/max figures stay the same; they are still calculated from all history on the server.
- New `GET /api/mpf/history?year=<required>&account_id=<optional>` returns that year's history rows, newest first, in the existing `MpfHistoryRow` shape. A missing or non-numeric `year` is a plain-text 400, the same as every other query param. A year with no rows returns `[]`. An `account_id` that names no MPF account is a 404.
- The MPF nav group gains a second sub-tab: `總覽 | 記錄`.
- MPF → 總覽 shows the totals, the account table, and 備註. The 記錄 table and the `手動步驟提醒` card are removed from it.
- MPF → 記錄 shows the history table with an account select (`全部帳戶` plus each account) and a year select in the card heading. It opens on 全部帳戶 and the current year, refetches when either select changes, and keeps the 月末補記 marker and the 刪除 action. It shows `沒有記錄` when no rows match.
- The "Workbook reminder hint" requirement is removed.
- The wealth-api skill's endpoint table lists `GET /api/mpf/history?year=`.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `mpf-accounts`: The MPF overview page requirement is split into a 總覽 page and a 記錄 page (with the year and account filters). A new requirement covers the year-scoped history read and the overview response without history. The workbook reminder hint requirement is removed.
- `app-navigation`: The MPF group's sub-tabs become 總覽, 記錄 (in that order).

## Impact

- Backend: `service::mpf` (`MpfResponse` changes shape; new history read), `store::mpf` (new year/account-filtered history query), `routes::mpf` (new handler and query struct), `routes::mod` (`api_router` registration, pinned route list in `openapi_documents_every_api_operation`).
- Frontend: `App.vue` (new `mpfHistory` tab in NAV), `MpfView.vue` (history and hint removed), a new `MpfHistoryView.vue`, `api.ts` (new `mpfHistory` wrapper), and regenerated `api-types.ts` / `api-paths.ts`.
- Docs and skills: `docs/investments.md` (MPF flow), `.agents/skills/wealth-api/SKILL.md` (endpoint table and shared list params).
- API consumers: anything that read `history` from `GET /api/mpf` must switch to `/api/mpf/history`. The only known consumers are `MpfView` and agents following the wealth-api skill.
- No schema or migration change.
