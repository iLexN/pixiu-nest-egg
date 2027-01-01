# Tasks

## 1. Backend: record the stamp on every 目標 save

- [x] 1.1 In `backend/src/store/settings.rs`, add the `goals.updated_at` key constant, load it in `Settings::load` as `goals_updated_at`, and add `SettingsPatch::touches_goals()` — true when any of the nine 目標 fields is `Some` (including `Some(None)` for a clear). Verify with an inline store test: a patch carrying only 目標 fields and a patch carrying `goal1_amount: Some(None)` report true; a patch carrying only `salary` reports false.
- [x] 1.2 In `backend/src/service/settings.rs`, write the stamp with `store::now_timestamp()` inside the existing transaction when `touches_goals()` is true, after validation. Verify with route tests in `backend/src/routes/settings.rs`: a 目標 patch records a stamp; an identical repeated patch moves it forward; a `null` clear records it; a `salary`-only patch leaves an existing stamp unchanged; an invalid 目標 patch (`goal3_years` `0`) leaves it unchanged.

## 2. Backend: return the stamp on the overview

- [x] 2.1 Add `goals_last_saved: Option<String>` to `OverviewResponse` in `backend/src/service/overview.rs` and fill it from the loaded settings in `build_with_ctx`. Verify with an inline test: with `goals.updated_at` stored, the response carries the same string and the `goals` figures equal those of a response without the stamp; with no stamp stored, the field is `None`.
- [x] 2.2 Run `cargo test`, `cargo clippy --all-targets --all-features -- -D warnings`, and `cargo fmt --check`; verify all pass and `openapi_documents_every_api_operation` passes unchanged, since no endpoint is added or removed.

## 3. Frontend: show the stamp on the 目標 card

- [x] 3.1 Run `cd frontend && pnpm gen:api` and verify the `OverviewResponse` schema in `src/api-types.ts` carries `goals_last_saved`.
- [x] 3.2 Add a fixed-format helper to `frontend/src/format.ts` that renders a timestamp as `YYYY-MM-DD HH:mm` in local time and returns an empty string for an absent value. Verify `pnpm test` and `pnpm exec vue-tsc --noEmit` pass and the helper's output matches the format for a stored stamp such as `2026-12-23T14:05:12+08:00`.
- [x] 3.3 In `frontend/src/views/OverviewView.vue`, render `<small class="muted">最後更新 …</small>` inside the 目標 card's `<h3>`, only while `goals_last_saved` is present. Verify `pnpm build` passes and, on a scratch database with `WEALTH_DB` and a spare `WEALTH_ADDR`, saving the 目標 section makes the card title show `最後更新 YYYY-MM-DD HH:mm` and a database without a stamp shows the bare title.
- [x] 3.4 Restart the running backend so `http://127.0.0.1:8787` reflects the change and verify `GET /api/overview` there answers with a `goals_last_saved` key, without saving anything to `data/wealth.db`.

## 4. Docs and glossary

- [x] 4.1 Add **目標最後更新 (goals last saved)** to `GLOSSARY.md` under Overview & planning — the moment the 目標 settings were last saved, renewed by every 目標 save whether or not a value changed, absent until the first save — and add the same definition to `.agents/skills/wealth-api/references/glossary.md`. Verify both files carry the term with the same wording and the entry contains no implementation detail.
- [x] 4.2 Document the new key and field: add `goals.updated_at` to the `app_meta` key list in `docs/database.md` and describe `goals_last_saved` and the card's title text in `docs/overview.md`; check `docs/DATA_FLOW.md` for a row that should mention the stamp. Verify a search for `goals.updated_at` finds both docs.

## 5. Wrap-up

- [x] 5.1 Run the full verification set (`cargo test`, clippy, `cargo fmt --check`, `pnpm test`, `pnpm build`, `pnpm exec vue-tsc --noEmit`) and verify everything is green.
- [x] 5.2 Run `trail check` and save a learning recording the decisions: one settings key instead of an `app_meta` column (the nine values are separate rows), and no before/after comparison on save. Verify the learning file exists under `.trail/learnings/`.

## Workflow follow-up

- Archive the change and sync the delta specs into `openspec/specs/overview/spec.md`.
- Suggest a one-line commit message.
