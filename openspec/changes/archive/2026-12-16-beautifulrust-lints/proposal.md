# Proposal

## Why

The workspace enforces only a handful of lints (`non_ascii_idents`, `unused_qualifications`, `option_if_let_else`, `too_many_arguments = "forbid"`). BeautifulRust publishes a drop-in lint table (`lints/lints.toml` + `lints/clippy.toml`) that turns the rust-best-practices skill's machine-checkable rules into clippy warnings: `all` + `pedantic` at warn, plus targeted lints for panics (`unwrap_used`, `panic_in_result_fn`, `missing_assert_message`), suppression hygiene (`allow_attributes`, `allow_attributes_without_reason`), unsafe documentation, bool-parameter APIs (`fn_params_excessive_bools`, `struct_excessive_bools`), clones (`clone_on_ref_ptr`, `redundant_clone`, `rc_buffer`), idioms (`string_add`, `wildcard_imports`), debug leftovers (`dbg_macro`, `todo`), and lossy casts (`as_conversions`, `cast_possible_truncation`, `cast_sign_loss`). Adopting the application profile (drop the `[lib]`-marked lints) catches real hazards — the ~14 bool-parameter functions are the same readability hazard the params-structs change removed for param count — while leaving the codebase compile-clean under `cargo clippy --all-targets --all-features -- -D warnings`.

## What Changes

- `Cargo.toml`: extend `[workspace.lints.rust]` (`unsafe_op_in_unsafe_fn`, `missing_debug_implementations`, `unreachable_pub`, `rust_2018_idioms` at priority -1) and `[workspace.lints.clippy]` (`all` + `pedantic` at priority -1, then every non-`[lib]` upstream entry). Existing entries and the comment block stay.
- New `clippy.toml` at the repo root, copied verbatim from upstream: `max-fn-params-bools = 0`, `allow-unwrap-in-tests = true`, `allow-print-in-tests = true`; `doc-valid-idents` added only for genuine domain-term false positives.
- `backend/src/**` and `backend/tests/**`: fix every warning until `-D warnings` is clean, per the conventions in `design.md` — one internal `SortOrder { Asc, Desc }` enum for store list functions, small two-variant enums for the other bool params, `Option<Enum>` for `Option<bool>` filters, one `#[expect]`-carrying `i64`/`usize`→`f64` helper in `calc/`, `unwrap()`→`expect("…")` in `test_support.rs`, and narrow `#[expect(lint, reason = "…")]` only where a lint is genuinely wrong for an item.
- `AGENTS.md`: one working rule for the suppression convention (`#[expect]` with a reason on the narrowest item; `#[allow]` with a reason only where `expect` can't work) and where the lint table lives; the Verification clippy line gains `--all-features`.
- `frontend/` regenerated files are byte-identical: no handler signature or `models/` type changes, so the OpenAPI doc is unchanged (`pnpm gen:api` + `git diff` is the check).

## Capabilities

### New Capabilities

_(None — pure refactor; `.openspec.yaml` sets `skip_specs: true`.)_

### Modified Capabilities

_(None — all HTTP contracts, stored data, and calculated values remain unchanged.)_

## Impact

- **Workspace**: `Cargo.toml` lint table extended; new `clippy.toml`.
- **Backend store/service/routes**: `SortOrder` replaces `descending: bool` in store list fns; routes keep the `descending` query param and map it. Bool params elsewhere become small enums beside their function.
- **Backend calc**: one shared `as f64` helper carrying the single `#[expect]` for `as_conversions`/`cast_precision_loss`.
- **Backend tests**: `tests/common/mod.rs` gets `#![allow(dead_code, reason = …)]`; `test_support.rs` unwraps become expects.
- **Frontend / OpenAPI / DB / specs**: No changes.
