# Schema Migrations

Schema Migrations own SQLite database upgrades. They replace ad hoc
`CREATE TABLE IF NOT EXISTS` initialization as the source of schema version
truth.

## Responsibilities

- Read SQLite `PRAGMA user_version`.
- Reject databases newer than the app supports.
- Apply migrations in version order.
- Keep migration SQL idempotent where practical.
- Set `user_version` after each successful migration step.
- Provide tests for empty, old, and too-new databases.

## Non-Responsibilities

- Writing snapshots.
- Projecting parsed responses.
- Replaying raw samples.
- Pruning old data.
- Choosing report queries.

## Current Versions

```text
v0 -> v1
  snapshots
  endpoint_samples

v1 -> v2
  usage_windows
  daily_usage_rows
  daily_client_rows
  daily_model_rows
  parser_warnings
  derived_metric_snapshots

v2 -> v3
  collection_runs

v3 -> v4
  compatibility marker for pre-release databases that were already stamped v4
  no runtime table changes

v4 -> v5
  codex_thread_rollup_cache

v5 -> v6
  subscription_periods

v6 -> v7
  snapshot_capability_provenance

v7 -> v8
  codex_usage_ledger_cache
  codex_thread_rollup_cache_v2
```

The current latest schema version is `8`.

## Runtime Rule

Every storage entry point calls migration before querying or writing:

```text
open database
  -> migrations::migrate
  -> query/write
```

This keeps first-run databases and older user databases on the same path.

## Current Implementation

Current code lives in [migrations.rs](../../src-tauri/src/migrations.rs).

## Future Work

- Add migration dry-run diagnostics.
- Add backup-before-migration for destructive future migrations.
- Add integrity checks for foreign-key consistency.
