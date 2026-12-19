# Tasks

## 1. Lint config

- [x] 1.1 `Cargo.toml`: extend `[workspace.lints.rust]` (`unsafe_op_in_unsafe_fn`, `missing_debug_implementations`, `unreachable_pub`, `rust_2018_idioms` at priority -1) and `[workspace.lints.clippy]` (`all` + `pedantic` at priority -1, then every non-`[lib]` upstream entry, keeping upstream comments, existing entries, and the existing comment block).
- [x] 1.2 New `clippy.toml` at repo root copied verbatim from upstream (`max-fn-params-bools = 0`, `allow-unwrap-in-tests`, `allow-print-in-tests`); add `doc-valid-idents` only for genuine domain-term false positives.

## 2. Mechanical fixes

- [x] 2.1 `cargo clippy --fix --all-targets --allow-dirty` until it stops applying (unreadable_literal, cast_lossless, bool→i64 via `i64::from`, map_unwrap_or, explicit_iter_loop, semicolon_if_nothing_returned, unreachable_pub, …), then `cargo fmt`.

## 3. Bool params → enums

- [x] 3.1 Add internal `SortOrder { Asc, Desc }` in `store/mod.rs`; replace `descending: bool` in `store::{bonds,deposits,dividends,family,ibkr,months,trades}` list fns; routes keep the `descending` query param and map it.
- [x] 3.2 Small two-variant enums beside their function for the remaining bool params: `service/cash_movement.rs` `bank_in`, `service/cash_accounts.rs` `is_default_receipt`, `service/months/write.rs`, `calc/aia.rs`, `calc/deposits.rs`, `test_support::seed_bank`; `Option<bool>` filters (e.g. bonds `matured`) → `Option<Enum>`.

## 4. Remaining warnings

- [x] 4.1 `calc/`: one `i64`/`usize`→`f64` helper with a single `#[expect(clippy::as_conversions, clippy::cast_precision_loss, reason = "...")]`; `From`/`TryFrom` elsewhere.
- [x] 4.2 `test_support.rs`: `unwrap()` → `expect("<what failed>")`.
- [x] 4.3 `tests/common/mod.rs`: `#![allow(dead_code, reason = "each tests/ binary uses a different subset")]`.
- [x] 4.4 `missing_debug_implementations` → `#[derive(Debug)]`; `wildcard_imports` → explicit imports; `doc_markdown` → backticked identifiers.
- [x] 4.5 `float_cmp` → tolerance comparisons (`#[expect]` on test fns that pin exact spreadsheet values); `too_many_lines` → split or `#[expect]`; fix remaining stragglers; narrow `#[expect(lint, reason)]` only where the lint is wrong for the item.

## 5. Docs

- [x] 5.1 `AGENTS.md` working rules: silence lints with `#[expect(lint, reason = "...")]` on the narrowest item; `#[allow(lint, reason = "...")]` only where expect can't work (e.g. per-binary dead_code); lint table lives in `Cargo.toml` `[workspace.lints]` + `clippy.toml`. Update the Verification clippy line to `cargo clippy --all-targets --all-features -- -D warnings`.

## 6. Verification

- [x] 6.1 `cargo clippy --all-targets --all-features -- -D warnings` clean, `cargo test` passes, `cargo fmt --check` clean; `cd frontend && pnpm gen:api && git diff --exit-code src/api-types.ts src/api-paths.ts` confirms no OpenAPI change.

## Workflow follow-up

- Archive the change with `openspec-archive-change` once implementation and verification pass.
