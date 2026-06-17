# daily_workspace_usage

## Request

- Key: `daily_workspace_usage`
- Method: `GET`
- Path: `/backend-api/wham/analytics/daily-workspace-usage-counts`
- Auth: ChatGPT OAuth bearer token plus `ChatGPT-Account-Id`
- Source: browser-observed reference
- Probe status: HTTP 200, JSON object, about 39 KB

## Response Shape

Top-level fields observed:

- `data`
- `group_by`

`data` is an array of daily rows. The probe returned 29 rows. Each row contains:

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

## Notes

The endpoint returned data without query params in the probe. Still, a browser
discovery pass should verify whether the official page adds date range or
grouping query params in some states.
