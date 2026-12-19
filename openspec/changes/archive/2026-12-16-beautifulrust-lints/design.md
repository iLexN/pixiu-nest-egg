# Design

## Context

See `proposal.md`. BeautifulRust's `lints/lints.toml` is a drop-in `[lints]` table that encodes the rust-best-practices skill's machine-checkable rules; its companion `clippy.toml` sets thresholds (`max-fn-params-bools = 0`) and test exemptions (`allow-unwrap-in-tests`, `allow-print-in-tests`). Everything is warn-level; strictness comes from `cargo clippy --all-targets --all-features -- -D warnings` in verification, matching the existing `-D warnings` convention — no `#![deny]` in source.

Measured warning counts with the proposed config (unique sites, lib/test duplicates removed): `unreadable_literal` ~284, `doc_markdown` ~150, `unreachable_pub` ~110 (almost all `tests/common/mod.rs`), `as_conversions` ~33, `unwrap_used` 23 (all in `test_support.rs`, which is always compiled so the test exemption doesn't apply), `fn_params_excessive_bools` 14, `missing_debug_implementations` ~14, `cast_precision_loss` ~16, `map_unwrap_or` ~15, `wildcard_imports` 12 (`use super::*` in `calc/`), `float_cmp` ~11, `too_many_lines` ~5, plus pedantic stragglers (`cast_lossless`, `needless_pass_by_value`, `implicit_hasher`, `assert_is_empty`, `items_after_statements`) and one `allow_attributes_without_reason` (the `#![allow(dead_code)]` in `tests/common/mod.rs`).

## Goals / Non-Goals

**Goals:**

- `cargo clippy --all-targets --all-features -- -D warnings` clean.
- Zero behavior drift: same SQL, same stored values, same API surface. The OpenAPI doc and generated `frontend/src/api-types.ts`/`api-paths.ts` are byte-identical.
- Every suppression is `#[expect(lint, reason = "...")]` on the narrowest item; `#[allow]` only where `expect` can't work (per-binary `dead_code`), never bare.

**Non-Goals:**

- No library-profile lints (see Decision 1).
- No `rust-version` bump: the suppression lints need MSRV ≥ 1.81 and the toolchain is newer; leaving it unset also keeps newer-API suggestions active.
- Frontend, specs, migrations — untouched.

## Decisions

### 1. Application profile: drop the `[lib]`-marked lints

Upstream marks six lints `[lib]`: `missing_docs`, `missing_panics_doc`, `missing_errors_doc`, `exhaustive_enums`, `print_stdout`, `print_stderr`. This is a local application, not a published library — `missing_docs`/`missing_*_doc` would produce ~1,600 doc-comment warnings on items with no external readers, `exhaustive_enums` is already quiet in binaries, and the app's `print` sites are intentional CLI/test output. All six are excluded; the rest of the table is adopted verbatim.

### 2. `unreadable_literal` via digit separators, no allow

User decision: fix by adding digit separators (`1_234_567.89`) — `cargo clippy --fix` applies them mechanically.

### 3. `max-fn-params-bools = 0` kept, bool params become enums

Upstream's threshold flags *any* bool parameter. Kept as-is, with refactors rather than allows:

- **One shared internal `SortOrder { Asc, Desc }`** in `store/mod.rs` (store list fns take it; it is not in `models/`, so OpenAPI is unchanged) replaces `descending: bool` in the `bonds`, `deposits`, `dividends`, `family`, `ibkr`, `months`, and `trades` list functions. Routes keep the `descending` query param and map it to `SortOrder` at the route boundary.
- **Other bool params** get small two-variant enums declared beside their function: `service/cash_movement.rs` `bank_in`, `service/cash_accounts.rs` `is_default_receipt`, `service/months/write.rs`, `calc/aia.rs`, `calc/deposits.rs`, `test_support::seed_bank`.
- **`Option<bool>` filters** (e.g. bonds `matured`) become `Option<Enum>`.

### 4. One `#[expect]` for numeric casts, in one helper

`as_conversions`/`cast_precision_loss` fire on `i64`/`usize` → `f64`. `From`/`TryFrom` are used where they exist; the remaining sites funnel through one tiny helper in `calc/` carrying a single `#[expect(clippy::as_conversions, clippy::cast_precision_loss, reason = "...")]`. `bool` → `i64` goes through `i64::from`. No scattered expects.

### 5. Remaining categories

- `test_support.rs`: `unwrap()` → `expect("<what failed>")` (`expect_used` is allowed upstream; `allow-unwrap-in-tests` doesn't cover this always-compiled file).
- `tests/common/mod.rs`: `#![allow(dead_code, reason = "each tests/ binary uses a different subset")]` — `#[expect]` would break the binaries that do use a given helper.
- `missing_debug_implementations`: `#[derive(Debug)]`.
- `wildcard_imports`: explicit imports.
- `doc_markdown`: backtick code identifiers; `doc-valid-idents = ["..", ...]` only for genuine domain-term false positives.
- `float_cmp`: tolerance comparisons; `#[expect(clippy::float_cmp, reason = "...")]` on test fns that pin exact spreadsheet values.
- `too_many_lines`: split where it reads naturally, else `#[expect(..., reason)]`.
- Stragglers: fix; `#[expect(lint, reason)]` only where the lint is wrong for the item (e.g. `needless_pass_by_value` on axum extractors).
- `too_many_arguments` stays `forbid` — no function may exceed 7 params; a params struct is used if an enum refactor would push one over.

## Risks / Trade-offs

- The diff is large but mostly mechanical (`clippy --fix` + `cargo fmt`). The `SortOrder` refactor touches store/service/route signatures and needs careful review.
- New pedantic lints arrive with toolchain upgrades; acceptable because `-D warnings` lives in the verification command, not in source.
