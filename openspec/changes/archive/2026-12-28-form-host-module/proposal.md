# Proposal

## Why

Four views (`StocksView`, `TradesView`, `DividendsView`, `DepositHistoryView`)
each re-type the same form-host block: a `showForm`/`editing` pair plus
`toggleForm`, `cancelForm`, `startEdit`, and `onSaved` — where `onSaved`
hand-wires the `message` + reset + `reload()` handoff that `usePage.run`
does not own. The Page lifecycle (GLOSSARY) covers load→mutate→report but
stops short of the form-host half; the architecture review (candidate 2)
proposed deepening it into one Form host module.

## What Changes

- New `useEditableForm` composable (in `page.ts`, beside `usePage`) owning
  `showForm`/`editing` and `toggle`/`cancel`/`edit`/`saved`, where `saved`
  computes the message via a `savedMessage(entity, wasEditing)` callback
  before resetting, then clears the form and reloads.
- `StocksView`, `TradesView`, `DividendsView`, `DepositHistoryView` adopt
  `useEditableForm`, dropping their private `toggleForm`/`cancelForm`/
  `startEdit`/`onSaved` and the `showForm`/`editing` refs. Receive-form
  views keep `receiving` locally and wrap `edit`/`saved` to clear it.
- GLOSSARY gains a "Form host" term. Vitest extends to `useEditableForm`.

Pure refactor. Rendered UI and HTTP behavior are unchanged. No spec pins the
frontend form-host internals. Set `skip_specs: true`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None.

## Impact

- `frontend/src/page.ts` (new `useEditableForm`), `frontend/src/page.test.ts` (new)
- `frontend/src/views/{StocksView,TradesView,DividendsView,DepositHistoryView}.vue`
- Docs: GLOSSARY "Form host", the `AGENTS.md` vitest-scope note.
- No migration, route, OpenAPI, or backend change.
