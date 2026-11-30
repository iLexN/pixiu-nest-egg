# Local single-user scope: loopback-only, no auth, manual prices

The app is a single-user local tool replacing `財富分析報告.xlsx`: it binds to loopback only, has no authentication or multi-user support, and takes stock prices via manual entry, bulk `import_prices`, or an optional on-demand Yahoo Finance fetch (`backend/src/prices.rs`, `POST /api/stocks/prices/fetch` — user-triggered per market, never scheduled or automatic). It never writes back to the workbook or to Google Sheets. The workbook is retired: `data/wealth.db` is the only source of truth, the import/parity tooling was deleted outright (no feature flag), and there is no path to rebuild the DB from the spreadsheet — the user backs up `data/wealth.db` instead.

### Considered options
- Market-data fetch (e.g. GOOGLEFINANCE-style) — initially rejected (out of scope at migration; the sheet's cached values were the parity baseline), later admitted in a narrow form: an explicit per-market fetch via Yahoo Finance shipped in `2026-11-26-fetch-live-prices`. The fetch is strictly opt-in — stored prices still come from manual entry or `import_prices`, and nothing polls or auto-refreshes.
- Keep the importer "just in case" — rejected: no remaining consumer; git history preserves it, and the workbook is stale for every migrated section anyway.
- Rebuild DB from workbook on demand — rejected: impossible without losing data (workbook is stale); `data/` backups are the answer.

Source: `openspec/changes/archive/2026-09-15-add-stock-trade-tracker` (goals/non-goals), `2026-10-14-retire-workbook-import`, `2026-11-26-fetch-live-prices`.
