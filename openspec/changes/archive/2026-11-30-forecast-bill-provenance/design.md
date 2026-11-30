# Design

## Context

See `proposal.md`. `service::export::build` currently calls `overview::build(pool)` and `forecast::build(pool)`, each of which opens `service::wealth::LiveContext` — duplicating the context load. `service::overview::ibkr_block(&LiveContext)` already establishes the "variant for a caller holding the context" pattern. For provenance, `export::export_months` checks `bill`-cell `plan_items.is_empty()` to decide whether `month.bill` is the recurring 差餉 default; `calc::forecast` applies that default (`BILL_QUARTER_MONTHS`, overridden by stored `bill` items) and therefore already knows the answer.

## Goals / Non-Goals

**Goals:**

- One `LiveContext::open` per Analysis export.
- `bill` provenance emitted by `calc::forecast` as data; `export` consumes, never re-infers.
- `GET /api/forecast` gains only the additive `bill_from_default` field — every other response byte unchanged.

**Non-Goals:**

- Any change to the synthesized-差餉 export semantics (the `analysis-export` spec already describes them; behavior is unchanged).
- Refactoring `export::holdings`/`summarize_market` — it does not use `LiveContext`.
- Frontend components — only regenerated types.

## Decisions

### 1. `build_with_ctx(&LiveContext)` variants, `build(pool)` as thin wrapper

**Rationale:** `service::overview::ibkr_block(ctx)` sets the precedent. `export::build` opens `LiveContext` once and passes `&ctx` to `overview::build_with_ctx` and `forecast::build_with_ctx`; each `build(pool)` becomes `let ctx = LiveContext::open(pool).await?; Self::build_with_ctx(&ctx).await` so the two public endpoints keep their signatures. `forecast::build` additionally needs values loaded outside the ctx (`load_month`, `load_interest_events`, `hk_suggestion_trades`, `ibkr transfers`, `forecast items`) — those stay inside `build_with_ctx` and take `pool` too, so the signature is `build_with_ctx(pool, &ctx)`.

### 2. `ForecastMonth.bill_from_default: bool`

**Rationale:** In `calc::forecast_grid`, `bill` is `Some(Σ items)` when stored `bill` items exist, else `Some(−bill_amount)` on `BILL_QUARTER_MONTHS`, else `None`. `bill_from_default` is `true` exactly in the second case — set at the same site, so the "stored items replace the default" rule cannot drift from its effect. `export_months` pushes the synthesized `差餉` entry iff `month.bill_from_default`, dropping the `plan_items.is_empty()` inference entirely. The field serializes into `ForecastResponse.months[]` (additive; `#[serde]` default naming, `bill_from_default`).

**Alternatives considered:**
- Exposing a shared calc predicate and letting `export` recompute — rejected: still makes the consumer responsible for knowing when to ask; provenance-as-data is the deeper fix.
- Freezing the wire schema via `#[serde(skip)]` — rejected: the field is genuinely part of the forecast contract and costs nothing to ship; spec documents it.

### 3. Spec delta on `overview` (not a `forecast` spec)

`/api/forecast` is specced under the `overview` capability (`openspec/specs/overview/spec.md`): MODIFY "Forecast projection block" to carry `bill_from_default` in the field list, and MODIFY "Forecast deposit finish and bill rows" to define the field's semantics (`true` iff `bill` is the quarter-month default −`bill_amount`; `false` when stored `bill` items produce `bill` or `bill` is absent). `analysis-export` needs no delta — its synthesized-差餉 scenarios describe behavior that does not change.

## Risks / Trade-offs

- **`ForecastMonth` is `PartialEq`-compared in calc tests** — existing constructors in tests need the new field; mechanical.
- **Generated types drift** — `pnpm gen:api` + `pnpm build` (vue-tsc) in the same change keeps `api-types.ts` honest.
