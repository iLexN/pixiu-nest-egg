# Design

## Context

The app's read models follow the repo's settled structure (`.trail/learnings/2026-11-16-page-read-models-*`): every page read model is one `service::<domain>` call returning `Result<_, StoreError>`, the route `pub use`-re-exports the response struct so OpenAPI/`api-types.ts` names stay stable, and `calc/` holds pure derivations. `service::export::build` already composes `overview::build` + `forecast::build` + `summarize_market` for one derived-on-read snapshot — the closest precedent for a cross-domain read. The v1 rule catalog and its thresholds are pinned in `specs/assessment/spec.md`; this doc covers the wiring under those requirements.

Constraints that hold here: no SQL in `routes/`; `calc/` has no sqlx/axum; money stays `f64` with display-only rounding; `#[utoipa::path]` + `utoipa_axum::routes!` with `openapi_documents_every_api_operation` pinning the path list; no migrations or settings keys are needed.

## Goals / Non-Goals

**Goals:**

- One deterministic endpoint whose rule inputs are the *same figures the pages show* — an assessment may never cite a number that contradicts a page.
- Rule wording reviewable and pinnable in exactly one module; `cargo test` pins each rule's `rule_key`, figures, and severity.
- Read-only throughout: nothing stored, nothing dismissible, no endpoint writes.

**Non-Goals:**

- No stored assessment or dismissal state (the `rule_key` contract is reserved for later).
- No settings keys for thresholds; the few new constants live in `calc` (promotion precedent: the sheet's `0.25` → `strategy.semi_liquid_target`).
- No AI narrative, no analysis-export changes, no clickable refs.

## Decisions

1. **Layering: rules pure in `calc/assessment.rs`, composition in `service::assessment::build`, thin adapter in `routes/assessment.rs`.**
   `calc` takes figures in and returns `Vec<Assessment>` (rule evaluation, ordering, text) — testable with constructors, no DB. The service layer composes the inputs and maps to the response. Alternatives: (a) embedding rules into `service::overview` — rejected, it would bloat the busiest builder and make rules harder to test in isolation; (b) putting evaluation in the route — violates the layer rules.

2. **Compose rule inputs from the existing page builders rather than re-deriving.**
   `service::assessment::build` calls the same builders the pages call — `service::overview::build` (Money Master, averages, goal rows and the ref-check figure), `service::forecast::build` (the grid's 活期 columns), `service::summary::summarize_market` for HK and US (active stocks, 市值， 未實現報酬率， `excluded_codes`), plus targeted summaries for deposits/bonds (已到期未收)， AIA (`next_pay_date`), and 待定 coupons/dividends. Alternatives: (a) one bespoke store read tuned for assessments — rejected, it re-derives figures the builders already own, and any drift there produces assessments contradicting the pages; mirrors of ref-check formulas are exactly the kind of second-home math this repo avoids; (b) reading the composed response twice — rejected, same cost, no benefit.

3. **Backend-composed text with a small formatting helper.**
   The `text` sentence is composed in `calc/assessment.rs` via a shared helper (`HK$` prefix, thousands separators, 2 dp for money; `%` with the house percentage precision for rates). This is generated prose, not a stored value — the "display formatting only in frontend" rule for tables stays intact, and the envelope's raw `figures` let tests pin numbers independently of wording. Alternative: frontend templates fed by structured facts — rejected, wording splits across the UI and `cargo test` cannot pin sentences.

4. **Envelope and response types mirror the read-model rule.**
   `AssessmentResponse { assessments: Vec<Assessment> }`, `figures` as a map of named numbers, `refs` as structured references whose `kind` is a serialized enum (`deposit`, `bond`, `coupon`, `stock`, etc.) — declared in `service/assessment.rs` next to the builder, `pub use`-re-exported from `routes/assessment.rs`, documented via `#[utoipa::path(response = AssessmentResponse)]` and registered with `utoipa_axum::routes!`. Pending receipts use their own coupon/dividend enum, converted into reference kinds only when an assessment fires. `pnpm gen:api` regenerates the frontend types.

5. **Constants with names and doc comments in `calc/assessment.rs`:**
   `CONCENTRATION_ALERT = 0.20`, `UNREALIZED_WORST = −0.10`, `UNREALIZED_BEST = 0.20`, `AIA_NEXT_PAY_DAYS = 14`; the 20000 cash red line lives in `calc/forecast.rs` and reaches both consumers through `ForecastResponse.cash_red_line`, while `semi_liquid_target`, the 生活預算 threshold formula, and Money Master's `coming_save` are re-used, not redefined. Promote a constant to 設定 only when a tuning need proves itself.

6. **Deterministic ordering in the response.**
   Severity rank (需行動 → 留意 → 正面)， then fixed domain rank (流動性 → 應收款 → 股票 → 現金流 → 目標)， then the rule's insertion order — the page renders exactly this order, so the all-clear case is the only empty state.

7. **Frontend: one `AssessmentView.vue` page plus page-lifecycle wiring.**
   The view loads `GET /api/assessment` on mount, renders the response order as cards (severity class, 域 tag, `text`), and shows 「一切如常 — 無需行動」 when the list is empty. The nav entry replaces the current sub-tab row ordering. No `useForm` — the page has no writes, so it carries the shared page-lifecycle reload/error protocol only. Rendering lives in the view, consistent with sibling pages; no test target beyond `vue-tsc`/build since the page has no parsing or form logic (the Vitest-ted modules — `form.ts`, `page.ts`, `parse.ts` — are untouched unless the lifecycle needs a new helper, in which case `page.ts` gains the test).

## Risks / Trade-offs

- [Heavier single read: `GET /api/assessment` runs several builders, costlier than a one-domain read] → same scale as `GET /api/export/analysis`, on-demand only; if real, rules are keyed so a lighter per-domain split can attach without contract changes.
- [Single-stock markets read 100% concentration] → documented spec scenario; the wording names the share rather than implying an error.
- [Wording drift between the spec scenarios and the composed text] → wording exists in one module; each rule's test pins `rule_key` + severity + figures, and the sentence is reviewed against the spec.
- [USD figures absent while the fx rate is unset could soften several rules] → deliberate: rules honor the same figure-absence rules the pages use (e.g. `cash.ref_check` stays quiet rather than computing a half-truth).

## Migration Plan

None: no schema, no settings, no stored state. Rollback is reverting the change; the endpoint is read-only so nothing accumulates to migrate or clean up.
