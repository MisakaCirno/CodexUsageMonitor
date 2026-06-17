# Frontend Boundary

The frontend should display stable backend models and perform only lightweight
view adaptation. It should not understand upstream raw JSON response paths.

## Responsibilities

- Render dashboard, history, settings, and report views.
- Adapt backend domain models into UI-friendly rows.
- Calculate chart geometry, ordering, and display formatting.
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
  parserWarnings
```

It still computes local dashboard metrics such as 30-day totals, shares, and
cost estimates. Those should move into `DerivedMetricEngine` next.

## UI Classification

The UI should keep these categories separate:

- API direct fields.
- API data visualization.
- Local derived metrics.
- Local estimates.

This prevents users from confusing upstream facts with local interpretation.

## Future Work

- Replace frontend metric calculations with backend derived metrics.
- Add a history page backed by `SnapshotStore`.
- Add parser warning surfaces for endpoint shape drift.

