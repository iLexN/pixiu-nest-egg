# Design

## Context

See proposal.md (Why). Current state:

- `components/RowActions.vue` hand-builds its menu: a local `open` ref, a fixed `.backdrop` div, a document `keydown` listener for Esc, and `position: absolute` inside the table cell — so it clips on `overflow` containers and at viewport edges, and its items aren't reachable by arrow keys.
- `usePage.run` calls `window.confirm(opts.confirm)` — a native prompt that blocks, can't be styled, and gives no control over default focus.
- Success/error results land only in visible `<p>` text; nothing announces them to a screen reader.
- Form controls sit inside `<label>` together with `<FieldError>`, so the error text becomes part of the control's accessible name and is never associated with the control.
- The fetch overlay covers the viewport visually but keyboard users can still Tab into and activate hidden controls.
- `frontend/index.html` says `lang="en"` while the UI is Traditional Chinese.
- Browser target is current Chrome only; Safari is not supported. Popover, invoker commands (`commandfor`/`command`), CSS anchor positioning, `<dialog closedby>`, and `inert` are all used directly, with no polyfills and no `@supports` fallbacks.

## Goals / Non-Goals

**Goals:**

- Put every interactive layer primitive on the platform: menus on popover + anchor positioning, confirms on `<dialog>`, announcements on live regions, blocking on `inert`.
- Keyboard parity for the row menu and the confirm dialog.
- Programmatic association everywhere: `aria-invalid`/`aria-describedby` on invalid controls, `aria-pressed`/`aria-current` on nav buttons, `scope`/`caption` on tables.

**Non-Goals:**

- Polyfills, fallback paths, or support for anything but current Chrome (Safari included).
- Restyling: visual layout stays identical except the added non-colour active cue on nav buttons.
- `focusgroup` (not yet shipped); a small keydown handler covers ArrowUp/ArrowDown/Home/End instead.
- Unit tests for the frontend (the repo has none; `vue-tsc` and the build are the checks).

## Decisions

### RowActions: popover + invoker command + anchor positioning

Trigger: `<button type="button" class="link" aria-label="操作" aria-haspopup="menu" :aria-expanded commandfor=<id> command="toggle-popover">`, with the menu `<div popover="auto" :id role="menu">` right after it (always in the DOM — popover keeps it hidden until invoked). Items get `role="menuitem"`. Per-instance id via `useId()`. The `commandfor`/`command`/`popover` attributes are bound via `v-bind="{...}"` because Vue's template types don't know them yet.

Keyboard open: keydown Enter/Space/ArrowDown on the trigger sets a `keyboardOpen` flag; for ArrowDown when closed the handler calls `trigger.click()` (the invoker command opens the popover). In the popover's `toggle` event, `newState === 'open'` sets `aria-expanded` and, if `keyboardOpen`, focuses the first menuitem. The menu's own keydown handles ArrowUp/ArrowDown (wrapping), Home, End, and Esc (hide + focus trigger, to return focus even where native focus restoration is inconsistent). Picking an item calls `hidePopover()`, focuses the trigger, then emits — props and emits stay identical, so no call site changes.

CSS: the menu uses `position-area: block-end span-inline-start` with `position-try-fallbacks: flip-block, flip-inline, flip-block flip-inline`, `inset: auto; margin: 0`, and an explicit `position-anchor`/anchor-name pair (per instance, inline style) rather than relying on the implicit invoker anchor. All z-index rules and the `.backdrop` are removed — the top layer handles stacking and light dismiss.

### ConfirmDialog: `<dialog closedby="any">` + a module-level promise

`components/ConfirmDialog.vue` holds a `<dialog closedby="any" aria-labelledby>` containing an `<h1>` with the message and a `<form method="dialog">` with 取消 (`autofocus`, `value="cancel"`) and 確定 (`value="ok"`). On `close`, it reads `returnValue === 'ok'`, resets `returnValue` to `''`, and resolves. `page.ts` exports `registerConfirmDialog`/`confirmDialog`; `run()` awaits `confirmDialog(opts.confirm)` and throws a clear `Error` if no dialog is registered (it is always mounted in `App.vue`). Call sites don't change. CSS: `dialog:modal { overscroll-behavior: contain }` and `::backdrop { overflow: hidden; overscroll-behavior: contain }`.

### Announcer: two always-mounted live regions + `announce()`

`src/a11y.ts` holds module-level `polite`/`assertive` refs, `announce(text, 'polite' | 'assertive')` (clears, sets in `requestAnimationFrame` so repeats announce, self-clears after ~5s), and `fieldA11y(error, field, id)` returning `{ 'aria-invalid': true | undefined, 'aria-describedby': id | undefined }`. `components/Announcer.vue` renders both regions inside `.visually-hidden`. `usePage.run` announces the success `message` politely and `error.message` assertively; `reload` failures announce assertively; `App.vue` routes `fetchMessage` through `announce` too.

### Field errors

`FieldError.vue` takes an `id` and puts it on the `<small>`. In each form (`TradeForm`, `StockForm`, `DepositForm`, `DividendForm`, `DividendReceiveForm` — the only `FieldError` consumers; `IbkrCard`/`DepositReceiveForm` render no `FieldError`), the label keeps wrapping text + control and the error moves into a wrapper `.field` div carrying the label's flex-column styling, so visuals don't move. Each field gets a `useId()`-derived id and the control gets `v-bind="fieldA11y(error, field, id)"` — `DateInput` already forwards `$attrs` to its text input.

### Nav semantics and inert overlay

`App.vue`: `aria-label` 主選單/市場/分頁 on the three `<nav>`s, `:aria-pressed` on group and market buttons, `:aria-current="tab === t.id ? 'page' : undefined"` on tab buttons, `:inert="fetching"` on `<header>` and `<main>`, `role="status"` on `.fetch-overlay`. The `.active` class styling is kept and a `font-weight: 600` cue is added via `[aria-pressed='true'], [aria-current]` selectors.

## Risks / Trade-offs

- [Vue's template types don't know `commandfor`/`command`/`popover`/`closedby`] → bound through `v-bind="{...}"` objects (unchecked) instead of dropped.
- [RowActions is used in ~10 tables] → props/emits are unchanged; the top layer removes the old clipping problem rather than adding one.
- [Esc focus restoration differs across engines] → Esc is handled in the menu's keydown (`hidePopover()` + trigger focus), not left to the UA.
- [`inert` on `<header>` also inerts the 更新現價 button] → intended: the spec requires all controls unreachable during the fetch.

## Migration Plan

Pure frontend change, shipped with the built bundle; no data or API migration. Roll back by reverting.
