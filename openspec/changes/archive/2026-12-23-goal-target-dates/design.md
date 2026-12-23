# Design

## Context

See proposal.md for motivation and the delta specs for the behavior contract. Goal settings already live in `app_meta` and flow through `store::settings` → `service::settings`; overview goal figures are pure calculations in `calc::overview`, composed into the page read model by `service::overview`. The frontend renders the read model and does not own financial derivations.

## Goals / Non-Goals

**Goals:**

- Add the four dates with the smallest additive change to the existing settings and overview pipelines.
- Keep date comparison authoritative in the backend calculation module.
- Preserve a recovery path for manually corrupted stored dates.
- Reuse the existing date input, red/negative style, and generated API type flow.

**Non-Goals:**

- No database migration, endpoint addition, dependency, export change, or goal-calculation change.
- No historical lateness tracking after a goal is reached.
- No redesign of the goals table or the existing Money Master date validation.

## Decisions

- **Store target dates as new `app_meta` keys.** The values are scalar user settings, exactly like the existing goal amounts/constants. The four parallel fields and the whole-section form PATCH follow the established settings contract. Alternatives: nested goal-date objects or per-field dirty tracking — rejected as inconsistent with the existing API/forms, with no useful concurrency win for this local single-user app. Alternative storage: a goal-settings table — rejected as unnecessary schema and migration work for four optional values.
- **Keep settings storage as strings, with canonical input validation.** Date patches must parse as calendar dates and round-trip to the same `YYYY-MM-DD` string, so non-zero-padded forms are rejected even though chrono's parser is lenient. Past dates remain valid. Alternative: accepting any chrono-parseable date — rejected because the API/user-facing format is `YYYY-MM-DD`. The same shared canonical check now applies to existing date validation as well, so `YYYY-MM-DD` has one meaning across the backend; this is a validation tightening only, not a Money Master redesign.
- **Parse stored target dates at the overview point of use.** `service::overview` converts the stored strings to `NaiveDate` through the stored-date corruption path before constructing `OverviewGoalsInput`; because stored dates are canonical `YYYY-MM-DD`, a non-zero-padded manual edit is corruption rather than a value to normalize. Alternative: typing `Settings::load` itself as dates — rejected because then `GET /api/settings` would also fail on a manually corrupted value, making the settings page unable to show and correct it. Settings remain raw/recoverable; the overview surfaces corruption as 409.
- **Calculate `eta_after_target` inside `calc::overview`.** The calculation keeps the ETA as a `NaiveDate` just long enough to compare it with the target date, then serializes both dates as response strings. A small shared internal helper returns a named ETA/flag struct for milestone and formula rows. Alternative: frontend string comparison — rejected because the backend is the source of truth for financial/display derivation and the rule must be identical across all four rows.
- **Keep the target date independent of derivation.** Each row echoes its stored date even when amount, rate, pace, or forecast inputs are missing. Alternative: hiding the date with other missing figures — rejected because the date is itself stored user data, not a derived figure.
- **Render red with accessible meaning but no extra visible label.** The existing global `negative` class supplies the red styling; a `.visually-hidden` `（遲於目標日期）` span inside late cells exposes the meaning to screen readers. Alternative: a visible `遲於目標` label — rejected as cluttered duplication beside two visible date columns.
- **Use a conditional settings summary line.** The 目標 section adds a second muted target-date summary only when at least one date is set. Alternative: always extending the existing line with four mostly-empty values — rejected as noisy.
- **Fix only the two stale captions touched by this work.** The 目標 and Money Master captions point to the dedicated 設定 page. No broader copy audit.

## Risks / Trade-offs

- Corrupt manually edited stored dates make the whole overview read fail with 409 → this is deliberate corruption surfacing; settings still read raw values so the user can correct them.
- The extra column can crowd narrow layouts → the goals card already spans wide grid space and permits horizontal overflow; no layout rewrite.
- Once a goal is reached, lateness disappears because no ETA remains → accepted; the app does not know the actual crossing date and should not invent one.
- Comparing rounded ETA dates means a one-day rounding difference can flip the flag → accepted because the displayed ETA itself is the rounded date being compared.

## Migration Plan

No migration or deployment step is needed. New `app_meta` keys are created only when the user saves them; absent keys read as `null`. Rollback is reverting the code change; any stored unknown keys are harmless extra metadata.
