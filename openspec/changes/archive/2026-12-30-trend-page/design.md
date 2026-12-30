# Design

## Context

`App.vue` owns the in-memory tab union and `NAV` order; its group links render
after all sub-tabs, so Export will naturally follow the new 趨勢 tab. The
existing `api.listMonths()` calls `GET /api/months` and returns `MonthStat[]`
in chronological order. Each row already carries effective
`total_assets`/`liquid_assets`, with live values resolved by the backend where
applicable. The frontend has no chart dependency.

## Goals / Non-Goals

**Goals:**

- Add the page entirely through existing frontend and read-model seams.
- Render a responsive, readable two-series chart without a dependency.
- Keep absent totals distinct from zero and preserve full backend precision
  until display formatting.

**Non-Goals:**

- No backend route, financial recalculation, API schema, or migration.
- No chart library, additional cards, time-window selector, or live/frozen
  visual badge in this iteration.

## Decisions

### Reuse the existing month-list read path

`TrendView.vue` will use `usePage(() => api.listMonths())`, load on mount, and
select `(data ?? []).slice(-7)`. The endpoint's existing chronological order is
preserved; the page does not sort, aggregate, or recalculate financial values.
It maps only the selected rows into chart display data.

**Alternative considered:** a dedicated trend endpoint. Rejected because it
would duplicate the Month Book's effective-total behavior and expand the API
without adding information.

### Use a domain-specific SVG component

`TrendChart.vue` will accept the selected `MonthStat[]` and own presentation
geometry: a responsive `viewBox`, shared numeric y-scale for both series, month
x-labels, line paths, points, legend, and hover targets. Each series splits
into separate path segments at `null` values rather than converting them to
zero. Tooltip values use `fmtMoney`, with `—` for absent values.

Colors and surface styling use existing CSS variables. Hovering a month sets
the active row index; an HTML tooltip inside the relatively positioned card
avoids SVG text-layout limitations and is clamped within the card. With no
months, or no values in either series, the component shows a muted no-data
message rather than inventing a numeric scale.

**Alternative considered:** Chart.js/ECharts or a generic chart abstraction.
Rejected for this single simple chart to avoid bundle/dependency cost and
premature generalization.

### Keep layout and navigation changes local

Add `trend` to the `Tab` union, insert `{ id: 'trend', label: '趨勢' }` after
`assessment`, import `TrendView`, and add its render branch. The new view owns
its full-width card layout rather than changing the scoped grid rules in
`OverviewView.vue`. No Export-specific code change is needed because links
already render after the tab list.

### Record the new read flow and domain label

Update `docs/overview.md` with 趨勢 → `api.listMonths()` → `GET /api/months` →
Month Book effective totals, and add 趨勢 to the `docs/DATA_FLOW.md` overview
topic summary. Define 趨勢 in `GLOSSARY.md` as the recent-history view under
總覽 and synchronize the agent-facing glossary cache. No wealth-api endpoint
table change is needed because the route set is unchanged.

## Risks / Trade-offs

- [A shared scale can flatten the smaller series when totals differ greatly]
  → Keep the shared scale for truthful comparison; defer dual-axis or scale
  controls until a concrete need appears.
- [SVG labels and tooltips can crowd narrow screens] → Use a fixed aspect
  ratio with a responsive `viewBox`, only seven x-labels, and clamp tooltip
  placement to the card.
- [A month with missing totals could misleadingly connect across the gap]
  → Split the affected series path and show `—` in the tooltip.

## Migration Plan

None. Rebuild the frontend and restart the backend so the built app serves the
new view. Rollback is a source revert and rebuild; no data changes are involved.
