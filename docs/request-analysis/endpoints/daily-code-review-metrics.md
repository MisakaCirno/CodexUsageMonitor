# daily_code_review_metrics

## Request

- Key: `daily_code_review_metrics`
- Method: `GET`
- Path: `/backend-api/wham/analytics/daily-code-review-metrics`
- Auth: ChatGPT OAuth bearer token plus `ChatGPT-Account-Id`
- Source: browser-observed reference
- Probe status: HTTP 200, JSON object, 37 bytes

## Response Shape

Top-level fields observed:

- `data`
- `group_by`

`data` was an empty array in the probe. `group_by` was present as a string.

## What The Data Means

This appears to be daily analytics for Codex code review usage. The current
probe had no rows, so the row schema is unknown.

## Sensitivity

- Contains account identifiers: not observed
- Contains user identifiers: unknown when non-empty
- Contains email/name: unknown
- Contains detailed usage history: likely, when non-empty
- Safe to store raw: no

## Product Value

- Tray quota: not needed
- History chart: optional
- Optional analytics: useful only if code review usage matters
- Debug only: currently yes

## Storage Recommendation

Do not include in the MVP database. Keep it in the research catalog. If non-empty
rows appear later, normalize daily aggregates rather than storing raw payloads.

## Notes

This endpoint is likely only useful for users who rely on GitHub/code-review
features.
