# Design

## Context

`cash_accounts` holds every cash balance: `role='bank'` rows (HS, 渣打) and `role='broker'` rows (IBKR HKD/USD). Live 活期 is `bank_sum` — `SUM(amount) WHERE role='bank'` — and it feeds 半流動資金, the 月初 snapshot fallback/recapture, forecast `start`, 年結, and the analysis export. `service::cash_accounts::validate` rejects `amount < 0` on create and patch; the spec mandates "a user-entered amount MUST be finite and non-negative". Movement legs (`add_amount`) carry no sign check — reversals and US trade settlement already push accounts negative, by design.

The user's workflow: the card is paid to 0 right after each payday, so it is ~0 at every 月初 measurement — the difference-method 月結 is unaffected and card spend still counts via the HS drop at payment time.

## Goals / Non-Goals

**Goals:**

- A 信用卡 row (e.g. −12000) counts in live 活期 so 半流動資金/總數/流動資產 reflect net cash.
- The card is a first-class `類型` — not a bank row with a flag — so no reader mistakes it for deposit money.
- Paying the card reuses the existing 調撥 mechanics (records nothing, 活期 unchanged).

**Non-Goals:**

- Forecast changes (per user).
- Cash-advance modeling (a move can never drive a source below 0 — unchanged overdraft rule).
- Tracking card spend itemization — balance maintained by manual edits, same as bank rows.

## Decisions

**A third `CashRole::card`, not `role='bank'` + a `kind` flag.** `role='bank'` on a card reads as "the card is a bank" — the misunderstanding the marker was meant to avoid. As a separate role, every existing `role='bank'` enumeration (扣自, 存入活期, IBKR 轉入 source, 調撥 source) excludes cards for free; only the sites that should *include* it get touched. Cost: the `role IN ('bank','broker')` CHECK requires a table-rebuild migration (0029 precedent).

**Negative amount storage (−12000), not positive-subtracted.** Keeps `bank_sum` a plain Σ over `IN ('bank','card')`; `to += amount` in a move lifts the debt toward 0 with zero special-casing. Positive storage would need `SUM(CASE …)`, would break move semantics (a credit growing the debt), and would make the card a *valid* debit source (balance ≥ amount passes the overdraft check).

**Negatives allowed for `card` only.** `bank`/`broker` user-entered amounts stay non-negative — the sign gets a defined meaning (negative ⇒ owed), and a typo'd negative on HS is still rejected. Frontend needs no new gate: `EditableAmountCell` already passes `allow-negative` on the overview cash rows.

**`bank_move` destination accepts `bank` or `card`; source stays `bank`-only.** Split `cash_movement::require_hkd_bank` into the existing bank-only check (`debit_bank` — 扣自, 轉入 source, move source) and a bank-or-card variant used only for the move destination. A card can never be *debited* anyway (negative balance fails the overdraft check), but the role check makes the intent explicit rather than incidental.

**存入活期 is bank-only for HKD** (user decision during apply) — service validation, not a schema constraint. An HKD receipt `account_id` must be a `bank` account, and the HKD `is_default_receipt` must be a `bank` account; a card or IBKR HKD is rejected on `account_id` / `is_default_receipt`. A card refund is entered as a manual amount edit instead. USD receipts keep the currency-only rule (US dividends land on IBKR USD). Existing recorded credits onto IBKR HKD still reverse normally — `reverse` never re-validates the target.

## Risks / Trade-offs

- **Table-rebuild migration on live `data/wealth.db`** → mirror 0029's rebuild: preserve ids (FK refs from `deposits`, `bonds`, `bond_coupons`, `dividends`, `ibkr_transfers`), `is_default_receipt`, `sort_order`, `updated_at`, both partial indexes, and `sqlite_sequence`. The existing `CHECK (role='broker' OR currency='HKD')` then enforces card=HKD for free. Verify by restarting the backend against the real DB.
- **FK actions fire on DROP TABLE** → unlike 0029's `manual_assets` (no FK children), `cash_accounts` is the parent of five `ON DELETE SET NULL` references, and connections run with `foreign_keys=ON`. Inside sqlx's per-migration transaction `PRAGMA foreign_keys=OFF` is a no-op, so dropping the old table would implicitly delete its rows and null every `credited_account_id`/`debited_account_id`/`from_account_id`/`broker_account_id` — silently breaking receipt and placement reversals. The migration therefore opts out of the sqlx transaction (`-- no-transaction`) and follows SQLite's 12-step rebuild: `PRAGMA foreign_keys=OFF`, `BEGIN`, create/copy/drop/rename, `COMMIT`, `PRAGMA foreign_keys=ON`. A migration test seeds child references and asserts they survive and `PRAGMA foreign_key_check` is empty.
- **Card non-zero at a 月初 measurement** → the difference method shifts card spend to accrual timing (counted as debt grows; payment becomes a wash). Avoided by the pay-in-full-on-payday workflow; documented in the glossary note.
- **Deleting a card row lifts 活期** by the stored debt (e.g. +12000) → same accepted semantics as deleting a bank row; receipt/debit refs clear per existing delete flow.
- **Overpaid card (positive amount)** → adds to 活期 like cash, which is semantically fine (a receivable); it cannot be moved out via 調撥 (source is bank-only) — reclaim by a manual amount edit.

## Migration Plan

1. New `backend/migrations/NNNN_cash_account_card_role.sql` — rebuild `cash_accounts` with `role IN ('bank','broker','card')` (INSERT … SELECT preserving every column; recreate both partial unique indexes; restore `sqlite_sequence`).
2. Deploy = restart backend (migrations apply on startup); rollback = revert the release — a `card` row would fail the old CHECK, so roll back the data (delete card rows or restore the DB) before downgrading. Single-user local DB: acceptable.
