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
- Quota window charts should keep the full current 7-day service window available
  on the time axis while initializing data zoom to the current server-provided
  5-hour quota window with a small horizontal margin. The 5-hour and 7-day
  used-percent series are both rendered as lines, with the 7-day series as a
  subdued background trend and 5-hour segments as foreground dashed colored
  lines. 5-hour line segments must break between separate 5-hour quota windows.
  Each 5-hour window segment should use a distinct color from the chart palette,
  with reset-time tolerance so small server-side reset timestamp drift does not
  split a visual 5-hour segment.

Prefer adding a new adapter function over hand-writing SVG geometry for new
charts. Hand-written SVG is still acceptable for small icons or non-data
decorations, but usage trends and report charts should stay on the charting
library path.

## View Information Architecture

The frontend has five top-level views registered by `VIEW_DEFINITIONS`:

```text
overview
report
history
codexSessions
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

`codexSessions` is the local Codex conversation surface. It reads local state and
rollout JSONL to show session summaries, messages, tool/API calls, and timelines;
it is independent of the removed app-server thread-index preview.

`settings` is the local configuration and runtime inspection surface. It owns
settings form rendering, scheduler status, notification status, storage
diagnostics, and effective path/price profile inspection.

Top-level view labels and panel ids should be added to `VIEW_DEFINITIONS` before
new view-specific selectors or refresh logic are introduced.

## Future Work

- Split large frontend render sections into modules once UI behavior stabilizes.
- Add printable report surfaces.
