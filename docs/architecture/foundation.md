# Codex Usage Monitor Foundation

This document defines the backend foundation before investing more in UI. The
goal is to make collection, storage, parsing, and derived metrics traceable over
time, even if upstream response shapes change.

## Goals

- Collect Codex usage data through locally available ChatGPT OAuth credentials.
- Store every endpoint response as an immutable raw sample.
- Parse important fields into structured records for charts, tables, reports,
  and filtering.
- Version parsers and formulas so historical data can be reprocessed later.
- Keep UI replaceable: views consume stable backend models, not ad hoc raw JSON.

## Current Core Endpoints

| Key | Method | URL | Purpose | Parser |
| --- | --- | --- | --- | --- |
| `wham_usage` | `GET` | `https://chatgpt.com/backend-api/wham/usage` | Quota windows and reset timing | `wham_usage@1` |
| `daily_workspace_usage` | `GET` | `https://chatgpt.com/backend-api/wham/analytics/daily-workspace-usage-counts` | Daily usage totals, clients, models | `daily_workspace_usage@1` |

Other probed endpoints remain documented under `docs/request-analysis`, but
these two are the product-critical collection set for now.

## Backend Modules

```text
SettingsStore
  -> reads and writes user configuration
  -> resolves effective auth and database paths
  -> feeds scheduler, collection, and metric settings

BackgroundScheduler
  -> starts periodic collection from saved settings
  -> calls the same dashboard collection path as manual refresh
  -> reports in-memory scheduler status for tray or settings UI

CredentialProvider
  -> reads Codex auth.json
  -> validates auth mode and account id

EndpointRegistry
  -> declares which endpoints exist
  -> provides key, method, URL, timeout, auth requirement, parser version

ApiClient
  -> sends authenticated requests
  -> returns endpoint samples with status, duration, raw JSON, error

SnapshotStore
  -> creates one snapshot per collection batch
  -> stores raw endpoint samples
  -> stores parsed rows and derived metric snapshots

SchemaMigrations
  -> upgrades SQLite user_version in order
  -> rejects newer unsupported database versions

Parser
  -> turns raw JSON into structured rows
  -> emits warnings instead of failing hard on missing optional fields

SnapshotProjector
  -> maps parsed data into durable structured tables
  -> maps parser warnings and derived metrics into versioned records

ReplayReproject
  -> reparses stored raw JSON with current parsers
  -> replaces structured projection rows for historical snapshots

DerivedMetricEngine
  -> computes local metrics from parsed rows
  -> owns formula versions for estimates and price conversions

ReportQueries
  -> reads structured SQLite rows for chart and report summaries
  -> deduplicates repeated daily API rows across snapshots before aggregation
```

## Data Flow

```text
Codex auth.json
  -> SettingsStore
  -> BackgroundScheduler or Manual Refresh
  -> CredentialProvider
  -> EndpointRegistry
  -> ApiClient
  -> Snapshot + Endpoint Samples
  -> Parser
  -> Derived Metrics
  -> SnapshotProjector
  -> Structured Usage Rows + Metric Snapshots
  -> ReportQueries
  -> UI / History / Reports
```

## Storage Model

The storage strategy is hybrid:

- Raw responses are stored exactly once as facts.
- Important fields are normalized into structured tables.
- Derived metrics are either computed on read or saved with a formula version
  when snapshot-level reproducibility matters.

### `snapshots`

One row per collection batch.

| Column | Type | Notes |
| --- | --- | --- |
| `id` | text | UUID or monotonic id |
| `collected_at_ms` | integer | Local collection time |
| `account_id` | text nullable | From Codex OAuth credentials |
| `credential_status` | text | `valid`, `expired`, etc. |
| `overall_status` | text | `success`, `partial_failure`, `failure` |
| `created_at_ms` | integer | Insert time |

### `endpoint_samples`

One row per endpoint per snapshot.

| Column | Type | Notes |
| --- | --- | --- |
| `id` | text | UUID or monotonic id |
| `snapshot_id` | text | References `snapshots.id` |
| `endpoint_key` | text | Example: `wham_usage` |
| `method` | text | Example: `GET` |
| `url` | text | Full endpoint URL at collection time |
| `status_code` | integer nullable | HTTP status |
| `duration_ms` | integer | Request duration |
| `ok` | integer | Boolean stored as 0/1 |
| `raw_json` | text nullable | Full JSON response |
| `error` | text nullable | Network, auth, or parse error |
| `parser_name` | text | Parser selected by registry |
| `parser_version` | integer | Parser version selected by registry |
| `schema_hash` | text nullable | Hash of observed top-level shape |
| `collected_at_ms` | integer | Copied from snapshot for easier queries |

### `usage_windows`

Parsed from `wham_usage`.

| Column | Type | Notes |
| --- | --- | --- |
| `snapshot_id` | text | References `snapshots.id` |
| `endpoint_sample_id` | text | References `endpoint_samples.id` |
| `window_key` | text | `primary` or `secondary` |
| `used_percent` | real nullable | Direct API field |
| `limit_window_seconds` | integer nullable | Direct API field |
| `reset_at` | integer nullable | Direct API field |
| `reset_at_ms` | integer nullable | Normalized from API epoch |
| `reset_after_seconds` | integer nullable | Direct API field when present |
| `parser_version` | integer | Parser version used |

### `daily_usage_rows`

Parsed from `daily_workspace_usage`.

| Column | Type | Notes |
| --- | --- | --- |
| `snapshot_id` | text | References `snapshots.id` |
| `endpoint_sample_id` | text | References `endpoint_samples.id` |
| `usage_date` | text | `YYYY-MM-DD` |
| `users` | integer | Direct API field |
| `threads` | integer | Direct API field |
| `turns` | integer | Direct API field |
| `credits` | real | Direct API field |
| `uncached_text_input_tokens` | integer | Direct API field |
| `cached_text_input_tokens` | integer | Direct API field |
| `text_output_tokens` | integer | Direct API field |
| `text_total_tokens` | integer | Direct API field |
| `parser_version` | integer | Parser version used |

### `daily_client_rows` and `daily_model_rows`

Parsed from `daily_workspace_usage.data[].clients[]` and
`daily_workspace_usage.data[].models[]`.

These tables mirror the direct API fields and keep `snapshot_id`,
`endpoint_sample_id`, `usage_date`, and `parser_version` for traceability.

### `derived_metric_snapshots`

Optional table for metrics that must be reproducible exactly as seen at the
time.

| Column | Type | Notes |
| --- | --- | --- |
| `snapshot_id` | text | References `snapshots.id` |
| `metric_key` | text | Example: `weekly_remaining_tokens_estimate` |
| `metric_value_json` | text | Flexible typed value |
| `formula_name` | text | Example: `weekly_remaining_tokens` |
| `formula_version` | integer | Algorithm version |
| `created_at_ms` | integer | Insert time |

## Versioning

Parser versions belong to endpoint parsing:

```text
wham_usage@1
daily_workspace_usage@1
```

Formula versions belong to local calculations:

```text
token_totals@1
remaining_percent@1
weekly_remaining_tokens@1
api_equivalent_cost@1
```

When an upstream response changes, add a parser version and keep old versions
available long enough to reprocess historical raw JSON.

When a local estimate changes, add a formula version. Do not silently reinterpret
old saved estimates.

Settings versions belong to user configuration:

```text
settings_schema@1
```

Settings changes should not mutate raw historical samples. They may affect new
collection, report queries, or derived estimates depending on the setting.

## Missing Fields and Shape Changes

Parsers should prefer warnings over hard failure:

- Missing required fields: store raw sample, mark parsed output incomplete, emit
  parser warning.
- Missing optional fields: store available fields, emit parser warning.
- New unknown fields: keep them in `raw_json`; structured tables can ignore them
  until the product needs them.

This keeps collection useful even when ChatGPT backend responses drift.

## Initial Build Order

1. Extract endpoint definitions into an `EndpointRegistry`.
2. Route dashboard collection through the registry.
3. Add parser metadata constants and parser warning types.
4. Add storage schema document and `SnapshotStore` interface.
5. Add SQLite implementation for raw snapshots.
6. Add structured parsed tables.
7. Add `SnapshotProjector`.
8. Add history view backed by stored snapshots.
9. Add `SettingsStore`.
10. Add `SchemaMigrations`.
11. Add `ReplayReproject`.
12. Add `BackgroundScheduler`.
13. Add DB-backed `ReportQueries`.
