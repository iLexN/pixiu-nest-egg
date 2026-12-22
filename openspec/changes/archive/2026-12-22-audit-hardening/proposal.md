# Proposal

## Why

A whole-repo audit (December 2026) found that the money-moving receive paths can credit a cash account twice when two receive requests overlap, and that sign validation present everywhere else is missing on three inputs — a single typo silently corrupts the cash balances every other figure derives from. Two smaller write-ordering gaps were found in the same audit.

## What Changes

- **Atomic receive guard**: the already-received check moves into the atomic write itself — bond/deposit `mark_received` updates gain `AND received_at IS NULL`; coupon/dividend row updates gain an optimistic-concurrency guard on `received_amount`. A second concurrent receive now loses the race inside the transaction, rolls back (undoing its credit) and returns 409.
- **Sign validation on receive inputs** (**BREAKING** for previously-accepted bad input): bond receive `credit_amount` and deposit receive corrected `interest` MUST NOT be negative — a negative value today *subtracts* money from the cash account.
- **Sign validation on 現價** (**BREAKING** for negative input): a manually entered negative stock price is rejected instead of poisoning every market-value total.
- Settings PATCH becomes one transaction (settings keys + pool rate commit or roll back together).
- US price refresh writes the fetched USD rate inside the same transaction as the stock prices instead of committing it independently first.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `bonds`: `credit_amount` gains a non-negative validation requirement.
- `time-deposits`: corrected `interest` on 收訖 gains a non-negative validation requirement.
- `stock-portfolio-summary`: stored 現價 gains a non-negative validation requirement.

## Impact

- `backend/src/store/bonds.rs`, `store/deposits.rs`, `store/dividends.rs` — conditional updates returning `rows_affected`.
- `backend/src/service/bonds.rs`, `service/deposits.rs`, `service/dividends.rs` — map zero rows to 409.
- `backend/src/routes/bonds.rs`, `routes/deposits.rs` — negative-input validation.
- `backend/src/service/stocks.rs` — negative 現價 validation; `frontend/src/views/SummaryView.vue` — drop `allow-negative` on the 現價 cell.
- `backend/src/store/months.rs` + `service/settings.rs` — one-transaction settings patch.
- `backend/src/prices.rs` — fx write joins the price transaction.
- Tests: `backend/tests/receives.rs`, `backend/tests/stocks.rs` (or service-level), store-level unit tests.
