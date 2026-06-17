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

## Tauri Commands

```text
list_collection_runs
```

The command returns recent records ordered by `started_at_ms` descending.

## Current Implementation

Current storage code lives in [storage.rs](../../src-tauri/src/storage.rs).
Current scheduler write integration lives in
[scheduler.rs](../../src-tauri/src/scheduler.rs).
