# Design

## Context

See proposal.md for the motivation.

- Goal settings are nine `app_meta` key/value entries under the `goals.` prefix: two amounts, four target dates, three constants. `app_meta` has only `key` and `value` columns; nothing records when a value was saved.
- `store::settings::SettingsPatch::apply` writes the keys; `service::settings::update` validates the request and applies the patch inside one transaction.
- The 設定 page's 目標 form sends all nine fields on every save.
- `GET /api/overview` is assembled by `service::overview::build_with_ctx`, which already loads the stored settings to feed the derived `goals` block. The `goals` block itself is a `calc/` projection.
- Audit timestamps elsewhere are written by `store::now_timestamp()` — local RFC 3339 with a numeric offset.
- The IBKR card puts small muted text inside its `<h3>` (`<h3>IBKR <small class="muted">…</small></h3>`).

## Goals / Non-Goals

**Goals:**

- Record one 目標最後更新 stamp and show it on the 總覽 目標 card.
- Keep the write path, the read path and the display as small as possible.

**Non-Goals:**

- A schema change or a general timestamp column on `app_meta`.
- Per-goal stamps, a change-detecting save, or a history of past saves.
- Showing the stamp anywhere except the 總覽 目標 card.

## Decisions

### 1. One settings entry holds the stamp

Add `goals.updated_at` to `store::settings` next to the other goal keys; its value is the `store::now_timestamp()` string. It is read in `Settings::load` alongside the other keys and written with `meta_put`, like every other setting.

Alternatives considered:

- **An `updated_at` column on `app_meta`.** Rejected: the nine 目標 values are separate rows, so the card would have to combine nine per-row stamps, and clearing a value deletes its row and loses that row's stamp. It would also need a migration on a shared table with no other consumer today.
- **A stamp per goal row.** Rejected: four stamps answer a question nobody asked, and the 目標 form saves all rows at once.

### 2. Every 目標 save renews the stamp, with no before/after comparison

`SettingsPatch` gains a check for whether the patch carries any of the nine 目標 fields (`Some(_)`, including `Some(None)` for a clear). `service::settings::update` writes the stamp inside the existing transaction when that check is true, after validation has passed, so a rejected request records nothing and the stamp and the values always land together.

Alternative considered: compare the stored values with the request and stamp only on a real change. Rejected to keep it simple: the form sends the whole section on every save, so the comparison would be extra code whose only gain is skipping no-change saves. A no-change save renewing the stamp is accepted.

### 3. The stamp is a field on the overview response, not part of the `goals` block

`OverviewResponse` gains `goals_last_saved: Option<String>`, filled by `service::overview::build_with_ctx` from the loaded settings. It is stored state echoed on read, not a calculation, so it does not go through `calc::OverviewGoals` or its input struct. This keeps `calc/` free of storage concerns and follows the Page read model rule that the envelope is built by `service/`.

`GET /api/settings` is unchanged: the 設定 page does not show the stamp.

### 4. Display

- `frontend/src/views/OverviewView.vue`: `<h3>目標 <small class="muted">最後更新 …</small></h3>`, rendered only while `goals_last_saved` is present.
- `frontend/src/format.ts`: a fixed-format helper that renders a timestamp as `YYYY-MM-DD HH:mm` in local time. `fmtDateTime` is not reused because it produces a browser-locale string with seconds (for example `23/12/2026, 14:05:00`), which clashes with the card's `YYYY-MM-DD` 目標日期 column.
- `api-types.ts` is regenerated with `pnpm gen:api`; nothing in it is hand-edited.

### Naming

The settings key keeps the `goals.updated_at` name agreed for the stamp; the glossary term and the response field use "last saved" (目標最後更新, `goals_last_saved`).

## Risks / Trade-offs

- [Existing databases have no stamp until their next 目標 save] → the card shows no text in that state; the spec defines it, and no past save time is fabricated.
- [A no-change save renews the stamp] → accepted in decision 2; the glossary entry states it so nobody reads the stamp as "last change".
- [The stamp is stored with the saving machine's offset and shown in the browser's time zone] → the numeric offset makes parsing unambiguous, and in this single-user local app both are the same machine.

## Migration Plan

No schema migration. The entry appears on the first 目標 save after the change ships. Rolling back means dropping the entry; the frontend already tolerates its absence.
