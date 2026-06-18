# Frontend Boundary

The frontend should display stable backend models and perform only lightweight
view adaptation. It should not understand upstream raw JSON response paths.

## Responsibilities

- Render dashboard, history, settings, and report views.
- Adapt backend domain models into UI-friendly rows.
- Adapt chart-ready rows into chart options, ordering, and display formatting.
- Show parser warnings and collection errors clearly.
- Keep API-returned, visualized, derived, and estimated data visually distinct.

## Non-Responsibilities

- Reading OAuth credentials.
- Sending ChatGPT backend requests directly.
- Parsing raw endpoint JSON.
- Persisting raw samples.
- Owning formula definitions for durable metrics.

## Current Boundary

The frontend currently consumes:

```text
DashboardResult
  usage.parsedResponse
  dailyWorkspace.parsedResponse
  derivedMetrics
  parserWarnings

SnapshotSummary[]
SnapshotDetail

UsageReport
  dailyTotals
  clientTotals
  modelTotals
  latestUsageWindows
  snapshotStats

UsageTrends
  recentWindows
  quotaProjections
  warnings

SchedulerStatus
NotificationStatus
StorageMaintenanceStatus
```

Dashboard-level derived metrics such as 30-day totals, shares, aggregated
clients/models, remaining estimates, and API-equivalent cost now come from
`DerivedMetricEngine`.

## UI Classification

The UI should keep these categories separate:

- API direct fields.
- API data visualization.
- Local derived metrics.
- Local estimates.

This prevents users from confusing upstream facts with local interpretation.

## Charting Boundary

Charts use Apache ECharts through a thin local adapter in `src/main.ts`.
Frontend code should keep business calculations outside chart options:

- Backend and storage modules produce durable rows and metrics.
- View code selects the visible range and labels.
- Chart adapter functions convert rows into ECharts options.
- ECharts owns geometry, hover emphasis, tooltip behavior, legends, time axes,
  and data zoom.
- Quota window charts should use the current server-provided 7-day quota window
  as the shared time domain. The 7-day series is rendered as a line, while 5-hour
  samples inside that same window are rendered as colored points by their 5-hour
  reset period. Samples outside the current 7-day window belong to prior quota
  cycles and should stay in the history/cache inspection surfaces.

Prefer adding a new adapter function over hand-writing SVG geometry for new
charts. Hand-written SVG is still acceptable for small icons or non-data
decorations, but usage trends and report charts should stay on the charting
library path.

## View Information Architecture

The frontend has four top-level views registered by `VIEW_DEFINITIONS`:

```text
overview
report
history
settings
```

`overview` is the live collection surface. It shows direct API response fields,
current parser health, daily charts from the latest response, derived metrics,
cost estimates, and remaining quota estimates.

`report` is the historical analysis surface. It reads deduplicated SQLite
report rows, renders daily trends, top clients/models, latest quota windows, and
local depletion projections. Markdown and CSV export commands use the same
report row set plus `UsageTrends`.

`history` is the cache inspection surface. It shows snapshot lists, collection
run logs, endpoint raw samples, structured projections, parser warnings, and
derived metric snapshots.

`settings` is the local configuration and runtime inspection surface. It owns
settings form rendering, scheduler status, notification status, storage
diagnostics, and effective path/price profile inspection.

Top-level view labels and panel ids should be added to `VIEW_DEFINITIONS` before
new view-specific selectors or refresh logic are introduced.

## Future Work

- Split large frontend render sections into modules once UI behavior stabilizes.
- Add printable report surfaces.
