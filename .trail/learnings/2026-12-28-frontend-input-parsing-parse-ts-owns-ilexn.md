---
title: "Frontend input parsing: parse.ts owns strOrNull/numOrNull, not inline trim-null idiom"
author: ILexN
date: 2026-12-28
branch: main
id: l-84004ec5
scope: repo
status: active
src: agent
touches:
  - frontend/src/parse.ts
---

parse.ts is the single owner of frontend input parsing. Use strOrNull(x) for the blank-to-null string rule and numOrNull(x) for numeric parse; do not re-introduce the inline `.trim() || null` idiom in views/components. The 3 validated numeric parsers (EditableAmountCell.save, MpfView.parseAmount, IbkrCard.field) stay local because they layer domain validation (non-negative, required, blank-vs-non-finite error cases) that numOrNull deliberately does not own.
