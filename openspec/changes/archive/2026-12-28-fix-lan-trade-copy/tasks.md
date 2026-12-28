# Tasks

## 1. Clipboard fallback

- [x] 1.1 Add the focused `copyText` helper with modern Clipboard API and text-area fallback behavior, plus Vitest cases for success, fallback, failure, and cleanup; verify with `cd frontend && pnpm test`.

## 2. Trade-history integration

- [x] 2.1 Use `copyText` from `TradeTable.vue` while preserving the exact summary text and copied/failed feedback; verify with `cd frontend && pnpm test && pnpm build && pnpm exec vue-tsc --noEmit`.
- [x] 2.2 Rebuild and restart the app, then verify in current Chrome that 複製 produces the same four-line summary and success feedback at both `http://127.0.0.1:8787/` and `http://192.168.1.144:8787/`.
