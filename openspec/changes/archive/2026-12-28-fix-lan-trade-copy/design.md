# Design

## Context

`TradeTable.vue` builds the required summary correctly, then calls `navigator.clipboard.writeText()` directly. Current Chrome exposes that API only in secure contexts, with localhost treated as trustworthy but plain-HTTP LAN addresses excluded. The component already has distinct copied and failed states.

## Goals / Non-Goals

**Goals:**

- Use the modern Clipboard API where it works and fall back automatically where it does not.
- Keep browser-specific copy behavior isolated and unit-testable.
- Preserve the current summary text and row feedback.

**Non-Goals:**

- No HTTPS termination, certificate setup, browser flags, or support beyond current Chrome.
- No backend/API changes and no changes to other copy actions.

## Decisions

- Add a focused frontend `copyText` helper returning whether copying succeeded. `TradeTable.vue` will use that result to drive its existing feedback instead of calling the Clipboard API directly.
- Try `navigator.clipboard.writeText(text)` first when present. If it is absent or rejects, invoke the fallback rather than failing immediately.
- For the fallback, temporarily append a selectable, visually hidden text area containing the exact text, select it, and call `document.execCommand('copy')`. Remove the element and restore focus in `finally` so a failed attempt leaves no DOM artifacts. Although this API is deprecated, it remains supported in current Chrome and works in the plain-HTTP context targeted here.
- Return failure only when neither mechanism succeeds; do not silently report success when `execCommand` returns `false` or throws.
- Add Vitest coverage for modern-API success, unavailable/rejected modern API with fallback success, fallback failure, and cleanup. Manually verify the real LAN URL after rebuilding and restarting the app.

**Alternative considered:** Require HTTPS for LAN access. Rejected for this fix because it adds certificate and deployment complexity for a local app, while the browser fallback directly restores the specified behavior.

## Risks / Trade-offs

- [The fallback relies on a deprecated browser API] → Keep it isolated behind the helper and retain the modern API as the primary path.
- [Clipboard permissions or browser policy can still deny both mechanisms] → Return `false` so the existing visible `複製失敗` feedback remains accurate.

## Migration Plan

No data or configuration migration is required. Rebuild the frontend and restart the backend; rollback is reverting the frontend change and rebuilding.
