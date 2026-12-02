# Tasks

## 1. Generated plumbing

- [x] `frontend/scripts/gen-api-paths.mjs` emits `src/api-paths.ts` (`OP_PATHS`); add it to `gen:api` in `package.json`.
- [x] `call<K extends keyof operations>` in `api.ts` — path substitution, query encoding, 2xx response typing.

## 2. Wrapper rewrite

- [x] Convert every `api` method to `call('op_id', …)`; keep names, signatures, defaults, comments.
- [x] Patch bodies `Partial<NewX>` → `S['XPatch']`; reconcile any method with no matching op (stays on `request`).

## 3. Verify

- [x] `pnpm gen:api` emits `api-paths.ts` cleanly; `pnpm build` + `pnpm exec vue-tsc --noEmit` green.
- [x] Spot-check a filtered GET, a path-param PATCH, and a DELETE against the running backend.
