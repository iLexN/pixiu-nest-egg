# Tasks

## 1. Shared delta colouring

- [x] 1.1 Add a delta-colouring helper to `frontend/src/format.ts` that takes a tolerance (default 0): uncoloured for `null`/`0`, green below zero, red above the tolerance. Leave `signClass` and `compareClass` untouched. Verify with `cd frontend && pnpm exec vue-tsc --noEmit`.
- [x] 1.2 Confirm the helper reproduces 月結's current output exactly by reading its three branches against `MonthStatView.vue`'s existing `yoyClass` — negative, `0…tolerance`, above tolerance — before any caller moves.

## 2. 年結 cost rows

- [x] 2.1 Give `MetricRow` in `frontend/src/views/YearReviewView.vue` a per-row colour direction, defaulting to today's higher-is-better `signClass`, so the five non-cost rows keep their behaviour. Verify with `pnpm exec vue-tsc --noEmit`.
- [x] 2.2 Mark `支出` as a strict-sign cost row and `生活平均支出` as a cost row with `0.02` tolerance in the `帳目` section list. Verify `pnpm build` and `pnpm exec vue-tsc --noEmit` both pass.

## 3. 月結 uses the shared helper

- [x] 3.1 Delete `yoyClass` from `frontend/src/views/MonthStatView.vue` and call the shared helper at the same `0.02` tolerance on the 生活按年 cell. Verify `pnpm build` and `pnpm exec vue-tsc --noEmit` pass, and that the month table's colours are unchanged on screen for a known negative and a known overspend month.

## 4. Glossary term

- [x] 4.1 Add the 支出型指標 (cost metric) term under a new `## Deltas (按年)` section in `GLOSSARY.md`, stating that a fall is the improvement for 支出 and 生活平均支出. Verify the entry names no class, constant, or file — direction only, per the glossary's no-implementation-details rule.

## 5. Integration verification

- [x] 5.1 Run `cd frontend && pnpm test && pnpm build && pnpm exec vue-tsc --noEmit`, and `cargo test` to confirm the untouched backend still passes.
- [x] 5.2 Restart the running backend so the rebuilt frontend is served, then on http://127.0.0.1:8787 confirm 年結 shows 2026 支出 (−8.602%) green and 生活平均支出 (+2.239%) red, and that 收入 stays red on a negative delta.

## Workflow follow-up

- `openspec archive invert-year-review-spend-yoy-colours`, syncing the delta into `openspec/specs/year-in-review/spec.md` without asking, and stop only if the post-sync verification fails.
- Suggest a one-line commit message for the change.
