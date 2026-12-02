---
title: "test seeds: sort_order must be uniform"
author: ILexN
date: 2026-12-02
branch: main
id: l-df31eb8a
scope: repo
status: active
src: agent
touches:
  - backend/src/lib.rs
  - backend/src/prices.rs
  - backend/src/routes/bonds.rs
  - backend/src/routes/forecast.rs
  - backend/src/routes/overview.rs
  - backend/src/routes/trades.rs
  - backend/src/service/bonds.rs
  - backend/src/service/cash_accounts.rs
  - backend/src/service/cash_movement.rs
  - backend/src/service/deposits.rs
---

## Watch out
backend/src/test_support.rs stock seeds must all write sort_order=1: stocks sort_order defaults to 0, and store/stocks orders by market, sort_order, code — a seed omitting sort_order leapfrogs sort_order=1 rows. That flipped prices::fetch_inner not_updated ordering when seed_stock stayed minimal while seed_tickered_stock wrote 1. Any new stock-seed variant must set sort_order explicitly.
