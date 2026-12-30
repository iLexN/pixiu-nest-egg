---
title: "A stale over-new lock entry blocks pnpm adds, and cargo can't pin the wasm-bindgen family"
author: ILexN
date: 2026-12-30
branch: main
touches:
  - Cargo.lock
  - backend/Cargo.toml
  - frontend/package.json
  - frontend/pnpm-lock.yaml
---

## Decided
A dependency refresh must also purge lockfile entries newer than the 7-day cutoff that a previous install slipped in. The committed frontend/pnpm-lock.yaml carried lru-cache 11.6.8 and vue-component-type-helpers 3.4.5 (both 2026-12-26), so pnpm refused every `pnpm add` with ERR_PNPM_MINIMUM_RELEASE_AGE_VIOLATION and left package.json untouched (the add failed atomically, so the lock edit has to come first). Fix: bump package.json by hand to the versions wanted, then `rm pnpm-lock.yaml && pnpm install --config.minimum-release-age=10080`. The fresh resolution drops lru-cache to 11.6.6 and vue-component-type-helpers to 3.4.4 on its own — no `pnpm.overrides` needed. A full re-resolve also moved transitive rolldown 1.4.0 to 1.5.1 inside vite 8.4.5's range; that is fine, its release predates the cutoff.

## Tried and ruled out
`cargo update -p wasm-bindgen --precise 0.2.130`: wasm-bindgen, js-sys, web-sys and wasm-bindgen-futures require each other with exact `=` requirements, so every piecemeal downgrade fails with 'failed to select a version'. Ordering the downgrades does not help. What works is transplanting the older `[[package]]` blocks from `git show HEAD:Cargo.lock` into Cargo.lock, then `cargo metadata --locked` to prove the lock needs no repair. These crates are wasm/windows-only, never compiled on macOS.

Also ruled out: keeping hyper-util 0.1.23 while downgrading reqwest. reqwest 0.13.6 is the crate that requires hyper-util ^0.1.23; downgrade reqwest to 0.13.5 first and hyper-util then downgrades to 0.1.22 without complaint. Downgrading hyper-util before reqwest fails.

## Watch out
`cargo update syn --precise 3.0.10` is ambiguous (two syn majors in the tree); use `syn@3.0.12`. thiserror 2.0.24 sits 7 days and 2 hours old, so 2.0.23 is the safe pick at the cutoff. Held back on purpose this round: vite 8.4.6, vue-tsc 3.4.5, and the whole wasm-bindgen group (all 2026-12-24 or later).
