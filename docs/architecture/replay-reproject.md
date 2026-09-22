# Replay And Reproject

Replay/Reproject rebuilds structured snapshot data from stored raw endpoint
responses. It is the recovery path for parser upgrades and upstream response
shape changes.

## Responsibilities

- Load historical endpoint samples for a snapshot.
- Parse stored `raw_json` with current endpoint parsers.
- Recompute derived metrics with current formula and settings price profiles.
- Replace structured projection rows for the snapshot in one transaction only
  when every projection-relevant canonical input is replayable.
- Report skipped samples when raw JSON is unavailable or invalid.
- Preserve the existing projection and report the blocking reason when replay
  inputs are incomplete.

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
cannot be replayed later from raw data. Such a request is a safe no-op: the
existing projection is retained.

Raw app-server JSONL is intentionally not persisted. A snapshot whose canonical
quota provider was app-server therefore cannot yet be faithfully rebuilt from
stored inputs, even if a Backend shadow sample exists. Reprojection preserves
that snapshot's existing rows rather than silently replacing them with a
Backend-only or empty projection. The same rule applies to cached daily inputs,
missing raw JSON, invalid JSON, unsupported parsers, and semantically unusable
responses. Samples whose original request was unsuccessful are never promoted
to replay inputs merely because their stored body happens to parse later.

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
recent snapshots in batch. Results distinguish actually replaced snapshots from
snapshots whose original projection was preserved for safety.

## Future Work

- Add dry-run mode to preview parser warnings before replacing projections.
- Add replay progress events for large databases.
- Define a versioned, privacy-reviewed sanitized app-server replay payload so
  future app-server snapshots can be reprojected without storing wire messages.
