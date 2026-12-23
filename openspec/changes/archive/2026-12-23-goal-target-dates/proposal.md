# Proposal

## Why

The 總覽 目標 card already calculates when each goal is projected to be reached, but it has nowhere to record the user's own deadline for each goal. Without the fixed target date beside the forecast, the card cannot show whether the current pace is early or late.

## What Changes

- Add four optional **目標日期** settings, one each for the 1st, 2nd, 3rd, and Final goal rows, editable in 設定 → 目標 through the shared date input.
- Store the dates as new `app_meta` keys; blank/`null` clears a date, an absent PATCH field leaves it untouched, and past dates are allowed.
- Tighten backend date handling to one canonical `YYYY-MM-DD` rule: request validation rejects non-zero-padded dates, and manually corrupted non-canonical stored dates surface as corruption instead of being normalized. This aligns implementation with the existing date-format specs; no date capability's intended behavior changes.
- Return each stored date on the corresponding overview goal row as `target_date`, independently of whether the row's amount or derived figures are available.
- Rename the card's calculated date column to **預測日期** and add a separate **目標日期** column.
- Add backend-computed `eta_after_target` to every goal row: true only when both dates exist and 預測日期 is strictly after 目標日期.
- Render a late 預測日期 in the existing red/negative style, with a screen-reader-only late-deadline note and no extra visible label.
- Update stale overview captions so they point to the dedicated 設定 page.
- Update domain documentation and the API glossary cache for the distinction between **預測日期** (goal ETA) and the separate **預測** cash-flow grid.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `overview`: the goals block and 目標 card gain stored target dates, forecast/target date display rules, and the late-highlight comparison.
- `app-settings`: the 目標 settings section gains the four optional target-date inputs and their clearing/validation semantics.

## Impact

- Backend settings models/store/service validation and tests.
- Shared backend date validation/parsing and its tests across the existing date-carrying write paths.
- Backend overview calculation and service composition, with additive response fields on goal rows.
- Frontend settings form and summary, overview 目標 card rendering, and generated API types.
- `GLOSSARY.md`, `.agents/skills/wealth-api/references/glossary.md`, `docs/overview.md`, and `docs/database.md`.
- No database migration, endpoint addition/removal, dependency, or analysis-export change.
