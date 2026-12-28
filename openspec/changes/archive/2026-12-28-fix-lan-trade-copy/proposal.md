# Proposal

## Why

The trade-history 複製 action works on localhost but fails when the app is opened over plain HTTP on a LAN address. The current implementation relies exclusively on the asynchronous Clipboard API, which browsers restrict to secure contexts; localhost is trusted, while an address such as `http://192.168.1.144:8787` is not.

## What Changes

- Make the trade-history 複製 action work in current Chrome over both localhost and plain-HTTP LAN access.
- Retain the asynchronous Clipboard API where available and add a browser-based fallback for contexts where it is unavailable or rejected.
- Preserve the existing four-line summary format and success/failure feedback.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `stock-trades`: The 複製 action must also copy the trade summary when the UI is accessed over plain HTTP on a LAN address.

## Impact

- `frontend/src/components/TradeTable.vue` and any focused frontend clipboard helper/tests introduced by the implementation.
- No backend, API, database, dependency, or deployment changes.
