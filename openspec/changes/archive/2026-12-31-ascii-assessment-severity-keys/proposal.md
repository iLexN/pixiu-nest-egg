# Proposal

## Why

The editor's "Non-ASCII characters" inspection flags `AssessmentView.vue` lines
13–15: the severity→CSS-class lookup uses the backend's Chinese severity labels
(`需行動`, `留意`, `正面`) as object-literal property names, and those are
identifiers. The same rule already holds on the Rust side (`non_ascii_idents`
is enforced there) — Chinese belongs in string literals and comments, not in
identifiers. The frontend has no toolchain lint for it, so the warning exists
only in the editor, where code review happens.

## What Changes

- Replace the `severityClass` record in
  `frontend/src/views/AssessmentView.vue` with an ASCII-named
  `severityClass(severity)` function that switches on the labels. The Chinese
  labels become `case` string literals — wire values, not identifiers.
- Drop the now-unused `AssessmentResponse` import and key the function on the
  exported `Assessment['severity']` type instead.
- Exhaustiveness is preserved: the switch covers the `Severity` union, so a new
  backend severity fails `vue-tsc` (the same guarantee the `satisfies Record<…>`
  clause gave).

No behavior changes: the rendered markup, CSS classes, and severity colours are
identical.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None — pure refactor with no specified behavior change; `skip_specs: true` is
set.

## Impact

- `frontend/src/views/AssessmentView.vue` — script block and the two
  `severityClass[…]` template lookups only.
- No API, schema, calculation, or documentation changes.
