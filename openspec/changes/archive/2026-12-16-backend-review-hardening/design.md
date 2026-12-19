# Design

## Context

A Rust review of the backend (clippy clean, 483 tests passing) found two reachable-panic bugs and several contract/hardening gaps. The full inventory is in `proposal.md`; this design records the decisions that have alternatives.

## Decisions

### D1: Reject receipt-amount edits rather than implement reverse-and-re-credit

When a received coupon/dividend's `received_amount` would change from one non-NULL value to a different one, reject with `Validation` naming `received_amount` — the user clears the receipt and re-receives. Chosen by the owner over implementing atomic reverse + re-credit + candidate refresh. Rationale: the correction path already exists (clear → re-receive), the edit is rare, and reverse-and-re-credit duplicates the transition logic for a case the UI never intentionally produces. Comparison is exact (`!=` on the stored `f64` with a narrow `#[expect(clippy::float_cmp)]`): validation already rejects non-finite input, and a bit-identical resubmission is a legitimate no-op that must stay legal (the spec requires received rows to remain editable). The check runs after validation, before the transaction opens, so nothing — row, credit, month item — changes on rejection.

### D2: `recorded_on` becomes `NaiveDate` end-to-end, not fallible re-parsing

`MpfHistoryRow.recorded_on` changes from `String` to `chrono::NaiveDate`. `store::mpf::row_to_history` validates once via `store::stored_date` (corrupt → `StoreError::Corrupt` → 409), and downstream consumers (`facts_of`, the overview years list) use the typed date with no parsing at all — the silent `.unwrap_or(created_on)` / `.ok()` fallbacks disappear by construction. Chosen over making `facts_of` fallible because the type then carries the invariant instead of re-proving it per consumer. Wire format is unchanged (`NaiveDate` serializes as `YYYY-MM-DD`); utoipa emits `format: date` with its `chrono` feature, and the generated frontend type stays `string`. Requires chrono's `serde` feature and utoipa 6's `chrono` feature. This is the only model typed this way — a deliberate, review-driven exception, not a precedent for the other date-string models.

### D3: Yearly upserts return the row via SQLite `RETURNING`

`upsert_snapshot` / `upsert_frozen` append `RETURNING invested, cost, market_value, sold_pl, updated_at` and hand back the mapped `models::YearSnapshot` (adding `market`/`year` from the arguments). The service's upsert-then-reload and its `expect("just upserted")` disappear — the row can no longer vanish between two pool operations. SQLite `RETURNING` (3.35+) is available in sqlx's bundled SQLite. `upsert_hk_sold_pl` is untouched: its callers don't read the row back.

### D4: MPF year overflow — widen, don't validate

`load_history_year` computes the upper bound as `i64::from(year) + 1`. Any `i32` year returns its rows or an empty list; nothing is rejected. Chosen over a plausibility range (yearly's `2000..=2100`) because the spec promises rows-or-empty for integer years and a range would be a new arbitrary rejection.

### D5: Error shape — always emit `fields`, don't carve out an exporter exception

Removing `#[serde(skip_serializing_if = "Vec::is_empty")]` makes the runtime match what `strict_required` already tells the codegen. Chosen over teaching `export_openapi` an `ErrorBody` exception because the always-present key is friendlier to clients and costs two bytes.

### D6: Writable candidate keys as a service-local enum

`WriteCandidateKey` (DepStart, DepEnd, BondEnd, Coupon, Div, Ibkr) lives in `service/months/candidates.rs` with a conversion to the wide `calc::CandidateKey` for `retire_candidate`. `record`/`unrecord` take it, so the read-only keys (`Trade`, `AiaPay`, `PoolInput`) become unrepresentable on the write path and both `unreachable!` arms are deleted. The wide key stays in `calc` for the read/suggestion side; splitting that type is out of scope.

### D7: SQL composition — `static_sql` helper for static fragments, `QueryBuilder` for dynamic

`store/mod.rs` gains:

```rust
pub(crate) fn static_sql(parts: &[&'static str]) -> sqlx::AssertSqlSafe<String>
```

Only `'static` fragments compile, so user-controlled text cannot enter a concatenation by construction — the manual-invariant problem the review flagged. Branch-selected complete statements (the common case: `format!("{CONST} WHERE …")`) become `static_sql(&[CONST, " WHERE …"])`. Genuinely dynamic assembly (optional filter conjunctions in `dividends::list`, `deposits::list`, `family::list`, `trades::list`, `aia::list_events`, `ibkr::transfers_in_range`, range queries) moves to `sqlx::QueryBuilder<sqlx::Sqlite>` with `push_bind` per value. Goal: zero `AssertSqlSafe` outside tests; SQL text, bind order, and results unchanged.

## Goals / Non-Goals

**Goals:** every review finding fixed; zero behavior drift except the four spec'd changes; full suite green.

**Non-Goals:** no endpoints added/removed; no migration; no rounding/money-representation changes; the duplicate `calc`/`models` `YearSnapshot` types stay (different layers, not a review finding); the remaining pedantic-clippy doc lints (`missing_errors_doc` etc.) stay allowed as the workspace already decided.
