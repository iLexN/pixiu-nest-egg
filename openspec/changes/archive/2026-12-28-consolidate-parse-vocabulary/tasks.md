# Tasks

## 1. Consolidate the idiom

- [x] 1.1 Replace `.trim() || null` with `strOrNull(...)` in `MonthDetailPanel.vue` and `ForecastGrid.vue` (import `strOrNull` from `../parse`), and verify `pnpm build` passes.
- [x] 1.2 Replace `.trim() || null` with `strOrNull(...)` in `MpfView.vue`, `AiaView.vue`, and `BondsView.vue`, and verify `pnpm build` passes.
- [x] 1.3 Replace `.trim() || null` with `strOrNull(...)` in `SettingsView.vue`, `FamilyDepositsView.vue`, and `SummaryView.vue`, and verify `pnpm build` passes.

## 2. Verify

- [x] 2.1 Run `pnpm test`, `pnpm build`, and `pnpm exec vue-tsc --noEmit`, and verify all pass and no `.trim() || null` remains outside the validated parsers.

## Workflow follow-up

- Archive the change after review.
