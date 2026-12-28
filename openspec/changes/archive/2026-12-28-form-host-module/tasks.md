# Tasks

## 1. useEditableForm module

- [x] 1.1 Add `useEditableForm(reload, message, savedMessage)` to `page.ts`, returning `{ editing, showForm, toggle, cancel, edit, saved }`, and verify `pnpm build` compiles it.
- [x] 1.2 Add `page.test.ts` covering `toggle` (editing switches to a fresh create form), `cancel`, `edit`, and `saved` (message-before-reset + reload), and verify `pnpm exec vitest run page.test.ts` passes.

## 2. Adopt in the four host views

- [x] 2.1 Migrate `StocksView.vue` to `useEditableForm` (message `已更新`/`已新增` via `wasEditing`), delete its `toggleForm`/`cancelForm`/`startEdit`/`onSaved` and `showForm`/`editing` refs, and verify `pnpm build` + `vue-tsc --noEmit` pass and the stock create/edit UI still works.
- [x] 2.2 Migrate `TradesView.vue` the same way (message `已儲存交易 #id`), and verify `pnpm build` passes and the trade create/edit UI still works.
- [x] 2.3 Migrate `DividendsView.vue` the same way (fixed `已儲存派息記錄`, wrap `edit`/`saved` to clear `receiving`), and verify `pnpm build` passes and the dividend create/edit/receive UI still works.
- [x] 2.4 Migrate `DepositHistoryView.vue` the same way (message `已儲存定期 #id`, wrap `edit`/`saved` to clear `receiving`), and verify `pnpm build` passes and the deposit create/edit/receive UI still works.

## 3. Docs + verify

- [x] 3.1 Update `AGENTS.md`'s vitest-scope note to include `page.ts` (`useEditableForm`), and verify the sentence reads correctly.
- [x] 3.2 Run `pnpm test`, `pnpm build`, and `pnpm exec vue-tsc --noEmit`, and verify all pass.

## Workflow follow-up

- Archive the change after review.
