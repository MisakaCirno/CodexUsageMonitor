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

Exact derived metrics:

- 30-day token totals.
- 30-day turns and threads.
- Output-token share.
- Cached-input share.
- Aggregated client usage.
- Aggregated model activity.

Estimated metrics:

- Remaining percentage from `100 - used_percent`.
- Weekly remaining token estimate.
- API-equivalent cost estimate.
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

## Future Work

- Move current frontend calculations into a Rust `metrics` module.
- Add formula constants such as `api_equivalent_cost@1`.
- Decide which metrics are computed on read and which are persisted per
  snapshot.

