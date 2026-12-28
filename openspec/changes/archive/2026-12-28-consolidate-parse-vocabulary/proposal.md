# Proposal

## Why

`parse.ts` now owns `numOrNull`/`strOrNull` (the form-draft change folded the
five forms' private `num`/`optionalNumber` into it), but ~26 sites across the
non-form views and components still spell the same "blank → null" rule inline
as `.trim() || null`. The codebase has two vocabularies for one rule. The
architecture review (candidate 3, "One input-parse vocabulary") proposed
finishing the consolidation so `parse.ts` is the single owner of input parsing.

## What Changes

- Replace the `.trim() || null` idiom with `strOrNull(...)` in the ~26 call
  sites across `MpfView`, `AiaView`, `BondsView`, `SettingsView`,
  `FamilyDepositsView`, `SummaryView`, `MonthDetailPanel`, `ForecastGrid`.
- Leave the three *validated* numeric parsers (`EditableAmountCell.save`,
  `MpfView.parseAmount`, `IbkrCard.field`) and the `=== ''` validation checks
  alone — they layer domain validation (non-negative, required, distinct
  error messages) that `numOrNull` deliberately does not own.

Pure refactor. Behavior is unchanged. Set `skip_specs: true`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None.

## Impact

- `frontend/src/views/{MpfView,AiaView,BondsView,SettingsView,FamilyDepositsView,SummaryView}.vue`
- `frontend/src/components/{MonthDetailPanel,ForecastGrid}.vue`
- No migration, route, OpenAPI, or backend change.
