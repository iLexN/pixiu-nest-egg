---
title: "Rebuilding a table that other tables reference needs a migration outside the sqlx transaction, or every reference to it is wiped"
author: ILexN
date: 2026-12-02
branch: main
id: l-94c2ca16
scope: repo
status: active
src: agent
touches:
  - GLOSSARY.md
  - backend/src/db.rs
  - backend/src/models/cash.rs
  - backend/src/routes/cash_accounts.rs
  - backend/src/service/cash_accounts.rs
  - backend/src/service/cash_movement.rs
  - backend/src/service/overview.rs
  - backend/src/store/cash_accounts.rs
---

## Decided
To change a CHECK on a table that other tables point at with foreign keys (cash_accounts is the parent of five ON DELETE SET NULL references), the migration opts out of sqlx's per-migration transaction and follows SQLite's 12-step rebuild: foreign keys OFF, BEGIN, create new / copy / drop old / rename, COMMIT, foreign keys ON.

## Tried and ruled out
Copying 0029's rebuild shape as-is: 0029 rebuilt manual_assets, which had no FK children. Pools connect with foreign_keys on, and `PRAGMA foreign_keys = OFF` does nothing inside a transaction. So DROP TABLE inside sqlx's transaction runs an implicit DELETE that fires ON DELETE SET NULL and silently nulls every credited/debited/transfer account id, which breaks receipt and placement reversals. No error is raised.

## Watch out
Carry over the old AUTOINCREMENT high-water mark before dropping the old table. A fresh sqlite3 CLI connection reports foreign_keys = 0 because the setting is per connection; that is expected.

In the code: backend/migrations/0037_cash_account_card_role.sql (first line `-- no-transaction`, which sqlx 0.9.1 honors); test db::tests::migration_0037_rebuild_keeps_child_refs_and_the_sequence.
