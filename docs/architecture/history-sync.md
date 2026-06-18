# History Sync

History Sync manages local `daily_workspace_usage` cache coverage and manual
backfill.

## Responsibilities

- Report local daily cache coverage from structured SQLite rows.
- Show the next safe historical request window.
- Run manual backfill requests in 364-day slices.
- Persist every backfill response as a normal snapshot and endpoint sample.
- Record manual backfill runs in `collection_runs`.

## Non-Responsibilities

- Normal lightweight dashboard refresh scheduling.
- Endpoint discovery.
- Parser version migration.
- Report aggregation rules.
- Long-running background job orchestration with cancellation.

## Coverage Status

`get_history_sync_status` returns:

- `row_count`
- `observed_day_count`
- `first_usage_date`
- `latest_usage_date`
- `latest_completed_usage_date`
- `calendar_span_days`
- `calendar_gap_ranges`
- `next_backfill_range`

`calendar_gap_ranges` are only calendar empty ranges between observed API rows.
They are not guaranteed collection gaps because `daily_workspace_usage` may omit
days with zero usage.

## Manual Backfill

`run_history_backfill(maxWindows?: number)` walks backward from the earliest
local daily row. If there is no local daily history, it starts with the latest
364-day safe window ending today.

For each window:

1. Build a `daily_workspace_usage` URL with `start_date` and `end_date`.
2. Request the endpoint with Codex OAuth.
3. Store the raw response as an endpoint sample when raw storage is enabled.
4. Project daily rows, client rows, model rows, parser warnings, and derived
   metrics into the same snapshot schema used by normal collection.
5. Stop when a successful window returns zero rows or when a request/storage
   error occurs.

The default frontend action requests at most 4 windows. Backend validation
clamps the command to 1-20 windows.

## Current Implementation

Backend code lives in [history_sync.rs](../../src-tauri/src/history_sync.rs).

The history page in [main.ts](../../src/main.ts) displays cache coverage and
offers a manual "向前回填" action.
