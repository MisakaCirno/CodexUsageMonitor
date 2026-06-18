# Collection Plan

Collection Plan decides how much historical data to request during a collection
run. It sits between Settings/Storage and the API Client.

## Responsibilities

- Inspect local structured history when choosing request ranges.
- Keep endpoint-specific API limits close to the collection code.
- Prefer small incremental requests after the first backfill.
- Preserve enough overlap to let newer endpoint rows replace older cached rows.

## Non-Responsibilities

- Sending HTTP requests.
- Parsing endpoint responses.
- Writing snapshots.
- Rendering charts or reports.
- Discovering new endpoints.

## `daily_workspace_usage` Policy

`daily_workspace_usage` accepts:

```text
start_date=YYYY-MM-DD
end_date=YYYY-MM-DD
```

The 2026-06-18 probe showed that `start` / `end` are ignored, no params return
31 days, a 364-day date diff succeeds, and a 365-day date diff returns HTTP 400.
`end_date` is treated as an exclusive upper bound for completed daily rows.

Current strategy:

- Empty local `daily_usage_rows`: request a 364-day initial backfill.
- Existing local history: request at least the last 5 completed days.
- Existing history with a collection gap: request from one day before the
  newest local `usage_date`.
- Very large gaps are clamped to the 364-day server-safe window.

The structured daily tables deduplicate repeated rows by choosing the newest
snapshot per `usage_date`, so overlapping refresh windows are intentional.

This policy is for normal lightweight collection. Manual long-range backfill is
owned by [History Sync](./history-sync.md), which can walk backward through
multiple 364-day windows.

## Current Implementation

Current planning code lives in
[collection_plan.rs](../../src-tauri/src/collection_plan.rs).

The plan reads local bounds through
[storage.rs](../../src-tauri/src/storage.rs) and sends the chosen query URL
through [api_client.rs](../../src-tauri/src/api_client.rs).
