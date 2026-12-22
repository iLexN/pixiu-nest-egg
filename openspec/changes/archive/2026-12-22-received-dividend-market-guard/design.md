# Design

## Context

`service::dividends::update` resolves a patched `stock_id` before merging the row, then hands only the before/after `received_amount` pair to `service::receipt::settle`. The receipt module owns money movement and month-item recording, but it does not know that the dividend's market changed. Trades already reject cross-market repoints because their settlement currency is market-dependent.

## Goals / Non-Goals

**Goals:**

- Reject a cross-market `stock_id` repoint while the dividend is received, before any row write or money transition starts.
- Keep the correction path explicit: clear 實收派息 first, then repoint and re-receive.
- Pin rollback of the guarded row write in the existing HTTP regression test.
- Correct the archived receipt-module interface documentation.

**Non-Goals:**

- No change to same-market repoints, pending dividends, or receipt amounts.
- No automatic transfer of an existing credit between HKD and USD accounts.
- No schema, frontend, or OpenAPI type change.

## Decisions

- **Guard in `service::dividends::update` immediately after stock resolution.** At that point both the stored market and the resolved target market are known, and no merge, validation, transaction, row write, credit, reversal, or month-item write has begun. Rejecting there is smaller and safer than extending `service::receipt` with market identity it does not otherwise need.
- **Reject even when the same request clears `received_amount`.** Allowing a combined clear-and-repoint would be safe only if every future receipt-reversal rule continued to use the pre-update stock identity correctly. The two-step correction keeps one state transition per request and matches the existing amount-correction rule. The rejected request names `stock_id` so the caller knows which input is inconsistent.
- **Only received rows are guarded.** Pending rows have no stamped cash credit to reverse. Same-market repoints keep the existing behavior because the currency and HK/US month-item rule do not change.
- **Regression coverage stays close to the invariant.** The service test receives an HK dividend, attempts an HK→US repoint, and verifies the validation field plus the stored row, HKD cash, and `div:<id>` item. The HTTP amount-edit test gains direct row reads because rollback after the guarded write is the mechanism being pinned.

## Risks / Trade-offs

- [A caller must make two requests to correct a wrong market] → The validation message tells the caller to clear 實收派息 first; this avoids silently mixing reversal and identity mutation in one transition.
- [Pending cross-market repoints can still carry user-accepted month items forward] → Out of scope; no money is stamped before receipt, and accepted month items are user data rather than receipt effects.
