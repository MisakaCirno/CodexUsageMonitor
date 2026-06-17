# Collection Run Log

The Collection Run Log records the lifecycle of scheduler-driven collection
attempts. It complements snapshots: snapshots store collected data, while run
logs store whether a collection task started, finished, succeeded, and which
snapshot it produced.

## Responsibilities

- Persist collection run start records before scheduler collection begins.
- Persist finish status after collection returns.
- Store the trigger source for each run.
- Keep errors visible even when no successful snapshot was produced.
- Expose recent run records through a Tauri command for later UI/reporting.
- Prune old run records with the same `history_retention_days` cutoff used by
  snapshot history.
- Recover unfinished records left by a previous app session.

## Non-Responsibilities

- Storing endpoint raw responses.
- Parsing API responses.
- Deriving quota metrics.
- Scheduling the next run.
- Retrying failed collection attempts.

Those belong to SnapshotStore, parser/projector modules, metric modules, and
BackgroundScheduler.

## Table

```text
collection_runs
  id
  trigger
  started_at_ms
  finished_at_ms
  success
  snapshot_id
  error
  created_at_ms
```

`trigger` currently uses:

```text
manual
manual_start
startup
scheduled
```

`snapshot_id` is nullable because failed collection attempts may not produce a
snapshot.

`finished_at_ms`, `success`, and `error` are nullable while a run is in progress.
If the app exits before a run finishes, startup recovery updates the row with:

```text
finished_at_ms = startup recovery time
success = false
snapshot_id = NULL
error = "Collection run was left unfinished by a previous app session."
```

## Tauri Commands

```text
list_collection_runs
```

The command returns recent records ordered by `started_at_ms` descending.
The History view renders these records with run ids, start/finish timestamps,
status, duration, linked snapshot ids, and expandable error detail.

## Retention

Collection run logs are history records and follow the app-level
`history_retention_days` setting. The cutoff is based on `started_at_ms`.

When an old snapshot is pruned, SQLite clears any remaining `snapshot_id`
references through `ON DELETE SET NULL`. The retention path then also deletes
old `collection_runs`, so long-running installs do not keep unbounded scheduler
history.

## Current Implementation

Current storage code lives in [storage.rs](../../src-tauri/src/storage.rs).
Current scheduler write integration lives in
[scheduler.rs](../../src-tauri/src/scheduler.rs).
