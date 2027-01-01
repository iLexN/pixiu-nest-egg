# Proposal

## Why

The 總覽 目標 card derives its figures from hand-entered settings (目標金額, 目標日期 and the 3rd/Final constants), but nothing tells the user when those settings were last saved, so they cannot judge how current the goal figures are. The app keeps no such record today: each goal setting is a plain key/value entry with no time attached.

## What Changes

- Record a **目標最後更新** stamp — the moment the 目標 settings were last saved — as one new settings entry.
- Every settings save that carries a 目標 field overwrites the stamp with the save time, including a save that changes no value. A save that only touches other settings (such as 薪金) leaves it untouched.
- `GET /api/overview` returns the stamp; it is absent until the first 目標 save after this change.
- The 總覽 目標 card shows `最後更新 YYYY-MM-DD HH:mm` (local time, to the minute) as small muted text after the card title, in the same style as the IBKR card's account number. Nothing is shown while the stamp is absent.
- Add 目標最後更新 to the glossary and keep the agent-facing glossary copy and the database/overview docs in step.
- Not included: the 設定 page does not show the stamp, `GET /api/settings` is unchanged, and there is no schema migration.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `overview`: the goal settings gain a last-saved stamp written on every 目標 save; `GET /api/overview` returns it; the 目標 card shows it beside its title.

## Impact

- Backend: `backend/src/store/settings.rs` (the new key, reading it, and recognizing a save that carries 目標 fields), `backend/src/service/settings.rs` (writing the stamp inside the save's transaction), `backend/src/service/overview.rs` (a `goals_last_saved` field on the response), plus their inline tests.
- Frontend: `frontend/src/api-types.ts` regenerated with `pnpm gen:api`, the 目標 card header in `frontend/src/views/OverviewView.vue`, and a fixed-format date-time helper in `frontend/src/format.ts`.
- Docs: `GLOSSARY.md`, `.agents/skills/wealth-api/references/glossary.md`, `docs/database.md`, `docs/overview.md`.
- No new endpoint, so the pinned OpenAPI operation list is unchanged.
