# Replay And Reproject

Replay/Reproject rebuilds structured snapshot data from stored raw endpoint
responses. It is the recovery path for parser upgrades and upstream response
shape changes.

## Responsibilities

- Load historical endpoint samples for a snapshot.
- Parse stored `raw_json` with current endpoint parsers.
- Recompute derived metrics with current formula and settings price profiles.
- Replace structured projection rows for the snapshot in one transaction.
- Report skipped samples when raw JSON is unavailable or invalid.

## Non-Responsibilities

- Fetching fresh API data.
- Migrating SQLite schema.
- Editing raw historical samples.
- Choosing report layout.
- Running on a schedule.

## Commands

```text
reproject_snapshot(snapshot_id)
reproject_all_snapshots(limit)
```

`reproject_all_snapshots` walks recent snapshots from SQLite and reprojects each
one independently.

## Important Behavior

Replay depends on stored raw JSON. If `save_raw_responses = false`, future
samples can still write structured projections at collection time, but they
cannot be replayed later from raw data.

Reprojection replaces these tables for the target snapshot:

```text
usage_windows
daily_usage_rows
daily_client_rows
daily_model_rows
parser_warnings
derived_metric_snapshots
```

`endpoint_samples` remain immutable collection records.

## Current Implementation

Current code lives in [replay.rs](../../src-tauri/src/replay.rs).

The History view exposes maintenance actions for the selected snapshot and for
recent snapshots in batch. The UI refreshes snapshot detail after reprojecting
and shows skipped samples, parser warnings, and replaced projection row counts.

## Future Work

- Add dry-run mode to preview parser warnings before replacing projections.
- Add replay progress events for large databases.
