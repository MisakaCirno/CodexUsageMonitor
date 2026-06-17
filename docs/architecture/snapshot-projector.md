# Snapshot Projector

The Snapshot Projector converts parser output and derived metrics into durable
SQLite rows. It is the bridge between immutable raw endpoint samples and
query-friendly history/report data.

## Responsibilities

- Project `wham_usage` parser output into `usage_windows`.
- Project `daily_workspace_usage` parser output into:
  - `daily_usage_rows`
  - `daily_client_rows`
  - `daily_model_rows`
- Persist parser warnings into `parser_warnings`.
- Persist selected derived metrics into `derived_metric_snapshots`.
- Keep parser and formula versions attached to projected records.

## Non-Responsibilities

- Sending HTTP requests.
- Reading OAuth credentials.
- Parsing raw JSON directly.
- Defining metric formulas.
- Choosing frontend chart layout.

## Inputs

```text
snapshot_id
collected_at_ms
endpoint sample ids
ParsedEndpointData
ParserWarning[]
DerivedDashboardMetrics
```

Endpoint sample ids are generated before projection so structured rows can point
back to the exact raw response that produced them.

## Outputs

The projector returns a `NewSnapshotProjection` value. `SnapshotStore` writes it
inside the same transaction as `snapshots` and `endpoint_samples`.

```text
SnapshotStore transaction
  -> snapshots
  -> endpoint_samples
  -> usage_windows
  -> daily_usage_rows
  -> daily_client_rows
  -> daily_model_rows
  -> parser_warnings
  -> derived_metric_snapshots
```

If projection serialization fails, the dashboard still has live data, but the
storage write is skipped and `storageError` explains why.

## Versioning

Projected parser rows carry `parser_version`.

Projected derived metrics carry:

```text
metric_key
metric_value_json
formula_name
formula_version
```

This lets the app keep old interpretations stable while allowing future parser
or formula versions to reprocess raw samples.

## Current Implementation

Current code lives in [projector.rs](../../src-tauri/src/projector.rs).

Implemented in v2:

- Project quota windows.
- Project daily totals, client rows, and model rows.
- Project parser warnings.
- Project selected dashboard metrics:
  - `recent_totals`
  - `all_totals`
  - `output_share_percent`
  - `cached_input_share_percent`
  - `remaining`
  - `weekly_remaining_tokens`
  - `api_equivalent_costs`
  - `usage_estimate`
  - `formula_set`

Replay/Reproject can call the projector again for historical samples when raw
JSON is available.

## Future Work

- Add query APIs that feed charts from structured tables instead of only the
  latest API response.
- Add schema hashing for endpoint samples.
