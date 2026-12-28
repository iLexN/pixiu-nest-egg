---
title: LAN clipboard needs fallback and trusted-click verification
author: ILexN
date: 2026-12-28
branch: main
id: l-1470f61d
scope: repo
status: active
src: agent
touches:
  - frontend/src/components/TradeTable.vue
---

Trade copy failed at plain-HTTP LAN origins because navigator.clipboard.writeText is secure-context-only; localhost is trusted but 192.168.x.x is not. copyText now falls back to a temporary textarea plus document.execCommand('copy'). For browser acceptance, use headful Chrome with real CDP Input.dispatchMouseEvent clicks: Runtime.evaluate userGesture still creates an untrusted DOM click and headless/Rune clipboard permissions can deny both mechanisms, producing misleading 複製失敗 results.
