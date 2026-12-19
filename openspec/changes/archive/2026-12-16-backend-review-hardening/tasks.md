# Tasks

## 1. MPF history fixes

- [x] 1.1 `store/mpf.rs::load_history_year`: widen the upper bound with `i64::from(year) + 1`; regression test that `i32::MAX` returns empty without panic.
- [x] 1.2 Dependencies: chrono `serde` feature, utoipa `chrono` feature. `models/mpf.rs`: `MpfHistoryRow.recorded_on: NaiveDate`.
- [x] 1.3 `store/mpf.rs::row_to_history`: validate via `stored_date("recorded_on", …)`; `facts_of` uses the typed date (delete `.unwrap_or` fallback); `service/mpf.rs` overview years use `row.recorded_on.year()` (delete `.ok()` filter). Update tests; add corrupt-`recorded_on` → `Corrupt` tests for load and overview.

## 2. Yearly snapshot race

- [x] 2.1 `store/yearly.rs`: `RETURNING` in `upsert_snapshot`/`upsert_frozen`, return mapped `models::YearSnapshot`.
- [x] 2.2 `service/yearly.rs`: use the returned rows; delete reload + `expect("just upserted")`; tests assert returned values.

## 3. Error shape

- [x] 3.1 `error.rs`: drop `skip_serializing_if` on `ErrorBody.fields`; serialization test for the empty array.

## 4. Receipt-edit rejection

- [x] 4.1 `service/bonds.rs::update_coupon` + `service/dividends.rs::update`: reject changed non-NULL → non-NULL `received_amount` before the transaction.
- [x] 4.2 Tests: rejection leaves row/credit/item untouched (coupon, HK dividend, US gross path); same-amount no-op and unrelated-field edits still pass; integration 400 in `tests/receives.rs`.

## 5. Internal hardening

- [x] 5.1 `patch.rs`: delete `merge`/`merge_opt`; `merge_num`/`merge_text` become `pub(crate)`.
- [x] 5.2 `service/months/candidates.rs`: `WriteCandidateKey`; `record`/`unrecord` take it; update the 13 call sites; delete both `unreachable!` arms.
- [x] 5.3 `store/mod.rs`: add `static_sql`; migrate static SQL composition across `store/*.rs`; dynamic queries to `QueryBuilder`; zero production `AssertSqlSafe` remains.

## 6. Verification and rollout

- [x] 6.1 `cargo test`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo fmt --check`.
- [x] 6.2 `cd frontend && pnpm gen:api && pnpm build && pnpm exec vue-tsc --noEmit`.
- [x] 6.3 Restart the detached backend on `http://127.0.0.1:8787` and confirm the API answers.

## Workflow follow-up

- Archive the change with `openspec-archive-change` once implementation and verification pass.
