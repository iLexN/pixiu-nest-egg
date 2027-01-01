---
title: "目標最後更新 is one settings key renewed on every 目標 save, not an app_meta column or a change-detected stamp"
author: ILexN
date: 2027-01-01
branch: main
id: l-f7108548
scope: repo
status: active
src: agent
touches:
  - ".agents/skills/wealth-api/references/glossary.md"
  - GLOSSARY.md
  - backend/src/calc/aia.rs
  - backend/src/calc/deposits.rs
  - backend/src/calc/mpf.rs
  - backend/src/calc/overview.rs
  - backend/src/calc/yearly.rs
  - backend/src/routes/settings.rs
  - backend/src/service/assessment.rs
  - backend/src/service/forecast.rs
---

## Decided
The 目標最後更新 stamp (when the 目標 settings were last saved) is one `app_meta` key, `goals.updated_at`, holding `store::now_timestamp()`. `service::settings::update` overwrites it inside the save's transaction whenever `SettingsPatch::touches_goals()` is true: any of the nine `goals.*` fields is present, `Some(None)` (a clear) included. A patch with no 目標 field leaves it alone. `GET /api/overview` echoes it as `goals_last_saved` beside the `goals` block, and the 總覽 目標 card shows `最後更新 YYYY-MM-DD HH:mm` as `<small class="muted">` inside the title.

## Tried and ruled out
- An `updated_at` column on `app_meta`, meant to let other keys reuse it: the nine 目標 values are separate rows, so the card would have to combine nine per-row stamps; clearing a value deletes its row and loses that stamp; and it needs a migration on a shared table. Rejected in favor of the single key.
- Stamping only when a stored value changes (a before/after comparison, or `meta_put` upserting with `WHERE app_meta.value IS NOT excluded.value`): rejected as complexity with no useful gain, since the goal settings keep whole-section patches. A save that changes nothing still renews the stamp, and the glossary entry says so.
- Reusing `fmtDateTime` on the card: it renders a browser-locale string with seconds, beside a `YYYY-MM-DD` 目標日期 column. `fmtDateTimeMinute` (local time, to the minute) is used instead.
- Carrying the stamp through `calc::OverviewGoals`: it is stored state echoed on read, not a calculation, so it is a field on the overview envelope.

## Watch out
- A database that has not saved 目標 since the stamp exists shows no stamp, and the card then shows nothing, not `—`.
- The 設定 page's 目標 form sends all nine fields on every 儲存, so each save there renews the stamp.
- `trail check` reports a test's `connect_memory()` line as "brings back pool connect key" (the table-rebuild learning). That is a false positive for a test that runs no DDL; say so in the commit message.
- The repo's Vue files do not come out clean under current prettier at any line width. Match the surrounding formatting and avoid reformatting a whole file.
