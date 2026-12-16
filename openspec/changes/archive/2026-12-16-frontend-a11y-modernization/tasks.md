# Tasks

## 1. Platform primitives

- [x] 1.1 `frontend/index.html`: `<html lang="zh-Hant-HK">`
- [x] 1.2 Rewrite `components/RowActions.vue` on popover + invoker commands + anchor positioning (per-instance `useId()` id and anchor name, `aria-haspopup="menu"` + `:aria-expanded`, `role="menu"`/`menuitem`, keydown for ArrowUp/ArrowDown/Home/End/Esc, keyboard-open focus, `hidePopover()` + trigger focus on pick; drop `.backdrop`, the document listener, and z-index)
- [x] 1.3 Add `components/ConfirmDialog.vue` (`<dialog closedby="any" aria-labelledby>`, `<h1>` message, `<form method="dialog">` with autofocused 取消 `value="cancel"` and 確定 `value="ok"`, read + reset `returnValue` on `close`); add `registerConfirmDialog`/`confirmDialog` to `page.ts` and await it in `run` instead of `window.confirm`
- [x] 1.4 Add `src/a11y.ts` (`announce`, `fieldA11y`) and `components/Announcer.vue` (always-mounted visually-hidden `role="status"` + `role="alert"` regions); wire `usePage` (run success polite, run/reload error assertive) and `App.vue` `fetchMessage`
- [x] 1.5 Mount `ConfirmDialog` and `Announcer` in `App.vue`; `:inert="fetching"` on `<header>`/`<main>`; `role="status"` on `.fetch-overlay`; nav `aria-label`s; `aria-pressed` on group/market buttons; `aria-current="page"` on the active tab; non-colour active cue

## 2. Forms, cells, tables, global styles

- [x] 2.1 `FieldError.vue` takes `id`; in `TradeForm`, `StockForm`, `DepositForm`, `DividendForm`, `DividendReceiveForm` move each `<FieldError>` out of the `<label>` into a `.field` wrapper (same flex-column styling) and bind `fieldA11y` on the control
- [x] 2.2 `EditableAmountCell.vue`: `@keydown.enter` with `!e.isComposing` guard, `@keydown.esc`, `:aria-label="label"`
- [x] 2.3 `HappyPoolView.vue`: `throw new Error('複製失敗', { cause: err })`, `aria-label="複製 <year>"` on the copy button, `announce('已複製')` on success
- [x] 2.4 `style.css`: `:root { font-size: 93.75%; color-scheme: light }` (replacing `font-size: 15px`), `.visually-hidden` utility, global `[popover]` reset if needed
- [x] 2.5 Add `<caption>` (`.visually-hidden` where a heading labels the table) and `scope="col"` on thead `<th>` across all `components/*Table.vue`, `IbkrCard`, `ForecastGrid`, `MonthDetailPanel`, and every view table

## 3. Docs and verification

- [x] 3.1 AGENTS.md: add the browser-support working rule; update `docs/stocks.md` "browser confirmation" wording
- [x] 3.2 `cd frontend && pnpm build && pnpm exec vue-tsc --noEmit` pass; `pnpx modern-web-guidance@latest legacy-scan frontend/src --json` reports 0 findings
- [x] 3.3 Manual check against a scratch backend (`WEALTH_DB=/tmp/wealth-a11y.db WEALTH_ADDR=127.0.0.1:8788`): ⋯ menu keyboard open/arrows/Home/End/Esc/pick focus behaviour and edge flipping; 刪除 dialog focus on 取消, Esc/取消/backdrop cancel, 確定 deletes; live region announces a save; tab buttons expose `aria-current`

## Workflow follow-up

- Archive the change with `openspec-archive-change` (syncing the `app-navigation` delta spec) after review.
- Run `trail check` before committing.
- Restart the real backend on :8787 per AGENTS.md so the built frontend reflects the change.
