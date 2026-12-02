# cash-accounts Specification

## Purpose

Tracks the user's cash balances as currency-aware accounts (bank 活期 such as HS and 渣打, and the IBKR broker's HKD/USD cash). Every 收訖 credits money through one rule: a default account per currency, an optional per-receipt override, and exact reversal.

## Requirements

### Requirement: Cash account registry

The system SHALL store cash accounts, each with:

- `label` (required, unique)
- `currency` (`HKD` or `USD`)
- `role` (`bank` = a 活期 deposit account, `card` = a 活期 liability such as 信用卡, or `broker` = IBKR cash)
- `amount` (a user-entered amount MUST be finite and non-negative on `bank` and `broker` accounts; a `card` account MAY hold a negative user-entered amount — the money owed; receipt reversals and trade adjustments adjust any account without that check)
- `is_default_receipt`
- `sort_order` and `updated_at`

A `bank` or `card` account MUST be `HKD`. At most one `broker` account per currency SHALL exist. Live 活期 SHALL be the Σ `amount` over the `bank` and `card` accounts — a negative `card` amount subtracts the debt from the sum.

#### Scenario: Create a bank account

- **WHEN** the user creates account `HS` with currency `HKD`, role `bank`, amount `30538.78`
- **THEN** the account is stored and listed with those fields

#### Scenario: Create a card account with a negative balance

- **WHEN** the user creates account `信用卡` with currency `HKD`, role `card`, amount `-12000`
- **THEN** the account is stored and listed with those fields, and live 活期 drops by `12000`

#### Scenario: Negative bank amount rejected

- **WHEN** a `bank` account with amount `-5` is submitted
- **THEN** the request is rejected with a field error naming `amount`, and nothing is stored

#### Scenario: Negative broker amount rejected

- **WHEN** a `broker` account is patched to amount `-1`
- **THEN** the request is rejected with a field error naming `amount`

#### Scenario: USD bank account rejected

- **WHEN** an account with role `bank` and currency `USD` is submitted
- **THEN** the request is rejected with a field error and nothing is stored

#### Scenario: USD card account rejected

- **WHEN** an account with role `card` and currency `USD` is submitted
- **THEN** the request is rejected with a field error and nothing is stored

#### Scenario: Second broker account per currency rejected

- **WHEN** a `broker` `USD` account already exists and another is submitted
- **THEN** the request is rejected and nothing is stored

### Requirement: Cash account API

The system SHALL expose `GET /api/cash-accounts` and `POST /api/cash-accounts`, plus `PATCH /api/cash-accounts/{id}` and `DELETE /api/cash-accounts/{id}`, and `POST /api/cash-accounts/moves` for 活期調撥. PATCH SHALL change any field and refresh `updated_at`. A `broker` account SHALL NOT be deletable (409), because the IBKR block depends on it. Deleting a bank account SHALL leave past receipts and deposit placements readable: their credited account and their debited account are cleared.

#### Scenario: Edit a balance

- **WHEN** the user patches HS's amount to `31000`
- **THEN** HS reports `31000` and live 活期 includes `31000` on the next read

#### Scenario: Broker account protected

- **WHEN** the user deletes the IBKR USD account
- **THEN** the request fails with 409 and the account remains

#### Scenario: Deleting a debited account

- **WHEN** a deposit placement debited 渣打 and the user deletes 渣打
- **THEN** the deposit remains with its debited account cleared and its debited amount kept

### Requirement: Default receipt account per currency

Each currency SHALL have at most one account flagged `is_default_receipt`. Setting the flag on an account SHALL clear it from the other accounts of the same currency, in the same write. A currency MAY have no default. The HKD default MUST be a `bank` account — a `card` or the IBKR HKD `broker` account SHALL NOT be flagged `is_default_receipt`, so HKD receipts never auto-land outside the bank accounts.

#### Scenario: Default moves

- **WHEN** HS is the HKD default and the user flags 渣打 as default
- **THEN** 渣打 is the only HKD default and HS is no longer flagged

#### Scenario: Card default rejected

- **WHEN** the user flags a `card` account as `is_default_receipt`
- **THEN** the request is rejected with a field error and nothing changes

#### Scenario: HKD broker default rejected

- **WHEN** the user flags the IBKR HKD `broker` account as `is_default_receipt`
- **THEN** the request is rejected with a field error and nothing changes

### Requirement: Receipt crediting rule

Every 收訖 SHALL credit, in the same transaction as the receipt, the account chosen as follows:

1. If the request sets `bank_in` false, nothing is credited.
2. Otherwise the request's `account_id` is credited, if given.
3. Otherwise the default account of the receipt's currency is credited.
4. With no default, nothing is credited.

`account_id` MUST name an account in the receipt's currency, else 400. For an HKD receipt it MUST name a `bank` account, else 400 — a `card` or the IBKR HKD `broker` account is never a 存入活期 target. A USD receipt (US dividends) names the USD `broker` account as before.

#### Scenario: Default used

- **WHEN** an HKD receipt of `1000` arrives with no `account_id` and HS is the HKD default
- **THEN** HS gains `1000`, and the receipt records HS and `1000` as its credit

#### Scenario: Override used

- **WHEN** an HKD receipt of `1000` arrives with `account_id` = 渣打
- **THEN** 渣打 gains `1000` and HS is unchanged

#### Scenario: Card target rejected

- **WHEN** an HKD receipt names `account_id` = a `card` account
- **THEN** the request fails with 400 naming `account_id` and nothing changes

#### Scenario: HKD broker target rejected

- **WHEN** an HKD receipt names `account_id` = the IBKR HKD `broker` account
- **THEN** the request fails with 400 naming `account_id` and nothing changes

#### Scenario: Currency mismatch rejected

- **WHEN** a USD receipt names an HKD account
- **THEN** the request fails with 400 and nothing changes

#### Scenario: No default, no credit

- **WHEN** a USD receipt arrives with no `account_id` and no USD default exists
- **THEN** the receipt is recorded with no credited account or amount

### Requirement: Recorded credit and exact reversal

A receipt SHALL store the account it credited and the amount, both empty when nothing was credited. Reversing a receipt SHALL subtract the stored amount from the stored account, whatever the defaults are at that time, and then clear both. When the credited account has since been deleted, the reversal SHALL change no account.

#### Scenario: Reversal follows the recorded account

- **WHEN** a receipt credited HS `1000`, the HKD default then moves to 渣打, and the receipt is reversed
- **THEN** HS loses `1000` and 渣打 is unchanged

#### Scenario: Reversal after the account was deleted

- **WHEN** a receipt credited 渣打 `500`, 渣打 is then deleted, and the receipt is reversed
- **THEN** the receipt's credit is cleared and no remaining account changes

### Requirement: Broker account adjustments by trades
A US trade's create, edit, and delete SHALL adjust the USD `broker` account per the stock-trades settlement rules — BUY subtracts the total, SELL adds it, and reversal follows the amount recorded on the trade. These adjustments SHALL run inside the same write as the trade operation and MAY push the broker amount negative, exempt from the non-negative rule on user-entered amounts. HK trades SHALL make no broker adjustment.

#### Scenario: Trade settles broker cash atomically

- **WHEN** a US `BUY` with total `2089.12` is recorded while the USD broker account holds `5000`
- **THEN** the trade and the account's new amount `2910.88` are both visible — a failure stores neither

#### Scenario: Adjustment may go negative

- **WHEN** a US `BUY` exceeds the USD broker balance
- **THEN** the account amount goes negative rather than rejecting the trade

### Requirement: 活期調撥 between bank and card accounts

`POST /api/cash-accounts/moves` with `from_account_id`, `to_account_id`, and `amount` SHALL, in one transaction, subtract `amount` from the source account and add exactly `amount` to the destination, refreshing both `updated_at`. It SHALL respond `200` with the two updated accounts, source first. The source MUST be an HKD `bank` account; the destination MUST be an HKD `bank` or `card` account — a move to a card pays the debt down. The 活期 total SHALL be unchanged by a move.

#### Scenario: Move HS to 渣打

- **WHEN** HS holds `30000`, 渣打 holds `1549.01`, and the user moves `10000` from HS to 渣打
- **THEN** the response lists HS at `20000` then 渣打 at `11549.01`, and live 活期 is unchanged

#### Scenario: Move pays a card down

- **WHEN** HS holds `30000`, a `card` account holds `-12000`, and the user moves `12000` from HS to the card
- **THEN** the response lists HS at `18000` then the card at `0`, and live 活期 is unchanged

#### Scenario: Move back undoes a move

- **WHEN** the user moves `10000` from HS to 渣打 and then `10000` from 渣打 to HS
- **THEN** both accounts are back at their original amounts

### Requirement: 活期調撥 validation

A move SHALL be rejected with `400` and change nothing when `amount` is not a finite number greater than `0`, when the source is not an HKD `bank` account, when the destination is not an HKD `bank` or `card` account, when the source and destination are the same account, or when the source holds less than `amount`. An unknown account id SHALL respond `404` and change nothing.

#### Scenario: Overdraft rejected

- **WHEN** HS holds `5000` and the user moves `8000` from HS to 渣打
- **THEN** the request fails with 400 naming `amount`, and neither account changes

#### Scenario: Broker account rejected

- **WHEN** the user moves `1000` from HS to the IBKR HKD broker account
- **THEN** the request fails with 400 naming `to_account_id`, and no account changes

#### Scenario: Card source rejected

- **WHEN** the user moves `1000` from a `card` account to HS
- **THEN** the request fails with 400 naming `from_account_id`, and no account changes

#### Scenario: Same account rejected

- **WHEN** the user moves `1000` from HS to HS
- **THEN** the request fails with 400 naming `to_account_id`, and HS is unchanged

#### Scenario: Non-positive amount rejected

- **WHEN** the user moves `0` from HS to 渣打
- **THEN** the request fails with 400 naming `amount`, and neither account changes

#### Scenario: Unknown account

- **WHEN** the user moves `1000` from HS to an id that names no account
- **THEN** the request fails with 404 and HS is unchanged

### Requirement: 活期調撥 records nothing

A move SHALL NOT store any log row, month item, candidate, or forecast line. It SHALL NOT change any month's 月初, 總數, or 流動資產, and SHALL NOT be listed or undoable on its own; the reverse move is the undo.

#### Scenario: No month item

- **WHEN** the user moves `10000` from HS to 渣打 in a month whose row exists
- **THEN** that month's items and candidates are unchanged
