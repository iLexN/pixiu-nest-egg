# Proposal

## Why

The app already computes advisor-grade figures everywhere — 策略 tiers, 投資目標, blended rates, the 預測 grid — but it renders numbers and leaves the judgment to the user. A professional 理財顧問 adds precisely that judgment between visits: "your 半流動資金 sits below the quarter-of-流動資產 target", "these 已到期未收 amounts are still unreceived", "one stock is a third of your equity". A deterministic rule layer gives the app that voice under the existing quality bar (backend = source of truth, `cargo test`-pinned, OpenAPI-documented), while advisor-style AI prose remains the external analysis-export path — nothing new to that contract.

## What Changes

- **New read-only assessment layer** — `GET /api/assessment` evaluates a v1 catalog of deterministic rules over live data, derived on read; nothing is stored and the endpoint writes nothing (same guarantees as the analysis export).
- **Five domains, ~15 rules in v1**:
  - 流動性 — `ref check` below `semi_liquid_target`; credit-card balance outstanding at month end; USD rate unset hiding USD figures.
  - 應收款 — 已到期未收 deposits/bonds past their end or maturity; AIA `next_pay_date` approaching; 待定 coupons/dividends with no fixed amount.
  - 股票 — single-stock concentration at or above a cutoff; unrealized-return extremes (best/worst 未實現報酬率)； stocks excluded from totals for want of 現價.
  - 現金流 — 預測 months where 活期 dips below the 20000 red line or negative; Money Master `coming_save` above salary.
  - 目標 — goal rows with `eta_after_target` (ETA later than 目標日期); 生活預budget red-threshold breaches; 投資目標 `remain` pace.
- **One assessment envelope per rule fire** — a backend-composed Chinese sentence (money at 2 dp) carrying a stable `rule_key`, the domain, a severity (需行動 / 留意 / 正面)， the raw figures, and the entity refs the sentence mentions.
- **New 評估 page** — `AssessmentView` entered from the 總覽 group's sub-tab row (評估 after HappyPool, before the Export link), rendering the list severity-first; zero triggered rules renders 「一切如常 — 無需行動」.
- **Display-only, stateless** — no dismissal, no off switch, no interaction; `rule_key` is reserved so dismissal can bolt on later without a contract change.
- **Threshold source** — rules re-use existing derived values (`semi_liquid_target`, the 20000 red line, the 生活預算 threshold, Money Master gap); the few new cutoffs (e.g. concentration 20%) are documented constants in `calc`, not settings.
- Glossary updated in `GLOSSARY.md` (評估 / rule key / 需行動 / 留意 / 正面 — already landed); `.agents/skills/wealth-api/` stays in sync during implementation.
- Deferred by design: AI narrative in-app, dismissal machinery, threshold settings, clickable deep links.

## Capabilities

### New Capabilities

- `assessment`: the rule-based advisor layer — the endpoint, the assessment envelope, the v1 rule catalog with scenarios, severity ordering and the all-clear state, and the read-only/live-derivation guarantees.

### Modified Capabilities

- `app-navigation`: the 總覽 group's sub-tab row gains a selectable 評估 sub-tab after HappyPool (sub-tab membership and grouped-navigation scenarios updated; the 評估 page follows the 總覽 group's no-market-toggle rule).
- `overview`: `GET /api/forecast` exposes the backend-owned `cash_red_line`, consumed by both the grid's red styling and the cash-dip assessment so the two cannot drift.

## Impact

- **Backend** — new `calc/assessment.rs` (pure rule evaluation), `service::assessment` read model composing existing builders (`service::overview::build`, `service::forecast::build`, `service::summary::summarize_market`, deposit/bond/month reads — the `service::export` composition precedent), `routes/assessment.rs` thin adapter; `routes::tests::openapi_documents_every_api_operation` gains the pinned path. No migrations, no new tables, no settings keys.
- **Frontend** — new `AssessmentView.vue` + page-lifecycle wiring; a one-line `call('assessment', …)` wrapper in `api.ts`; `api-types.ts`/`api-paths.ts` regenerated via `pnpm gen:api`; the 總覽 sub-tab row entry.
- **Docs/skills** — `docs/DATA_FLOW.md` (+ topic file for the assessment flow); `.agents/skills/wealth-api/` endpoint table (diffs against the pinned OpenAPI test) and `references/glossary.md`.
- **Verification** — `cargo test`, `clippy -D warnings`, `fmt`, `pnpm test`/`build`/`vue-tsc`, backend restart per the working rules.
