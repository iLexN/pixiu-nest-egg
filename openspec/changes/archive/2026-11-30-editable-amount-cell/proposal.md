# Proposal

## Why

Four tables repeat the same inline numeric-edit pattern — a shared `editing*` ref + draft + `startEdit`/`save*` + identical input/儲存/取消 markup — across `OverviewView` (assets table + cash_rows table), `SummaryView` (現價), and `YearReviewView` (`year:field` cells). `OverviewView`'s single `editingId` is checked against both `row.manual_asset_id` and `row.id`, so editing a Manual asset whose id equals a Cash account's id renders inputs in **both** tables simultaneously — `editingTarget` disambiguates the save call but not the render (a real display bug, not just duplication).

## What Changes

- New `frontend/src/components/EditableAmountCell.vue` — each instance owns its editing state and draft; props: `value: number | null`, `nullable` (empty draft clears to `null` vs validation error), `allowNegative` (skips the non-negative check), and a label/error-message prop so each site keeps its validation copy (`金額必須是數字`, `現價必須是數字`, `數值必須是非負數字`); emits `save(amount: number | null)`; renders the shared `type="number" step="any"` input + Enter/Esc + 儲存/取消 links.
- `OverviewView` — assets + cash_rows cells convert; `editingId`, `editingTarget`, `editDraft`, `startEdit`, `saveEdit` deleted; each cell calls `api.updateManualAsset` / `api.updateCashAccount` directly (the id collision is gone by construction).
- `SummaryView` — 現價 cell converts; `editingPrice`, `priceDraft`, `startEdit`, `savePrice` deleted; `editingNote`/`noteDraft` stays inline (text edit, out of scope).
- `YearReviewView` — `year:field` cells convert; `editingCell`, `draft`, `startEdit`, `saveEdit` deleted; `manual` `*`/`輸入` styling preserved via props/slot.
- Pure refactor plus one bug fix (the two-table simultaneous-input collision); no API, spec, or backend changes.

## Capabilities

### New Capabilities

_(None — frontend refactor; `.openspec.yaml` sets `skip_specs: true`.)_

### Modified Capabilities

_(None — same PATCH calls, same validation messages, same display output; the only visible change is the collision bug no longer rendering a second input.)_

## Impact

- **Frontend**: new `src/components/EditableAmountCell.vue`; `src/views/OverviewView.vue`, `src/views/SummaryView.vue`, `src/views/YearReviewView.vue` slimmed.
- **Backend / OpenAPI / DB**: No changes.
