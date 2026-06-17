# Usage Trends

Usage Trends turns deduplicated historical usage rows into trend summaries and
depletion projections. It is a local estimate layer over structured SQLite
tables, not a new API collection path.

## Responsibilities

- Summarize recent daily token burn over fixed windows.
- Estimate active daily burn from recent history.
- Combine latest quota windows with daily usage rows.
- Estimate remaining tokens and projected empty time when enough data exists.
- Surface warnings when a projection is unavailable or low confidence.

## Non-Responsibilities

- Fetching fresh API responses.
- Parsing raw endpoint payloads.
- Persisting new tables.
- Rendering charts or choosing UI layout.
- Treating Codex plan quota as identical to public API billing.

Those belong to API collection, parsers, snapshot storage, frontend rendering,
and pricing/report modules.

## Data Sources

Current projections use:

```text
daily_usage_rows
usage_windows
```

The caller first reads a `UsageReport`, so daily rows inherit the existing
report deduplication rule: newest row per `usage_date`.

## Projection Rules

Trend windows:

```text
recent_7_days
recent_30_days
```

The active burn rate currently uses the first recent window with non-zero
average tokens per day.

Quota depletion is only token-estimated when:

```text
limit_window_seconds >= 86400
used_percent > 0
matching daily rows inside the quota window have non-zero tokens
active daily burn is available
```

Sub-day windows, such as a 5-hour window, are marked low-confidence because
daily rows are too coarse to infer token burn inside that short interval.

## Tauri Command

```text
get_usage_trends(fromDate?: string, toDate?: string)
```

Returns:

```text
generated_at_ms
sample_day_count
first_date
last_date
total_tokens
total_turns
active_daily_burn_tokens
active_daily_burn_sample_days
recent_windows
quota_projections
warnings
```

## Current Implementation

Current code lives in [trends.rs](../../src-tauri/src/trends.rs).

The report page renders this result beside the historical token chart. Future
work can persist projection snapshots or add richer charting without changing
the raw response cache.
