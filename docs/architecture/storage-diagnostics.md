# Storage Diagnostics

Storage Diagnostics exposes read-only maintenance facts about the local SQLite
history database. It is meant for long-running portable desktop runs where file
growth, raw response storage, and schema health need to be visible without
opening the database manually.

## Responsibilities

- Resolve the effective database path through SettingsStore.
- Open and migrate the database through the same path used by SnapshotStore.
- Report SQLite `user_version` and the latest supported schema version.
- Report database file size.
- Report row counts for planned storage tables.
- Report stored raw response count and total raw JSON character count.
- Report latest snapshot and collection run timestamps.

## Non-Responsibilities

- Deleting data.
- Exporting or backing up the database.
- Running `VACUUM` or other SQLite maintenance writes.
- Explaining endpoint response semantics.
- Reprojecting snapshots after parser changes.

Those belong to retention cleanup, future export/backup features, request
analysis docs, and Replay/Reproject.

## Tauri Command

```text
storage_maintenance_status
```

The command loads saved settings, resolves the effective SQLite path, initializes
the schema if needed, and returns:

```text
database_path
existed_before_open
file_size_bytes
schema_version
latest_schema_version
table_counts[]
raw_response_count
raw_response_chars
latest_snapshot_collected_at_ms
latest_collection_run_started_at_ms
```

## UI

The Settings view renders diagnostics under the resolved path and price profile
section. This keeps operational details near the database path override and
history retention setting.
