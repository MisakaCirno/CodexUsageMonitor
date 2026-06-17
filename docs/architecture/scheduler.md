# Background Scheduler

The Background Scheduler owns periodic collection in the running Tauri app. It
does not collect data itself; it calls the same dashboard collection path used
by manual refresh so snapshots, parsing, metrics, and storage stay identical.

## Responsibilities

- Keep in-memory scheduler runtime state for the current app session.
- Start periodic collection from saved settings on app startup.
- Restart or stop the interval when settings are saved.
- Expose Tauri commands for status, start, stop, and run-now actions.
- Prevent overlapping scheduled/manual scheduler runs.
- Write collection run logs for started and finished collection attempts.
- Mark unfinished collection run logs from a previous app session as abandoned
  on startup.

## Non-Responsibilities

- Reading Codex OAuth credentials.
- Sending endpoint requests directly.
- Parsing endpoint responses.
- Writing snapshots or structured projection rows directly.
- Owning the collection run log schema.
- Rendering tray, settings, or status UI.
- Persisting scheduler runtime state across app restarts.

Those belong to the credential, collection, storage, and frontend modules.

## Settings

```text
auto_refresh_enabled
collect_on_startup
auto_refresh_interval_minutes
```

`auto_refresh_enabled` controls whether the scheduler starts at app launch and
whether saving settings keeps a scheduler running.

`collect_on_startup` controls only the startup path. Saving settings with auto
refresh enabled restarts the interval without immediately collecting.

`auto_refresh_interval_minutes` is clamped to 1-1440 minutes by SettingsStore
and by the scheduler before use.

## Tauri Commands

```text
scheduler_status
start_scheduler
stop_scheduler
run_scheduler_now
```

`scheduler_status` returns the current in-memory runtime status:

```text
enabled
running
generation
interval_minutes
run_count
last_started_at_ms
last_finished_at_ms
next_run_at_ms
last_success
last_snapshot_id
last_error
consecutive_failure_count
recovered_unfinished_run_count
last_recovery_error
```

`start_scheduler` loads saved settings and starts the scheduler if
`auto_refresh_enabled` is true. It also performs an immediate collection for a
manual start.

`stop_scheduler` disables future scheduled runs. In-flight collection is not
cancelled.

`run_scheduler_now` performs one collection through the scheduler guard. It can
be used by a tray menu or debug UI without enabling the periodic loop.

Each accepted collection attempt writes a `collection_runs` record. The trigger
is one of:

```text
manual
manual_start
startup
scheduled
```

## Runtime Model

The scheduler uses a generation counter. Every start or stop increments the
generation. Running loops exit when their generation no longer matches current
state, which lets interval changes replace older loops without cross-thread
cancellation handles.

Collection result status is derived from the dashboard collection result:

- `success = true` only when both core endpoints succeed and no storage error is
  reported.
- `last_snapshot_id` is copied from the saved dashboard snapshot when storage
  succeeds.
- `last_error` stores collection or storage error text for the latest run.
- `consecutive_failure_count` increments for failed runs and resets to zero
  after a successful run.

Run log write failures are intentionally ignored by the scheduler so observability
does not block the primary collection path.

On startup, the scheduler asks storage to mark any `collection_runs` rows with a
missing `finished_at_ms` as failed. This handles app crashes, forced process
termination, or machine shutdown during collection. The recovery only runs when
the effective database file already exists, so a fresh app launch does not create
a database just for recovery bookkeeping.

## Current Implementation

Current code lives in [scheduler.rs](../../src-tauri/src/scheduler.rs).
