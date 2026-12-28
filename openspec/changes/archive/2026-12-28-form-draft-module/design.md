# Design

## Context

See proposal.md — Why. The five componentized forms each re-type a draft
scaffold, while `InlineForm.vue` (used by the inline views) and
`parse.ts::numOrNull` already own parts of the same job. The frontend's only
checks today are `vue-tsc` and the build; there is no test seam.

## Goals / Non-Goals

**Goals:**
- One `useForm` module owns draft state, the editing sync, the
  submit-through-`run` protocol, and reset-on-create.
- One form shell owns the grid/actions markup; one `parse.ts` owns numeric
  and text input parsing.
- Introduce a minimal vitest setup covering `useForm` and `parse.ts`.

**Non-Goals:**
- The 7 inline-form views stay as-is this change; they adopt the module
  later.
- No behavior change: field validation, previews, and per-entity payload
  shaping stay in each form.
- `useForm` does not own the extra watches (`watch(market)`,
  `watch(stocks)`) or extra state (`debitAccounts`, `accounts`) — those are
  domain wiring and stay in the form.

## Decisions

- **Seam: a callback trio.** `useForm({ empty, fromEntity, save })` returns
  `{ form, submit, busy, error, uid }`. The fixed protocol is
  `reactive(empty())` → `watch(editing)` (null → `empty()`, else
  `fromEntity(editing)`) → `submit()` runs
  `run(async () => { const saved = await save(); reset-if-create;
  emit('saved', saved) }, { reload: false })`. The three callbacks are the
  only things that vary, and they already exist in each form (as
  `emptyForm`, the `watch(editing)` body, and `submit`'s payload + api call).
- **`save` receives the draft, not the callbacks receive it.** `save` is
  `(form) => Promise<Row>`; the form builds its payload and calls the api
  (create vs update vs convert). Reset-on-create is decided by the module
  from `editing == null`, so the form stops hand-writing the reset.
- **Receive form is a different module shape.** `DividendReceiveForm` has no
  `editing`/create-vs-edit, so it does not fit the trio. It adopts the shell
  + `parse.ts` only. Forcing it through `useForm` would widen the interface
  to fit one odd caller — rejected.
- **One shell, as shared form CSS.** The entity forms (four editable +
  `DividendReceiveForm`) share `.card`/`h3`/`.grid`/`.field`/`.wide`/
  `.actions` markup; `InlineForm` is the distinct inline-view idiom. So the
  shell is a set of `.form-*` classes in `style.css`, not a stretch of
  `InlineForm` — which would have changed the card visual and mixed the two
  idioms. (The original `minmax(9rem)` grid on `StockForm` normalizes to
  the shared `11rem`.)
- **`parse.ts` grows; private copies deleted.** `numOrNull` and `strOrNull`
  become the single parse vocabulary; `EditableAmountCell` is left alone
  (its numeric check is a separate concern, not part of this change's five
  forms).
- **Vitest, narrowly.** `form.ts` and `parse.ts` get unit tests; views stay
  untested (wiring). `AGENTS.md`'s "no unit tests" note is updated to say the
  frontend unit-tests `form.ts` + `parse.ts` only.

## Risks / Trade-offs

- The shell extension touches shared markup that five forms and the receive
  form render from — a CSS regression is visible but caught by the build and
  manual spot-check. → Migration is form-by-form, `vue-tsc` + build after
  each.
- `useForm` is generic over `Row`/`FormState`; a too-narrow first draft
  might not fit all four editable forms (Dividend's conditional receipt
  fields, Deposit's convert branch). → The `save(form)` shape absorbs these;
  any form that truly doesn't fit stays out of scope rather than forcing the
  interface wide.
- Introducing vitest adds a dev dependency and a second check path. → Scoped
  to two files so it does not become a frontend-testing project.
