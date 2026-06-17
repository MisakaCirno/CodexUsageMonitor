# Snapshot Store

The Snapshot Store will persist every collection batch and every raw endpoint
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

Primary tables:

- `snapshots`
- `endpoint_samples`
- `usage_windows`
- `daily_usage_rows`
- `daily_client_rows`
- `daily_model_rows`
- `parser_warnings`
- `derived_metric_snapshots`

## Storage Strategy

Store both forms:

- Raw JSON: the immutable fact source.
- Structured rows: query-friendly product data.

This allows the app to reparse historical samples when upstream responses drift
or parser versions improve.

## Future Work

- Choose SQLite implementation approach:
  - Rust `rusqlite`
  - Tauri SQL plugin
- Add migrations with schema version tracking.
- Implement write path for raw `endpoint_samples` first.
- Add structured table writes only after parser output is stable.

