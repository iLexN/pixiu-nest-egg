# Proposal

## Why

A front-end review against Google's Modern Web Guidance found accessibility and platform gaps: a hand-built row menu that clips and isn't keyboard-operable, destructive actions confirmed through the native `window.confirm`, no live region so success/error results are silent to assistive tech, an overlay that blocks clicks but not the keyboard, and missing table/nav semantics. The app targets current Chrome only (Safari is not supported), so the fixes can ride on popover, invoker commands, CSS anchor positioning, `<dialog>`, and `inert` without polyfills or fallbacks.

## What Changes

- `RowActions` is rebuilt on the platform: an invoker-command trigger (`commandfor`/`command="toggle-popover"`), a `popover="auto"` `role="menu"` panel anchored with `position-area`/`position-try-fallbacks`, native light-dismiss, and a small keydown handler for ArrowUp/ArrowDown/Home/End (until `focusgroup` ships). The backdrop div and document keydown listener go away.
- A `ConfirmDialog` component on `<dialog closedby="any">` replaces `window.confirm` in `usePage.run`. Focus lands on 取消; Esc, 取消 and a backdrop click all decline.
- An `Announcer` component adds always-mounted `role="status"` and `role="alert"` live regions; `usePage` and the price-fetch outcome feed them through an `announce()` module. The visible `<p class="ok|error">` messages stay as they are.
- Field errors move outside the `<label>` that names the control, gain ids, and controls get `aria-invalid`/`aria-describedby` via a `fieldA11y` helper.
- Nav buttons get `aria-label`s, `aria-pressed` (groups, markets) and `aria-current="page"` (active sub-tab) plus a non-colour active cue. The fetch overlay gets `role="status"` and `<header>`/`<main>` get `:inert` while fetching.
- `<html lang>` becomes `zh-Hant-HK`; `:root` gets `font-size: 93.75%` and `color-scheme: light`; a `.visually-hidden` utility is added. Every table gets a `<caption>` (visually hidden where a heading already labels it) and `scope="col"` on its header cells. `EditableAmountCell` uses keydown with an `isComposing` guard and an `aria-label`. The HappyPool copy button names its year, throws an `Error` with `cause`, and announces `已複製`.
- AGENTS.md gains a browser-support working rule; `docs/stocks.md` stops saying "browser confirmation".

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `app-navigation`: new requirements for the in-app confirm dialog, the shared live region, keyboard-operable row action menus, and the inert fetch overlay.

## Impact

- Frontend only: `frontend/index.html`, `src/App.vue`, `src/page.ts`, `src/style.css`, `src/components/` (`RowActions`, new `ConfirmDialog`, new `Announcer`, `FieldError`, `EditableAmountCell`, the five forms that render `FieldError`), a new `src/a11y.ts`, every `*Table.vue` component, and every view that renders a table.
- Docs: `AGENTS.md` (browser-support rule), `docs/stocks.md` (confirm wording).
- No backend, schema, or API change. Browser support is narrowed to current Chrome — Safari and older engines are not supported.
