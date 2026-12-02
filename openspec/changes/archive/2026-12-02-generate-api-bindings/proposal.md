# Proposal

## Why

`frontend/src/api.ts` hand-maintains ~90 method bindings that mirror the
OpenAPI surface `gen:api` already generates types for: path strings,
HTTP methods, and request/response shapes are a second, drift-able copy.
`Partial<NewDeposit>`-style patch types make it worse — a server-side
patch-field change compiles fine and silently sends ignored fields.

## What Changes

- `gen:api` gains a third step: `scripts/gen-api-paths.mjs` reads
  `openapi.json` and emits `src/api-paths.ts` —
  `OP_PATHS: Record<keyof operations, {path, method}>`.
- `api.ts` gains a typed `call<K extends keyof operations>(key, args)`
  seam: path/query/body types come from `operations[K]`; it substitutes
  `{x}` path params, appends the query string, and returns the op's 2xx
  JSON type.
- Each `api` method becomes a one-line `call('op_id', …)` — names,
  signatures, defaults, doc comments unchanged; views untouched.
- PATCH bodies move `Partial<NewX>` → `S['XPatch']` — server patch-field
  changes now break `vue-tsc`.
- `*Filters` interfaces stay (literal-union narrowing the spec lacks);
  methods with no matching op stay on `request`.

## Capabilities

_(None — pure refactor; `.openspec.yaml` sets `skip_specs: true`.)_

## Impact

- **New**: `frontend/scripts/gen-api-paths.mjs`,
  `frontend/src/api-paths.ts` (generated).
- **Edits**: `frontend/src/api.ts`, `frontend/package.json` (`gen:api`).
- **Behavior**: identical — same requests; only the mechanism that
  produces path/method/body changes.
