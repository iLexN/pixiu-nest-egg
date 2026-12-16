---
title: "Dependency bumps take only releases at least 7 days old, enforced per command, not via repo config"
author: ILexN
date: 2026-12-16
branch: main
id: l-dd6b76ec
scope: repo
status: active
src: agent
touches:
  - Cargo.lock
  - backend/Cargo.toml
  - frontend/package.json
  - frontend/pnpm-lock.yaml
---

## Decided
Dependency refreshes only take versions published at least 7 days ago, including transitive ones. This is enforced on each command, so no repo security config changes. reqwest went to 0.13 with the `rustls` feature (renamed from `rustls-tls`). It defaults to aws-lc and rustls-platform-verifier, and the Yahoo price fetch over TLS works with no code changes.

## Tried and ruled out
A blanket `cargo update`: it pulls in crates published hours ago (tracing, hyper-rustls, rustc-hash, etc.). Cargo has no stable minimum-age option.

## Watch out
reqwest 0.13 brings in aws-lc-rs/aws-lc-sys and jni, whose newest releases can be too new. After a bump, check the publish date of every changed Cargo.lock entry and pin any that are too new. `pnpm add --config.minimum-release-age` writes exact versions (no caret) into package.json.

In the code:
- npm: `pnpm add -D <pkg>@<ver> --config.minimum-release-age=10080` (minutes)
- cargo: check dates with `curl -s -A x https://crates.io/api/v1/crates/<name>/versions`, then pin with `cargo update -p <name>@<ver> --precise <older>`
- Dec 2026 pins: aws-lc-rs 1.19.0, aws-lc-sys 0.47.0, jni 0.22.4, jobserver 0.1.35
