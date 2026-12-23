---
title: Canonical date validation and settings patch shape
author: ILexN
date: 2026-12-23
branch: main
id: l-0282a083
scope: repo
status: active
src: agent
touches:
  - "backend/src/calc/mod.rs#canonical_date"
  - "backend/src/store/mod.rs#stored_date"
  - frontend/src/views/SettingsView.vue
---

Canonical YYYY-MM-DD validation is centralized in calc::canonical_date because chrono's %Y-%m-%d parser accepts non-zero-padded input; request validation and stored-date corruption both require the parsed date to round-trip to the same string. Do not reintroduce direct production parse_from_str calls for user/stored dates. The goal settings intentionally keep parallel scalar fields and whole-section PATCHes: this is the established settings contract in a local single-user app. Per-field dirty tracking or nested goal-date objects were ruled out as extra complexity with no useful concurrency win.
