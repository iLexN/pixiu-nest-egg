# Tasks

## 1. Asset trend chart and page

- [x] 1.1 Create `frontend/src/components/TrendChart.vue` with the responsive SVG axes, two styled series and points, legend, per-month hover tooltip, no-data state, and path gaps for absent values; verify with `cd frontend && pnpm exec vue-tsc --noEmit`.
- [x] 1.2 Create `frontend/src/views/TrendView.vue` using `usePage(() => api.listMonths())`, selecting the seven most recent returned rows, and rendering the first full-width 資產趨勢 card with load errors and empty data handled; verify with `cd frontend && pnpm exec vue-tsc --noEmit` and confirm no financial totals are recomputed in the view.

## 2. Navigation and documentation

- [x] 2.1 Register `trend` in `frontend/src/App.vue`, place 趨勢 immediately after 評估, and add the `TrendView` render branch; verify with `cd frontend && pnpm build` and inspect the 總覽 sub-tab order, including Export after 趨勢.
- [x] 2.2 Document the new read flow in `docs/overview.md` and `docs/DATA_FLOW.md`, define 趨勢 in `GLOSSARY.md`, and synchronize `.agents/skills/wealth-api/references/glossary.md`; verify the documented flow names `api.listMonths()` and `GET /api/months` and that no endpoint-table change is claimed.

## 3. Integration verification

- [x] 3.1 Run `cd frontend && pnpm test && pnpm build && pnpm exec vue-tsc --noEmit`; verify all checks pass without modifying generated API types or adding dependencies.
- [x] 3.2 Restart the backend per the repository runbook and smoke-test `http://127.0.0.1:8787/`; verify 總覽 → 趨勢 opens, the full-width chart shows at most the seven latest stored months oldest-to-newest, both legend entries and hover values work, and Export remains after 趨勢.
- [x] 3.3 Review the final diff and run `trail check`; verify the change contains only the intended frontend, documentation, and `openspec/changes/trend-page/` artifacts.

## Workflow follow-up

- Archive `trend-page` after review, syncing its delta specs into `openspec/specs/` and verifying the archived result.
