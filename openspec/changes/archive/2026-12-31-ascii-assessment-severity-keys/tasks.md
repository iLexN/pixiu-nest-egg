# Tasks

## 1. Make the severity lookup ASCII-named

- [x] 1.1 In `frontend/src/views/AssessmentView.vue`, replace the
  Chinese-keyed `severityClass` record with a `severityClass(severity)` switch
  keyed on the labels as `case` string literals; keep the same
  `needs-action` / `watch` / `positive` classes.
- [x] 1.2 Import `Assessment` (or key on `Assessment['severity']`) and drop the
  now-unused `AssessmentResponse` import.
- [x] 1.3 Update both template lookups (`:class` on the card and on the
  severity tag) to call the function.

## 2. Verification

- [x] 2.1 `pnpm exec vue-tsc --noEmit` is clean.
- [x] 2.2 Exhaustiveness still holds: a scratch file with an extra severity in
  the union fails `tsc` with TS2366.
- [x] 2.3 `pnpm test` and `pnpm build` pass.
- [x] 2.4 Restart the running backend so the rebuilt frontend is served.

## Workflow follow-up

- Archive the change; no delta specs to sync (`skip_specs: true`).
