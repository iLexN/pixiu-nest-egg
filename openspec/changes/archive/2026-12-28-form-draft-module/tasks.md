# Tasks

## 1. Parse module

- [x] 1.1 Grow `frontend/src/parse.ts` with `numOrNull` (already present) and `strOrNull`, and verify `pnpm build` type-checks the new export.
- [x] 1.2 Add `parse.test.ts` covering `numOrNull` and `strOrNull` (blank/null/non-finite/trim) and verify `pnpm exec vitest run parse.test.ts` passes.

## 2. Form shell

- [x] 2.1 Add the shared form-shell classes (`.form-card`/`.form-grid`/`.form-field`/`.form-wide`/`.form-preview`/`.form-checkbox`/`.form-actions`) to `style.css`, and verify `pnpm build` still passes.

## 3. useForm module

- [x] 3.1 Add `frontend/src/form.ts` with `useForm({ empty, fromEntity, save })` returning `{ form, submit, busy, error, uid }`, and verify `pnpm build` compiles it.
- [x] 3.2 Add `form.test.ts` covering editing-sync (null → `empty`, entity → `fromEntity`), reset-on-create, and the submit-through-`run` protocol, and verify `pnpm exec vitest run form.test.ts` passes.

## 4. Adopt in the four editable forms

- [x] 4.1 Migrate `StockForm.vue` to `useForm` + shell + `parse.ts`, delete its private `optional`/`optionalNumber` and `.grid` CSS, and verify `pnpm build` and `pnpm exec vue-tsc --noEmit` pass and the stock create/edit UI still works.
- [x] 4.2 Migrate `TradeForm.vue` the same way (delete private `num`), and verify `pnpm build` passes and the trade create/edit UI still works.
- [x] 4.3 Migrate `DividendForm.vue` the same way (delete private `num`/`toInput` stays as its `fromEntity` mapping), and verify `pnpm build` passes and the dividend create/edit UI still works.
- [x] 4.4 Migrate `DepositForm.vue` the same way (delete private `num`, keep `debitAccounts`/`converting` wiring in the form), and verify `pnpm build` passes and the deposit create/edit/convert UI still works.

## 5. Receive form

- [x] 5.1 Migrate `DividendReceiveForm.vue` to the shared form shell + `parse.ts` (delete private `num` and `.grid` CSS), and verify `pnpm build` passes and the 收訖 UI still works.

## 6. Docs + verify

- [x] 6.1 Update `AGENTS.md`'s "no unit tests" note to state the frontend unit-tests `form.ts` + `parse.ts` only, and verify the sentence reads correctly.
- [x] 6.2 Run `pnpm build`, `pnpm exec vue-tsc --noEmit`, and `pnpm exec vitest run`, and verify all pass.

## Workflow follow-up

- Archive the change after review.
