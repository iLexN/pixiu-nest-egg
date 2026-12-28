# Proposal

## Why

Five frontend form components (`StockForm`, `TradeForm`, `DividendForm`,
`DepositForm`, `DividendReceiveForm`) each re-type the same draft scaffold:
a `FormState` interface, an `emptyForm()`, a `reactive()` draft, a
`watch(editing)` that resets or syncs, a `submit()` wrapping
`run(…, { reload: false })` + `emit('saved')`, a private `num()`, and
byte-identical `.grid`/`.field`/`.actions` CSS. `InlineForm.vue` already
owns the markup shell for the inline views, but the componentized forms
by-passed it. The architecture review (candidate 1) proposed deepening this
into one Form lifecycle module; the frontend has no unit tests, so this is
also the first seam worth testing through.

## What Changes

- New `useForm` composable (`frontend/src/form.ts`) owning a form's draft
  state, the editing sync (`empty` ↔ `fromEntity`), the
  submit-through-`run` protocol, and reset-on-create. Callers supply three
  callbacks: `empty`, `fromEntity`, `save`.
- `StockForm`, `TradeForm`, `DividendForm`, `DepositForm` adopt `useForm`
  and the shared form shell, dropping their private scaffold.
- `DividendReceiveForm` (a one-shot 收訖 action, not a create/update form)
  adopts the shared shell + `parse.ts` only, converging on
  `DepositReceiveForm`'s shape.
- `InlineForm.vue` becomes the single form shell (grid/actions markup) used
  by the receive form and the four editable forms.
- `parse.ts` grows into the single input-parse module (`numOrNull`,
  `strOrNull`); the five private `num`/`optionalNumber` copies are deleted.
- GLOSSARY gains a "Form lifecycle" term. Vitest is introduced, narrowly,
  for `useForm` and `parse.ts`.

Pure refactor. HTTP behavior and rendered UI are unchanged. No spec pins the
frontend form internals. Set `skip_specs: true`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None.

## Impact

- `frontend/src/form.ts` (new), `frontend/src/parse.ts`, `frontend/src/components/{StockForm,TradeForm,DividendForm,DepositForm,DividendReceiveForm,InlineForm}.vue`
- `frontend/package.json` (vitest dev dependency), `frontend/src/form.test.ts`/`parse.test.ts` (new)
- Docs: GLOSSARY "Form lifecycle", the "no unit tests" note in `AGENTS.md`.
- No migration, route, OpenAPI, or backend change.
