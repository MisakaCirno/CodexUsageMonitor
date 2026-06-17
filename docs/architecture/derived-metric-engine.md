# Derived Metric Engine

The Derived Metric Engine turns parsed data into local calculations and
estimates. It should be separate from both Parser and UI.

## Responsibilities

- Calculate local metrics from parsed endpoint data.
- Version formulas that may change over time.
- Provide stable metric keys for UI, history, and reports.
- Explain whether a metric is exact, derived, or estimated.

## Non-Responsibilities

- Reading raw JSON.
- Parsing endpoint response shapes.
- Sending requests.
- Storing raw samples.
- Choosing chart colors, labels, or layout.

## Candidate Metrics

Current exact derived metrics:

- 30-day token totals.
- 30-day turns and threads.
- Output-token share.
- Cached-input share.
- Aggregated client usage.
- Aggregated model activity.

Current estimated metrics:

- Remaining percentage from `100 - used_percent`.
- Weekly remaining token estimate.
- API-equivalent cost estimate using SettingsStore price profiles.
- Structured usage estimate summary with confidence, warnings, quota windows,
  weekly token quota, active API-equivalent cost, and threshold alerts.

Future estimated metrics:

- Future 5-hour token estimate after enough snapshots exist.

## Formula Versioning

Every persisted derived metric should carry:

```text
formula_name
formula_version
metric_key
metric_value_json
```

If a formula changes, increment the version instead of silently changing old
metric meaning.

Current formula set version: `3`.

Formula versions:

```text
token_totals = 1
share_percent = 1
remaining_percent = 1
weekly_remaining_tokens = 2
api_equivalent_cost = 2
usage_estimate = 2
```

`weekly_remaining_tokens` version 2 applies SettingsStore `weekly_quota`:

```text
enabled
min_observed_tokens
fallback_total_tokens
```

When enough observed weekly tokens and API `used_percent` are available, the
estimate source is `api_used_percent`. If the observed token count is below the
configured minimum and `fallback_total_tokens` is set, the source is
`settings_fallback_total_tokens` with lower confidence.

`api_equivalent_cost` version 2 marks the active price profile and sorts it
first, so UI summaries do not have to guess which profile is selected.

`usage_estimate` version 2 includes threshold alerts. Alert thresholds come from
SettingsStore `usage_alerts`:

```text
enabled
primary_remaining_percent_warning
secondary_remaining_percent_warning
estimate_unavailable_warning
```

## Current Implementation

Current code lives in [metrics.rs](../../src-tauri/src/metrics.rs).

`DerivedDashboardMetrics` currently returns:

```text
formula_set_version
recent_window_days
formula_versions
recent_totals
all_totals
output_share_percent
cached_input_share_percent
clients
models
remaining
costs
usage_estimate
```

The frontend consumes these values directly and keeps only chart geometry and
display formatting in TypeScript.

## Future Work

- Add chart/report query APIs that can read persisted metric snapshots.
- Add metric replay when formula versions change.
- Add 5-hour token estimate after enough local snapshots exist.
