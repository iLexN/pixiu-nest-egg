# Tasks

## 1. Pure rule engine (`backend/src/calc/assessment.rs`)

- [x] 1.1 Define the rule input struct (forecast 活期/ref-check slice, per-market stock summaries, deposit/bond 已到期未收 facts, AIA next-pay facts, 待定 receipt facts, Money Master/goal facts), the `Assessment`/`figures`/`refs` types, and the documented constants (`CONCENTRATION_ALERT`, `UNREALIZED_WORST`, `UNREALIZED_BEST`, `AIA_NEXT_PAY_DAYS`); verify with `cargo build -p wealth-backend`
- [x] 1.2 Implement severity → domain → insertion-order sorting, the all-clear contract (`assessments` empty when nothing fires), and the money/rate formatting helper (`HK$` + thousands separators + 2 dp); verify with unit tests that pin the ordering and exact formats
- [x] 1.3 Implement the 流動性 rules `cash.ref_check` (需行動)， `cash.card_outstanding` (留意)， `cash.fx_unset` (留意) with the spec's firing/absence cases; verify with `calc` unit tests pinning `rule_key`, severity, figures, and sentence for each rule and each spec scenario
- [x] 1.4 Implement the 應收款 rules `receivables.matured_unreceived` (需行動)， `receivables.aia_next_pay` (留意), `receivables.pending_unknown` (留意); verify with unit tests covering the spec scenarios including the excluded/in_account case
- [x] 1.5 Implement the 股票 rules `stocks.concentration` (需行動), `stocks.unrealized_worst` (留意), `stocks.unrealized_best` (正面), `stocks.excluded_count` (留意) per market; verify with unit tests for the single-stock market, below-cutoff, and middling-returns cases
- [x] 1.6 Implement the 現金流 rules `cashflow.forecast_cash_low` (需行動), `cashflow.money_master_gap` (留意) including the salary-unset guard; verify with unit tests for the thin-month, comfortable-month, and pace-above-salary cases
- [x] 1.7 Implement the 目標 rules `goals.eta_after_target` (需行動), `goals.living_budget_red` (留意), `goals.invest_target_pace` (留意) including the target-met and absent-figure guards; verify with unit tests for each spec scenario

## 2. Read model and endpoint (`backend/src/service/assessment.rs`, `backend/src/routes/assessment.rs`)

- [x] 2.1 Build `service::assessment::build` composing `overview::build`, `forecast::build`, `summarize_market` (HK + US), and the deposit/bond/AIA/待定 reads, mapping them into the `calc` inputs; re-export the response types route-side; verify with service tests on a `connect_memory` database seeding each rule firing at least once and asserting `rule_key`/`domain`/`severity`/`text`/`figures`/`refs`
- [x] 2.2 Add the read-only, live-derivation service test: change a figure between two calls and assert the second response reflects it while nothing persists; verify it passes alongside 2.1's tests
- [x] 2.3 Add `GET /api/assessment` with `#[utoipa::path]`, register via `utoipa_axum::routes!`, and extend `routes::tests::openapi_documents_every_api_operation`; verify `cargo test -p wealth-backend routes::tests` passes and `cargo clippy --all-targets --all-features -- -D warnings` + `cargo fmt --check` are clean

## 3. Frontend (`frontend/src`)

- [x] 3.1 Regenerate types with `pnpm gen:api` and add the one-line `call('assessment', …)` wrapper in `api.ts`; verify with `pnpm exec vue-tsc --noEmit`
- [x] 3.2 Create `AssessmentView.vue` with the page-lifecycle wiring, rendering the response order as cards (severity class red/amber/green, 域 tag, `text`), rendering 「一切如常 — 無需行動」 when the list is empty, and no dismiss/edit controls; verify with `pnpm build` and `pnpm exec vue-tsc --noEmit`
- [x] 3.3 Add the 評估 sub-tab to the 總覽 group's sub-tab row (after HappyPool, before the Export link) and wire the route to `AssessmentView`; verify with `pnpm build` and by opening 總覽 → 評估 in the dev app

## 4. Docs and skill sync

- [x] 4.1 Add the 評估 section to `docs/DATA_FLOW.md` (+ topic file for the flow: page → `GET /api/assessment` → composed builders → rules → cards) and check existing docs' cross-references; verify the flow reads step-by-step against the implemented code
- [x] 4.2 Sync `.agents/skills/wealth-api/`: add `assessment` to the question→endpoint table (matching the pinned OpenAPI test list) and mirror the new `GLOSSARY.md` 評估 terms into `references/glossary.md`; verify the table matches `openapi.json`'s path+method list

## 5. Full verification

- [x] 5.1 Run `cargo test && cargo clippy --all-targets --all-features -- -D warnings && cargo fmt --check`; verify all green
- [x] 5.2 Run `cd frontend && pnpm test && pnpm build && pnpm exec vue-tsc --noEmit`; verify all green
- [x] 5.3 Restart the running backend per the working rules and confirm `GET /api/assessment` answers and the 評估 page renders on http://127.0.0.1:8787 against the live `data/wealth.db`

## 6. Review remediation

- [x] 6.1 Correct pure-rule formatting and boundaries: percentages at 3 dp, every offending forecast month in `cashflow.forecast_cash_low`, strict 生活預算 threshold comparison, and on-or-past maturity handling; add regression tests for each finding
- [x] 6.2 Correct service/read-model inputs: empty-database all-clear, USD-rate ref-check guard, US-only FX exposure, active-only concentration totals, and missing-price-only exclusions; add service and calc regression tests
- [x] 6.3 Replace assessment reference/receipt kind strings with serialized enums and make the forecast response own the cash red-line threshold consumed by both assessments and `ForecastGrid`; regenerate API types and update affected docs/spec wording
- [x] 6.4 Run the full backend/frontend verification suite, restart the backend, and confirm `GET /api/assessment` and the 評估 page against the live database

## 7. Assessment terminology

- [x] 7.1 Rename the feature to Assessment / 評估 across the API, backend/frontend code, docs, glossary, agent-facing skill, and OpenSpec artifacts; rename the active change to `add-assessment` and regenerate the frontend API types
- [x] 7.2 Run the full backend/frontend verification suite and strict OpenSpec validation, restart the backend, and confirm `GET /api/assessment` plus the 評估 page against the live database

## Workflow follow-up

- After the project's review requirements are satisfied, run `openspec archive` (sync delta specs into `openspec/specs/` without asking) and suggest a one-line commit message.
- Run `trail check` before committing or pushing.
