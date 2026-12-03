---
title: "store input structs stay pub, not pub(crate)"
author: ILexN
date: 2026-12-03
branch: main
id: l-d04d0301
scope: repo
status: active
src: agent
touches:
  - backend/src/store/deposits.rs
  - backend/src/store/family.rs
  - backend/src/lib.rs
---

Choose pub over pub(crate) for input structs passed to pub store functions (MarkReceived on mark_received). The store module is part of the lib's public API — backend/tests/ integration tests call wealth_backend::store::today() — so a pub(crate) parameter type in a pub signature trips rustc private_interfaces and fails clippy -D warnings. If ever tightening, make the function itself pub(crate) and confirm no tests/ file calls it; otherwise leave it pub like Credit and NewDeposit.
