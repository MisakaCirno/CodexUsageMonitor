# tasks_list

## Request

- Key: `tasks_list`
- Method: `GET`
- Path: `/backend-api/wham/tasks/list`
- Auth: ChatGPT OAuth bearer token plus `ChatGPT-Account-Id`
- Source: catalog reference
- Probe status: HTTP 200, JSON object, 35 bytes

## Response Shape

Top-level fields observed:

- `items`
- `cursor`

`items` was an empty array in the probe. `cursor` was null.

## What The Data Means

This appears to list WHAM/Codex tasks with cursor pagination. The current probe
returned no tasks, so the item schema is unknown.

## Sensitivity

- Contains account identifiers: unknown when non-empty
- Contains user identifiers: unknown when non-empty
- Contains email/name: unknown
- Contains detailed usage history: no, but task contents may be sensitive
- Safe to store raw: no

## Product Value

- Tray quota: not needed
- History chart: not needed
- Optional analytics: low value
- Debug only: currently yes

## Storage Recommendation

Do not store this endpoint. It is not part of quota tracking.

## Notes

If this ever becomes useful, treat task titles, prompts, repository names, and
task metadata as sensitive.
