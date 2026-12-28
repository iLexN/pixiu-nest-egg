# Design

## Context

See proposal.md — Why. `parse.ts` has `numOrNull` and `strOrNull` (used by the
migrated forms); ~26 sites in views/components still use `.trim() || null`.

## Goals / Non-Goals

**Goals:**
- `parse.ts` is the single owner of the "blank → null" string rule.

**Non-Goals:**
- The validated numeric parsers stay local — they own domain validation
  (non-negative, required, blank-vs-non-finite error cases), not the
  `numOrNull` rule. Consolidating them would widen `numOrNull`'s interface to
  fit one caller each — the ADR-0011 mistake.
- `.trim()` without `|| null` (required fields) stays `.trim()`.

## Decisions

- **`strOrNull` is a drop-in.** `strOrNull(x)` is `String(x ?? '').trim()`,
  returning `null` when blank — identical to `x.trim() || null` for the string
  draft fields in scope. No behavior change.
- **`=== ''` checks stay.** Those are validation branches (they throw or
  short-circuit), not nullable-field conversion.

## Risks / Trade-offs

- `.trim() || null` is idiomatic and terse; `strOrNull` is marginally more
  verbose. → The win is one rule in one place, and consistency with the
  already-migrated forms; the build/`vue-tsc` catch any missed site.
