# Which domain events move 活期 cash

Cash movement is asymmetric by design — the map every cash-touching change must follow:

- **收訖 credits.** Marking a deposit, bond coupon, or HK dividend received adds the amount to a cash account; `credited_account_id`/`credited_amount` are stored so reversal is exact (a deleted account is skipped).
  - Amendment (2026-11-12): US dividends credit too — into the USD (IBKR) broker account, never 活期, and never counted in month 利息.
- **Deposit placement debits.** Creating a 定期 with a `start_date` debits `debit_account_id` — explicit, no server default (UI preselects bank→account by label); delete reverses the stored debit; PATCH never re-syncs it; auto-received inserts (past `end_date`) never debit.
- **IBKR 轉入 moves bank→broker** atomically (`/api/ibkr/transfers` resource, not a PATCH field), records both account ids on the row, checks overdraft inside the transaction, and rejects future dates — the cash moves now. Log-only rows (NULL account ids) move nothing.
  - Amendment (2026-11-25): **活期調撥 moves bank→bank** atomically (`POST /api/cash-accounts/moves`) with the same in-transaction overdraft check, and records nothing — no log row, month item, or candidate — because both legs stay inside 活期, so no 活期-total reader (月初, 總數/流動資產, 年結, 預測) is affected. The undo is a reverse 調撥. Adding a log later is a new decision, not a fix.
- **HK trades never move cash.** They only appear as month 調整 candidates — cash accounting stays manual there.
- **US trades settle inside IBKR.** Broker cash is the settlement account; no bank touch — which is also why US dividends are never counted in month 利息.
- **家人 deposits move nothing.** Record-only.

New money-moving behavior must reuse `service::cash_movement::credit`/`reverse` (credit pattern; the module was `service::receipts` until the 2026-11-17 rename), `record_candidate` + `auto_key` (month item — one `calc::candidates` definition shared by suggestions and writes; `retire_candidate` removes the keyed item and its dismissals in any month), and the transfer's in-transaction account-id recording (exact reversal) — not invent parallel paths.

Amendment (2026-12-02): the candidate write path is now `service::months::candidates::{record, unrecord}` — a `CandidateKey`-keyed registry that owns "which store event feeds which calc builder" and "which stored money ref feeds which reversal verb". New keyed domains add a match arm there, not a bespoke reload+build+record sequence in their own service.

Amendment (2026-12-22): 收訖's money half is now `service::receipt::{receive, clear, settle}`, keyed by `ReceiptKey` (DepEnd, BondEnd, Coupon, Div). A domain service runs its guarded row write first (0 rows → `Conflict`, before any money moves), then calls the Receipt module, which credits, stamps `credited_account_id`/`credited_amount`, and records the Candidate — or on clear reverses, retires, then clears the stamp. Principal `mark_received` no longer writes the credit columns. New credited receivables add a `ReceiptKey` arm, not a bespoke credit/stamp/record sequence.

Source: `openspec/changes/archive/2026-10-20-consolidate-cash-fx-settings`, `2026-11-03-deposit-placement-debits-cash`, `2026-11-03-ibkr-transfer-moves-cash`, `2026-11-05-us-trade-cash-settlement`, `2026-11-25-add-bank-move`.
