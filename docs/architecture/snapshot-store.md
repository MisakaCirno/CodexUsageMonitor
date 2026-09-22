# Snapshot Store

The Snapshot Store persists every collection batch and every raw endpoint
response. This is the foundation for history, reports, and parser reprocessing.

## Responsibilities

- Create one snapshot per collection batch.
- Store every endpoint sample as immutable raw data.
- Preserve endpoint metadata at collection time.
- Store parser warnings.
- Store structured parsed rows after parsing succeeds.
- Expose query APIs for history views and reports.

## Non-Responsibilities

- Sending requests.
- Parsing raw JSON.
- Calculating formulas.
- Choosing chart layout.

## Planned Tables

The schema draft is in [storage-schema.sql](./storage-schema.sql).

Runtime schema v7 currently creates and writes:

- `snapshots`
- `endpoint_samples`
- `collection_runs`
- `usage_windows`
- `daily_usage_rows`
- `daily_client_rows`
- `daily_model_rows`
- `parser_warnings`
- `derived_metric_snapshots`
- `codex_thread_rollup_cache`
- `subscription_periods`
- `snapshot_capability_provenance`

## Storage Strategy

Store both forms:

- Raw JSON: the immutable fact source.
- Structured rows: query-friendly product data.

This allows the app to reparse historical samples when upstream responses drift
or parser versions improve.

## Current Implementation

Current code lives in [storage.rs](../../src-tauri/src/storage.rs).

Implemented in v1:

- Resolve database path in the Tauri app data directory.
- Allow development override through `CODEX_USAGE_MONITOR_DB_PATH`.
- Initialize SQLite schema for `snapshots` and `endpoint_samples`.
- Write one snapshot per `refresh_dashboard` call.
- Write one endpoint sample per collected endpoint.
- Preserve raw JSON as text.
- Expose minimal query commands:
  - `list_snapshots`
  - `get_snapshot_detail`

Implemented in v2:

- Initialize SQLite schema for structured parser and derived metric tables.
- Write structured projection rows in the same transaction as raw samples.
- Store parser warnings.
- Store selected derived metric snapshots with formula versions.

Implemented after v2:

- Route schema initialization through [Schema Migrations](./schema-migrations.md).
- Migrate empty and v1 databases to the latest supported version.
- Reject databases with a newer unsupported SQLite `user_version`.
- Add `collection_runs` in schema v3.
- Accept v4 as a compatibility marker for pre-release databases that were
  already stamped v4.
- Replace structured projection rows for Replay/Reproject.
- Expose [Report Queries](./report-queries.md) backed by structured tables.
- Prune old snapshots and collection run logs after collection according to
  `history_retention_days`.
- Expose [Storage Diagnostics](./storage-diagnostics.md) for database file
  size, schema version, table counts, and raw response volume.
- Add local thread-rollup caching in schema v5.
- Add calibrated subscription periods in schema v6.
- Add capability-level provider, fallback, supplement, and shadow-comparison
  provenance in schema v7 without inventing provenance for older snapshots.

Dashboard refresh is not blocked by storage failure. If writing fails, the
dashboard still returns live API data and includes `storageError`.

## Future Work

- Add explicit prune result history if users need to audit cleanup decisions.
