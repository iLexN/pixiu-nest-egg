---
title: "Clippy runs BeautifulRust's lint table in the application profile, with bool params replaced by enums"
author: ILexN
date: 2026-12-16
branch: main
id: l-c885c0a0
scope: repo
status: active
src: agent
touches:
  - AGENTS.md
  - Cargo.toml
  - backend/src/bin/export_openapi.rs
  - backend/src/calc/aia.rs
  - backend/src/calc/bonds.rs
  - backend/src/calc/candidates.rs
  - backend/src/calc/deposits.rs
  - backend/src/calc/dividends.rs
  - backend/src/calc/forecast.rs
  - backend/src/calc/mod.rs
---

## Decided
Adopted BeautifulRust's lints/lints.toml + clippy.toml (https://github.com/morganlinton/BeautifulRust) into the workspace lint table, using the application profile: the [lib]-marked lints (missing_docs, missing_errors_doc, missing_panics_doc, exhaustive_enums, print_stdout, print_stderr) are dropped. This is a local app with no external API readers, and keeping them would have meant ~1,600 doc-comment warnings with nobody to read the docs. missing_*_doc and exhaustive_enums are set to "allow" explicitly, because pedantic (enabled as a group) would otherwise turn them back on.
max-fn-params-bools = 0 is kept: bool params became two-variant enums (store::SortOrder, store::ReceivedFilter, ibkr::TransferScope, months::LivingExclusion, cash_movement::BankIn, ...). Each has a From<bool> adapter used only at the route/request boundary. unreadable_literal is fixed with digit separators instead of being allowed (user's choice).

## Tried and ruled out
- Allowing unreadable_literal so spreadsheet values copy-paste cleanly: rejected; separators don't change values.
- Relaxing max-fn-params-bools to the default 3: rejected in favour of enums.

## Watch out
- Suppress with #[expect(lint, reason = "...")] on the narrowest item. The only #[allow] is tests/common/mod.rs dead_code, because each tests/ binary uses a different subset and #[expect] would fail.
- test_support.rs is always compiled (not cfg(test)), so allow-unwrap-in-tests doesn't cover it: use expect("...").
- i64/usize -> f64 goes through calc::ToF64 (the single as_conversions expect). Don't scatter `as` casts.
- Doc-comment edits flow into OpenAPI descriptions, so rerun pnpm gen:api after doc_markdown fixes on models/handlers.

In the code: Cargo.toml [workspace.lints], clippy.toml, backend/src/calc/mod.rs ToF64, backend/src/store/mod.rs SortOrder/ReceivedFilter, openspec/changes/beautifulrust-lints/.
