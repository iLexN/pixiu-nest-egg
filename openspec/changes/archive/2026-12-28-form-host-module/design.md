# Design

## Context

See proposal.md — Why. `usePage` (in `page.ts`) owns `message`/`error`/
`reload`/`run`. The four form-host views each re-declare `showForm`/`editing`
and the four transitions, and `onSaved` repeats the `message` + reset +
`reload()` handoff. Vitest already unit-tests `form.ts` + `parse.ts`.

## Goals / Non-Goals

**Goals:**
- One `useEditableForm` module owns the form-host state machine and the
  save → report → reload handoff.
- Four views adopt it; the save message stays a per-entity callback.

**Non-Goals:**
- `DepositsView` (edit-only) and `FamilyDepositsView` (inline idiom) stay
  as-is this change.
- The receive-form `receiving`/`onReceived` state is not abstracted — it
  stays view-local and wraps `edit`/`saved` where present.

## Decisions

- **Seam: separate from `usePage`.** `useEditableForm(reload, message,
  savedMessage)` → `{ editing, showForm, toggle, cancel, edit, saved }`.
  `usePage` is used by pages with no editable form, so folding the host in
  would widen its interface for a dozen non-form callers. The two adapters
  (`usePage`, `useEditableForm`) compose at the call site.
- **`saved` computes the message before resetting.** `saved(entity)` captures
  `wasEditing = editing.value !== null`, calls `savedMessage(entity,
  wasEditing)`, then clears `editing`/`showForm` and reloads. `StocksView`
  uses `wasEditing` for its `已更新`/`已新增` split; the others ignore it.
- **Narrow interface — no receive-form hook.** The receive-form `receiving`
  is a second, orthogonal concern present in only three of the views. Those
  views wrap `edit`/`saved` (`function startEdit(x) { host.edit(x);
  receiving.value = null }`) rather than widening the composable.
- **Lives in `page.ts`.** It is the Page lifecycle's missing half, next to
  `usePage`; `form.ts` stays the form-side draft module.
- **Vitest, extended.** `useEditableForm` gets unit tests beside `useForm`;
  `AGENTS.md`'s scope note widens to `form.ts` + `parse.ts` + `page.ts`.

## Risks / Trade-offs

- The four views differ in their `savedMessage` (some fixed, some using the
  entity or `wasEditing`); a `savedMessage` signature that is too narrow
  would not fit all four. → The `(entity, wasEditing)` callback covers every
  case; a view that truly diverges stays out of scope rather than forcing the
  interface wide.
- `DividendsView` shares `onSaved` between the edit and receive forms. → The
  wrapper clears `receiving` after `host.saved`, which is harmless because
  the two forms are mutually exclusive in the template.
