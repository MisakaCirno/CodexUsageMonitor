# Report Queries

Report Queries provide read-optimized summaries from the SQLite structured
tables. They are the backend contract for charts, exports, and long-term usage
reports.

## Responsibilities

- Read from structured tables instead of raw JSON.
- Deduplicate repeated daily API rows across snapshots.
- Return chart-ready daily totals.
- Return top client and model aggregates.
- Return latest quota window values from stored `wham_usage` projections.
- Return quota window history for 5-hour and 7-day used-percent trend charts.
- Return collection health stats from stored snapshots.
- Export report results as Markdown or CSV.

## Non-Responsibilities

- Fetching fresh API data.
- Parsing raw endpoint responses.
- Reprojecting older raw samples.
- Choosing chart rendering, colors, or layout.
- Calculating API-equivalent prices beyond values already projected elsewhere.

Those belong to collection, parser/projector, replay, metrics, and frontend
modules.

## Snapshot Deduplication Rule

`daily_workspace_usage` returns historical daily rows. Because the app stores a
new snapshot for every collection batch, the same `usage_date` can appear many
times over long-term use.

Collection intentionally overlaps daily ranges. The first run requests the
largest observed safe range, then later runs request a smaller recent or catch-up
range. Report queries therefore must continue to treat repeated rows as normal
cache history, not duplicates caused by corruption.

Report queries therefore treat structured daily tables as an observed history
and select the newest row per key before aggregating:

```text
daily_usage_rows
  -> latest row per usage_date

daily_client_rows
  -> latest row per usage_date + client_id

daily_model_rows
  -> latest row per usage_date + model
```

Newest means highest `snapshots.collected_at_ms`, with `snapshot_id` as a stable
tie-breaker.

## Tauri Command

```text
get_usage_report(fromDate?: string, toDate?: string, topN?: number)
get_usage_window_history(limit?: number, fromMs?: number, toMs?: number)
export_usage_report(format: "markdown" | "csv", fromDate?: string, toDate?: string, topN?: number)
save_usage_report_export(format: "markdown" | "csv", fromDate?: string, toDate?: string, topN?: number)
```

The command resolves the effective database path from SettingsStore and returns:

```text
range
snapshot_stats
latest_snapshot
latest_usage_windows
daily_totals
client_totals
model_totals
```

Date filters apply to usage dates, not snapshot collection timestamps.

`topN` applies to client and model aggregate lists and is clamped to 1-100.

`get_usage_window_history` reads cached `usage_windows` rows ordered by snapshot
collection time. `fromMs` and `toMs` optionally constrain snapshot collection
time so the overview can request the complete current 7-day service window.
Reversed `fromMs` / `toMs` values are normalized to the same effective range.
The overview first samples recent rows to derive the active 7-day fetch range
and current 5-hour zoom range, then fetches the bounded window instead of
transporting the full cache. These charts show quota window percentage movement
from `wham_usage`; they do not infer 5-hour token amounts from daily rows.

`export_usage_report` uses the same query parameters and returns:

```text
file_name
mime_type
content
```

`save_usage_report_export` writes the generated report to:

```text
Tauri app data dir/exports/
```

Report files are written through a temporary sibling file and then atomically
replaced, so interrupted writes should not leave partial Markdown or CSV files
at the final export path.

and returns:

```text
file_name
file_path
mime_type
byte_count
```

Markdown export is meant for human-readable notes and reviews. CSV export is a
single multi-section table with `section` identifying daily, client, model, and
usage window rows. CSV cells are escaped, and formula-like text cells are
prefixed with an apostrophe to reduce spreadsheet formula injection risk while
preserving signed numeric values.

Tauri export commands also attach a `UsageTrends` projection built from the
same report rows. Markdown exports include a `Usage Trends` section, while CSV
exports add `trend_window`, `quota_projection`, and `trend_warning` sections.

## Current Implementation

Current query code lives in [storage.rs](../../src-tauri/src/storage.rs).
Current export formatting code lives in
[report_export.rs](../../src-tauri/src/report_export.rs).

The read queries currently stay in `storage.rs` because they are still thin
SQLite queries over structured projection tables. Export formatting is split
out so Markdown/CSV concerns do not leak into storage reads.
