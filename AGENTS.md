# Wealth report stock tracker

Local Rust + SQLite + Vue app that replaced the stock-trade and other sections of `財富分析報告.xlsx`. The migration is complete and the workbook is retired — `data/wealth.db` is the only source of truth.

## Documentation map

- `openspec/specs/` — normative behavior: what the app SHALL do, per capability. Authoritative for "is this correct?" questions; update it through an OpenSpec change, not by editing specs directly.
- `docs/DATA_FLOW.md` — mechanics index for human readers: UI action → API → table → calculation. The detail lives in topic files: `docs/stocks.md`, `docs/deposits.md`, `docs/investments.md`, `docs/overview.md`, `docs/database.md`.
- `openspec/changes/archive/` — archived designs, delta specs, and checklists per migration step.
- `http://127.0.0.1:8787/scalar` (running backend) — live OpenAPI playground; the fastest way to inspect the API surface.
- This file — AI work rules only. Do not add behavior descriptions or flow narratives here; they belong in specs or docs.

## Change workflow

- Behavior changes (new capability, changed rule, new endpoint/table) go through OpenSpec: `openspec propose` creates `openspec/changes/<name>/` with proposal, design, delta specs, and tasks; `openspec apply` implements the tasks; `openspec archive` merges the delta specs into `openspec/specs/`. The `.agents/skills/openspec-*` skills wrap these steps.
- When archiving a change (`openspec-archive-change`), always sync delta specs into `openspec/specs/` without asking — treat "Sync now" as the standing answer. Only stop and ask when a capability is sync-blocked or the post-sync verification fails. After the archive completes, suggest a one-line commit message for the change.
- Bug fixes and refactors that keep specified behavior unchanged also go through OpenSpec — `openspec/changes/archive/` is kept as the complete change history. Still update `docs/` if wiring changed.

## Layout

- `backend/` — axum HTTP API, SQLite persistence via sqlx. `backend/src/routes/` holds thin HTTP adapters (extract input, validate, map errors); `backend/src/service/` composes across stores; `backend/src/store/` owns all SQL and returns `StoreError`; `backend/src/calc/` is pure calculation.
- `backend/migrations/` — numbered sqlx migrations, applied automatically on startup.
- `frontend/` — Vue 3 + TypeScript + Vite UI. Pages in `src/views/`, shared widgets in `src/components/`, API client in `src/api.ts` (model types generated into `src/api-types.ts`), display formatting in `src/format.ts`.
- `data/wealth.db` — the local SQLite database with real personal financial data. `data/` is gitignored; a fresh clone gets an empty database created by migrations.

## Run locally

Backend, serving the built frontend and API on `http://127.0.0.1:8787`:

```sh
cd frontend && pnpm install && pnpm build
cd ..
cargo run -p wealth-backend --bin wealth-backend
```

Development mode with Vite on `http://127.0.0.1:5173` and `/api` proxied to the backend:

```sh
cargo run -p wealth-backend --bin wealth-backend
cd frontend && pnpm dev
```

Environment variables:

- `WEALTH_DB=/path/to/wealth.db` — override the database path.
- `WEALTH_ADDR=127.0.0.1:8787` — override the backend bind address; keep it loopback-only.

Never run experiments or seeded servers against `data/wealth.db`. Use a scratch database, e.g. `WEALTH_DB=/tmp/wealth-test.db cargo run ...`, and a spare port via `WEALTH_ADDR` if the real backend is already running.

## Frontend API types

`src/api-types.ts` is generated from the OpenAPI doc; `src/api.ts` aliases its model interfaces to the generated schemas. `src/api-paths.ts` is generated alongside it (`operationId → {path, method}`) and feeds the `call<K>` seam every `api` method uses. After changing `models/*.rs` or a handler's `#[utoipa::path]` request/response type:

```sh
cd frontend && pnpm gen:api   # export_openapi dumps openapi.json, openapi-typescript emits api-types.ts, gen-api-paths emits api-paths.ts
pnpm build                    # vue-tsc is the drift check
```

Never hand-edit the `components['schemas']` aliases, `api-types.ts`, or `api-paths.ts`; the `api` object, `request()`, and frontend-only types in `api.ts` stay hand-written — each `api` method is a one-line `call('operation_id', {path?, query?, body?})` wrapper. Server response/body shapes in `api.ts` are always `S['…']` aliases — never re-declared interfaces; only frontend-only types (filters, convenience wrappers) stay hand-written. `frontend/openapi.json` is gitignored — regenerated from source on every run, so codegen never types a stale server.

## Verification

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cd frontend && pnpm build && pnpm exec vue-tsc --noEmit
```

Backend tests are inline `#[cfg(test)]` modules next to the code they cover. The frontend has no unit tests; `vue-tsc` and the build are the checks.

## Working rules

- When asking the user questions, ask one focused question at a time and wait for the answer — never batch a list of questions.
- When a task changes backend or frontend-built code, restart the running backend afterwards so http://127.0.0.1:8787/ reflects it: kill the `wealth-backend` process (`lsof -ti :8787 | xargs kill`), then start it detached so it outlives the agent's shell — `nohup cargo run -p wealth-backend --bin wealth-backend > /tmp/wealth-backend.log 2>&1 < /dev/null & disown` (a plain `&` background job dies when the agent's shell session closes) — and confirm the API answers from a separate shell. The user verifies against the live `data/wealth.db` — this restart is expected, not an "experiment" on the live DB.
- The backend is the source of truth for validation, persistence, and all financial calculations. The frontend collects input, renders API responses, and formats values for display; temporary previews are never authoritative.
- Handlers carry `#[utoipa::path]` annotations and are registered in `api_router` via `utoipa_axum::routes!` — never `.route()`, which compiles but skips documentation. `routes::tests::openapi_documents_every_api_operation` pins the exact path+method list; update it when adding or removing endpoints.
- Schema changes are a new `backend/migrations/NNNN_name.sql`. Never edit an existing migration — every local database has already applied it. Update `docs/database.md` in the same change.
- Money and prices are stored and calculated as SQLite `REAL`/`f64`, matching the spreadsheet. Do not round stored values. Dates are `TEXT` in `YYYY-MM-DD`. Audit timestamps are local RFC 3339 with a numeric offset, written by `store::now_timestamp()`; migrations producing timestamps must emit the same format. Display formatting only: money 2 decimal places, prices/averages up to 4, percentages 3.
- Frontend form inputs declared `type="number"` (or bound with `v-model.number`) store numbers, not strings — coerce with `Number(...)`/`String(...)` instead of calling `.trim()` on them.
- Date fields use `<DateInput>` — the shared `YYYY-MM-DD` text input + 📅 picker — not a native `<input type="date">`. Exception: native input is acceptable when a native attribute is needed that `DateInput` can't carry (e.g. `IbkrCard`'s `transfer_date` needs `:max`).
- Spreadsheet-compatible behavior that is intentional — do not "fix" it:
  - HK trade input derives `fee = buy total − 股數 × 單價`; US input derives `buy total = 股數 × 單價 + fee`.
  - `加權平均買入單價 = 總買入成本 ÷ Σ BUY 股數` divides by shares **bought**, not shares held; a SELL never reduces 總買入成本.
  - Stocks with no 現價, zero holdings, or no derived market value are excluded from market-value totals; the summary lists them in `totals.excluded_codes`.
- Layer rules: no SQL in `routes/` outside tests; nothing outside `routes/` imports `routes`; `ApiError` only in `routes/`, `error.rs`, and `prices.rs` (fetch/apply logic shared with `routes/`); `calc/` has no sqlx/axum; `store/` doesn't import `service`.
- When behavior or wiring changes, update the specs and/or `docs/` — not this file.
- Keep `.agents/skills/wealth-api/` in sync in the same change: the question→endpoint table when routes change (the pinned list in `routes::tests::openapi_documents_every_api_operation` diffs them), `references/glossary.md` when `GLOSSARY.md` terms change.

## Migration status

Migration out of the workbook is complete and the workbook is retired. The `YYYY回報率` projection sheets, 開心Pool independent ledger, 香港年金, FIRE, and ref1 were dropped, not migrated.

## Agent skills

### Issue tracker

Issues live as markdown files under `.scratch/<feature>/` for pre-implementation work (triage queue, wayfinder decision tickets); all implementation changes go through OpenSpec (see Change workflow) so `openspec/changes/archive/` stays the complete history. See `docs/agents/issue-tracker.md`.

### Triage labels

The five canonical labels (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`) recorded as `Status:` values on issue files. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context layout: `GLOSSARY.md` + `docs/adr/` at the repo root. See `docs/agents/domain.md`.

### Agent-facing API

`.agents/skills/wealth-api/` — the `wealth-api` skill teaches external agents (Hermes running on whichever machine holds the checkout, reached over Signal) read-only access to the local API at `127.0.0.1:8787` plus the price-refresh write. Its endpoint table and `references/glossary.md` are a deliberate cache — sync them per the working rule above.

`.agents/skills/wealth-ops/` — the `wealth-ops` skill lets Hermes start/stop/update (git pull) the app and back up/restore the DB through `scripts/wealthctl.sh`. Keep its subcommand table in sync with the script.
