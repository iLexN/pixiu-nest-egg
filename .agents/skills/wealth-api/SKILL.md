---
name: wealth-api
description: Wealth report data — answer money questions (holdings, market value, cash, deposits/bonds/dividends, spending, HappyPool/開心Pool, forecast, year review) and refresh stock prices via the local app's HTTP API at 127.0.0.1:8787. Advisor-style checks ("what needs attention") come from GET /api/assessment.
---

# Wealth API

The user's wealth data lives behind a local HTTP API at `http://127.0.0.1:8787`. Answer by curling GET endpoints; the one write allowed is the price refresh. This is real personal financial data — quote figures exactly as returned.

## Ground rules

- If :8787 doesn't answer, the backend isn't running — start it with the `wealth-ops` skill.
- If `curl` returns 4xx/5xx or non-JSON, report the HTTP status and the short error body; don't invent or smooth over an answer.
- The table below is the whole surface this skill covers — stay inside it. A question needing anything else gets answered from the closest endpoint or declined. Never scrape the web UI or hunt through repo source code: everything the app knows is in these endpoints.
- The DB travels by manual Google Drive sync between two machines — figures may be as of the last sync rather than now; say so when freshness matters.
- Base URL is `http://127.0.0.1:8787` by default; the user may override it with `WEALTH_ADDR`.

## Calling it

```sh
curl -s http://127.0.0.1:8787/api/overview                     # reads return compact JSON
curl -s -X POST http://127.0.0.1:8787/api/stocks/prices/fetch \
     -H 'Content-Type: application/json' -d '{"market":"HK"}'  # the write
```

Append `| python3 -m json.tool` only when you want pretty output — compact JSON is cheaper on tokens.

## Question → endpoint

| Asked about | Call |
|---|---|
| Open-ended ("how am I doing") | `GET /api/export/analysis` — the snapshot built for AI consumption; start here |
| Rules / advisor checks ("what needs attention") | `GET /api/assessment` — the fired 評估 cards (`rule_key`, `需行動`/`留意`/`正面`, sentence with the figures inside); empty list means everything quiet |
| Headline wealth, allocation, targets | `GET /api/overview` |
| Holdings / unrealized P·L | `GET /api/summary?market=HK` and `?market=US` (per-stock rows, sector rollup, totals, `excluded_codes`); `GET /api/stocks?market=` raw list; `GET /api/summary/yearly` yearly sheet; `GET /api/trades` trade history |
| Cash | `GET /api/cash-accounts` (`bank`/`card` = 活期; `broker` = IBKR); `GET /api/ibkr` IBKR block; `GET /api/ibkr/transfers` transfer log |
| Upcoming & pending money | `GET /api/deposits?status=active` + `/api/deposits/summary`; `GET /api/bonds?status=active` + `/api/bonds/summary`; `GET /api/coupons`; `GET /api/dividends?status=pending` + `/api/dividends/summary`; `GET /api/aia/summary` |
| Spending / a month / savings | `GET /api/months?year=YYYY`, `GET /api/months/{ym}` (e.g. `2025-11`), `GET /api/months/summary` |
| HappyPool / 開心Pool / Irene 追數 ("irene 要比多少錢入pool") | `GET /api/months/summary` — `pool_totals.irene_payable` is what Irene still owes (`ilex_input ÷ 2 − irene_input`; negative means she's ahead); `pool_balance` is the current pool balance; `pool_totals.ilex_input`/`irene_input` are the all-years contributions per person |
| Cash forecast | `GET /api/forecast` |
| Annual review | `GET /api/year-review` |
| MPF / manual assets / fx / family | `GET /api/mpf` (accounts, totals, note, `history_years`), `GET /api/mpf/history?year=YYYY` (`&account_id=` optional) history rows; `GET /api/manual-assets`, `GET /api/fx-rates`, `GET /api/family/deposits` |
| Settings (salary, pool rate, goals, bill) | `GET /api/settings` |

Status values differ per domain — deposits `active|ended`, bonds `active|matured`, dividends `pending|received`. Shared list params: `?year=YYYY` (deposits, dividends, months, mpf/history — required there; `GET /api/mpf` returns `history_years`, not rows), `?order=desc`, `?market=HK|US` (stocks, trades, dividends), `?bond_id=` (coupons), `?stock_id=` (trades, dividends). Trades also take `?code=`, `?from=`, `?to=` (date range, `YYYY-MM-DD`).

## Price refresh (the one write)

`POST /api/stocks/prices/fetch` — body `{"market": "HK"}` or `{"market": "US"}`. Run both markets when the user asks to update/refresh prices unless they name one market; run it when they ask for fresh prices or current market value.

The response is a `PriceReport`: `updated`, `failed`, `not_updated`, `unmatched`, `fx` (a US fetch also stores the USD rate). Report `failed`/`not_updated` symbols — never claim a clean refresh that wasn't.

Reads plus this one write are the whole surface. A request to record a trade, mark a payment received, or delete anything belongs in the app UI — decline and point the user there.

## Reading the numbers

- Money 2dp; prices/averages up to 4dp; percentages 3dp; dates `YYYY-MM-DD`. HKD unless stated; USD figures blend at the stored fx rate and are absent while unset.
- HTTP `Date` headers are GMT; convert to HKT (GMT+8) before reporting a Hong Kong local time, and never label the raw header time as HKT.
- 待定/pending figures are estimates — label them; never present them as received money.
- In a month row, `total_assets_live`/`liquid_assets_live` = `true` means 即時 (derived from current data); `false` means the value was frozen/recaptured into the row. Say "live" or "as of last recapture" accordingly.
- 現價, 收訖, 已到期未收, 活期, 加權平均買入單價 carry precise meanings — the repo's `GLOSSARY.md` is canonical when a checkout is in reach; otherwise read `references/glossary.md` (the portable excerpt).
- Replies usually arrive over Signal: lead with the figure, keep it phone-sized.

## Future: MCP

Reads plus one fixed-body write don't earn an MCP server. Revisit if write actions beyond price refresh get added (record trades, mark 收訖) or a consumer without shell access appears — then curate a small server rather than wrapping all ~97 ops.
