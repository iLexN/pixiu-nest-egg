# Tasks

## 1. `EditableAmountCell` component

- [x] 1.1 Create `frontend/src/components/EditableAmountCell.vue` (per-instance editing state + draft; props `value`, `nullable`, `allowNegative`, `label`/error copy; emits `save(number | null)`; shared number input + Enter/Esc + 儲存/取消 markup + display slot for richer cells); convert `OverviewView`'s assets and cash_rows tables, deleting `editingId`/`editingTarget`/`editDraft`/`startEdit`/`saveEdit`; verify `pnpm exec vue-tsc --noEmit` passes.

## 2. Convert SummaryView + YearReviewView

- [x] 2.1 Convert `SummaryView`'s 現價 cell (delete `editingPrice`/`priceDraft`/`startEdit`/`savePrice`; leave `editingNote` inline) and `YearReviewView`'s `year:field` cells (delete `editingCell`/`draft`/`startEdit`/`saveEdit`; wire `nullable` + `allowNegative` for `sold_pl`/`invested_adjustment`/`raise`; preserve `*`/`輸入`/manual styling + `yoy`/`sub` siblings via the display slot); verify `pnpm build` passes.

## 3. Verification

- [x] 3.1 Run `pnpm build` + `pnpm exec vue-tsc --noEmit`, restart the detached `wealth-backend` on `http://127.0.0.1:8787` (rebuilt frontend is served by it), and smoke-check the served page answers; confirm no `editing`/`Draft` refs remain for numeric cells in the three views.

## Workflow follow-up

- Archive the change with `openspec-archive-change` once implementation and verification pass.
