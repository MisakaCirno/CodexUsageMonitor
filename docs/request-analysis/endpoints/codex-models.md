# codex_models

## Request

- Key: `codex_models`
- Method: `GET`
- Path: `/backend-api/codex/models?client_version=0.1.0`
- Extra header: `originator: codex-usage-monitor`
- Auth: ChatGPT OAuth bearer token plus `ChatGPT-Account-Id`
- Source: model-catalog reference
- Probe status: HTTP 200, JSON object, 13 bytes

## Response Shape

Top-level fields observed:

- `models`

`models` was an empty array in the probe.

## What The Data Means

This endpoint is intended to return the Codex model catalog available to the
account. The response may support several shapes based on the model-catalog
reference:

- `data: [...]`
- `models: [...]`
- `items: [...]`
- `models: { model_id: ... }`
- array root

The current account returned an empty `models` array, so model item fields were
not observed directly in this probe.

## Sensitivity

- Contains account identifiers: not observed in body
- Contains user identifiers: not observed in body
- Contains email/name: not observed
- Contains detailed usage history: no
- Safe to store raw: mostly, but normalized is still better

## Product Value

- Tray quota: not needed
- History chart: not needed
- Optional analytics: useful for model labels and capability display
- Debug only: no

## Storage Recommendation

Store normalized model ids and display metadata only if non-empty. No need to
poll frequently; startup, manual refresh, or daily refresh is enough.

## Notes

The initial naked GET returned HTTP 400. The request succeeded after adding a
`client_version` query param and an `originator` header, matching the
model-catalog reference request pattern.
