# credit_usage_events

## Request

- Key: `credit_usage_events`
- Method: `GET`
- Path: `/backend-api/wham/usage/credit-usage-events`
- Auth: ChatGPT OAuth bearer token plus `ChatGPT-Account-Id`
- Source: catalog reference
- Probe status: HTTP 200, JSON object, 16 bytes

## Response Shape

Top-level fields observed:

- `data`

`data` was an empty array in the probe.

## What The Data Means

This appears to be an event feed for credit usage. The current account returned
no events, so the event item schema is still unknown.

## Sensitivity

- Contains account identifiers: unknown
- Contains user identifiers: unknown
- Contains email/name: unknown
- Contains detailed usage history: likely, when non-empty
- Safe to store raw: no until item schema is known

## Product Value

- Tray quota: not needed
- History chart: maybe useful if event items contain spend deltas
- Optional analytics: possible
- Debug only: currently yes

## Storage Recommendation

Do not store this endpoint yet. Revisit if non-empty samples are observed. If it
becomes useful, normalize event time, event type, amount, and reason fields only.

## Notes

Needs a non-empty sample before product decisions.
