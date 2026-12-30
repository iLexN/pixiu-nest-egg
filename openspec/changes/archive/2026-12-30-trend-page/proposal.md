# Proposal

## Why

The 總覽 group shows today's 總數 and 流動資產, but no quick visual history of
how those headline figures have moved. A lightweight 趨勢 page will make the
recent asset trajectory visible without adding new data entry.

## What Changes

- Add a **趨勢** sub-tab to the 總覽 group, immediately after 評估.
- Add a 趨勢 view whose first card is full-width and titled **資產趨勢**.
- The card contains a custom SVG line chart with **總數** and **流動資產**
  series for the seven most recent stored month rows.
- The chart includes a legend and hover tooltips showing the month and both
  values.
- Reuse the existing `GET /api/months` data; add no backend route, database
  migration, or chart dependency.

## Capabilities

### New Capabilities

- `asset-trend`: the 趨勢 view and its recent-month asset chart.

### Modified Capabilities

- `app-navigation`: add 趨勢 to the 總覽 sub-tab order after 評估.

## Impact

- Frontend navigation plus a new view and SVG chart component, using the
  existing `api.listMonths()` client method.
- No backend behavior, API client/schema, dependency, or database changes.
