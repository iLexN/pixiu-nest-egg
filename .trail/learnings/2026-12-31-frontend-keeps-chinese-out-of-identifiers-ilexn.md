---
title: Frontend keeps Chinese out of identifiers too — severity lookup uses a switch
author: ILexN
date: 2026-12-31
branch: main
touches:
  - frontend/src/views/AssessmentView.vue
  - openspec/changes/archive/2026-12-31-ascii-assessment-severity-keys/.openspec.yaml
  - openspec/changes/archive/2026-12-31-ascii-assessment-severity-keys/proposal.md
  - openspec/changes/archive/2026-12-31-ascii-assessment-severity-keys/tasks.md
---

## Decided
The "non-ASCII identifier" rule is not Rust-only: in the frontend, Chinese domain labels
stay in string literals/comments, never in property names or variable names. AssessmentView
used `{ 需行動: 'needs-action', ... }` as a severity→CSS-class record; it is now
`severityClass(severity)` with `case '需行動':` string literals, so the editor's
Non-ASCII-characters inspection is quiet and the label stays greppable as a wire value.

## Tried and ruled out
Quoting the object keys ("需行動": …) — leaves the labels in key position and keeps the
warning class alive in spirit; no frontend lint enforces this, so the convention is the
only guard. A Map/fromEntries lookup loses the compile-time check the record had.

## Watch out
Exhaustiveness now comes from the switch over `Assessment['severity']`; a new backend
Severity variant fails `vue-tsc` with TS2366 (verified with a scratch file). Keep the
switch defaultless — adding `default:` silently drops that guard.
