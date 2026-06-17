# daily_plugin_usage_metrics

## Request

- Key: `daily_plugin_usage_metrics`
- Method: `GET`
- Path: `/backend-api/wham/analytics/daily-plugin-usage-metrics`
- Auth: ChatGPT OAuth bearer token plus `ChatGPT-Account-Id`
- Source: browser-observed reference
- Probe status: HTTP 200, JSON object, 37 bytes

## Response Shape

Top-level fields observed:

- `data`
- `group_by`

`data` was an empty array in the probe. `group_by` was present as a string.

## What The Data Means

This appears to be daily usage analytics grouped by plugin. The current account
returned no plugin rows.

## Sensitivity

- Contains account identifiers: not observed
- Contains user identifiers: unknown when non-empty
- Contains email/name: unknown
- Contains detailed usage history: likely, when non-empty
- Safe to store raw: no

## Product Value

- Tray quota: not needed
- History chart: optional
- Optional analytics: useful if plugin usage should be explained
- Debug only: currently yes

## Storage Recommendation

Do not include in the MVP database. If non-empty rows are observed, normalize
date, plugin key/name, turns, token or credit totals.

## Notes

This is outside the core quota monitor.
