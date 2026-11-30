# Design

## Context

See `proposal.md`. Four inline numeric-edit sites share state shape (`editing*` + draft) and markup (number input + Enter/Esc + 儲存/取消). Semantics differ in two dimensions: empty draft — error (OverviewView `金額必須是數字`, SummaryView `現價必須是數字`) vs clear-to-null (YearReviewView) — and negative values — rejected (`數值必須是非負數字`) except YearReviewView's `sold_pl`, `invested_adjustment`, `raise`. The frontend has no unit tests; `vue-tsc` + `pnpm build` are the checks. Component conventions: `src/components/` holds widgets like `StockTable.vue`, `InlineForm.vue`; parents run API calls through a `run(async …)` helper that sets `message`/`error`.

## Goals / Non-Goals

**Goals:**

- One `EditableAmountCell` component owns editing state per instance; the shared-`editingId` collision (Manual asset id == Cash account id → inputs in both tables) disappears by construction.
- Call sites keep their `run(async () => api.updateXxx(...), { message: … })` wrappers — `save` payload is `number | null`.
- Identical validation messages, display output, and PATCH payloads per site.

**Non-Goals:**

- `SummaryView`'s note edit (`editingNote`/`noteDraft`) — text input, different payload semantics; stays inline.
- Form-level edits (`InlineForm.vue`, `StockForm.vue`, etc.) — different interaction.
- Any backend/API change.

## Decisions

### 1. Component over composable

**Rationale:** `useInlineEdit` would share logic but keep one `editing*` ref per view, so the OverviewView collision would still need a namespaced-key patch. Per-instance state inside `EditableAmountCell` removes the bug class entirely and deduplicates the markup too.

### 2. Props: `value`, `nullable`, `allowNegative`, `label`

**Rationale:** Two booleans cover all four sites exactly: `nullable` for YearReview's clear-to-null vs the required-number sites; `allowNegative` for `sold_pl`/`invested_adjustment`/`raise`. A caller-supplied `validate` prop was rejected — it pushes parsing back into every call site, weakening the module. Validation copy stays per-site via `label` so messages are byte-identical (`金額必須是數字` etc. — the component formats `` `${label}必須是數字` `` / `` `${label}必須是非負數字` `` or takes full message props, whichever reads cleaner at the call sites).

### 3. `save` emit vs API call inside

**Rationale:** The component emits `save(amount: number | null)` and does NOT call `api` itself — keeps it pure UI, consistent with `StockTable`/`DepositTable` which emit actions to parents, and lets each parent keep its `run()` wrapper (error/message handling stays identical). Errors thrown by the parent's save propagate through `run` exactly as today; the component only validates parse/null/negative before emitting.

### 4. Display slot for YearReview's richer cell

**Rationale:** YearReview's non-editing cell shows `輸入` when null, `*` for manual values, and `yoy`/`sub` siblings — expose a scoped/default slot (or a `display` render prop equivalent) so the view keeps that markup while the component owns edit state. For the simpler sites (Overview, Summary) the default display is `fmtMoney(value) || '—'` with a `編輯` link/button matching existing styling.

## Risks / Trade-offs

- **Template differences per site** — Overview cells live in `<td>`/`v-if` contexts; the component should render as a `<td class="num">`-compatible element or a fragment the sites place correctly (match existing table markup; check `cell-input`/`link` CSS classes are reused).
- **Keyboard focus** — current inputs appear inline on click; the component should autofocus on edit open to preserve UX (check whether current code autofocuses — if not, adding it is a small UX change; keep parity unless trivially correct to add).
- **YearReview `year:field` keying** — `editingCell === "${year}:${field}"` disappears; each cell's own state is sufficient since cells are keyed by `v-for` already.
