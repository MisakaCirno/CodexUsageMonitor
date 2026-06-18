# daily_workspace_usage

## Request

- Key: `daily_workspace_usage`
- Method: `GET`
- Path: `/backend-api/wham/analytics/daily-workspace-usage-counts`
- Auth: ChatGPT OAuth bearer token plus `ChatGPT-Account-Id`
- Source: browser-observed reference
- Probe status: HTTP 200, JSON object, about 39 KB

## Date Range Query

Probed on 2026-06-18 with local Codex OAuth credentials.

Supported query parameters:

```text
start_date=YYYY-MM-DD
end_date=YYYY-MM-DD
```

Observed behavior:

- `start_date` / `end_date` are honored.
- `start` / `end` are ignored and return the default window.
- No query params return the default 31-day response.
- `end_date` behaves like an exclusive upper bound for completed daily rows.
- Asking through tomorrow did not return the current day in the probe; the
  latest returned row was still the previous completed day.
- A 364-day date diff succeeds.
- A 365-day date diff returns HTTP 400:

```json
{"detail":"Date range must be between 1 and 365 days."}
```

Probe summary:

| Query | HTTP | Rows | First date | Last date |
| --- | ---: | ---: | --- | --- |
| none | 200 | 31 | 2026-05-18 | 2026-06-17 |
| `start_date=2026-06-11&end_date=2026-06-18` | 200 | 7 | 2026-06-11 | 2026-06-17 |
| `start=2026-06-11&end=2026-06-18` | 200 | 31 | 2026-05-18 | 2026-06-17 |
| `start_date=2025-06-19&end_date=2026-06-18` | 200 | 70 | 2026-03-19 | 2026-06-17 |
| `start_date=2025-06-18&end_date=2026-06-18` | 400 | 0 | - | - |

The 70-row result means this account only had visible data from 2026-03-19 in
that probe. It does not prove a global server retention limit.

## Response Shape

Top-level fields observed:

- `data`
- `group_by`

`data` is an array of daily rows. Each row contains:

- `date`
- `totals`
- `clients`
- `models`

`totals` contains:

- `users`
- `threads`
- `turns`
- `credits`
- `uncached_text_input_tokens`
- `cached_text_input_tokens`
- `text_output_tokens`
- `text_total_tokens`

`clients[]` contains per-client counts and token totals:

- `client_id`
- `users`, `threads`, `turns`, `credits`
- `uncached_text_input_tokens`
- `cached_text_input_tokens`
- `text_output_tokens`
- `text_total_tokens`

`models[]` contains per-model activity:

- `model`
- `credits`
- `users`
- `threads`
- `turns`

## What The Data Means

This endpoint is the main daily analytics feed. It can answer how many turns,
threads, credits, and tokens were used each day, broken down by client and model.

It is better for usage history than `wham_usage`, because it already aggregates
by day. It is worse for live tray quota, because it does not contain current
reset-window percentages.

## Sensitivity

- Contains account identifiers: not observed in body
- Contains user identifiers: not observed in body
- Contains email/name: not observed
- Contains detailed usage history: yes
- Safe to store raw: no

## Product Value

- Tray quota: not needed
- History chart: high value
- Optional analytics: high value
- Debug only: no

## Storage Recommendation

Store normalized daily rows:

- date
- totals
- per-client aggregates
- per-model aggregates

Raw body storage is unnecessary once normalized.

## App Collection Policy

Codex Usage Monitor requests this endpoint with `start_date` and `end_date`.

- If local `daily_usage_rows` is empty, request a 364-day backfill window.
- If local history exists, request at least the last 5 completed days.
- If the newest local row is older than 5 days, widen the range from one day
  before the newest local row so collection gaps can be filled.
- Never request more than the observed 364-day safe window in a single call.

The actual request URL, including query params, is stored in
`endpoint_samples.url` for auditability.
