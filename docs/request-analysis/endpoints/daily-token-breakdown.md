# daily_token_breakdown

## Request

- Key: `daily_token_breakdown`
- Method: `GET`
- Path: `/backend-api/wham/usage/daily-token-usage-breakdown`
- Auth: ChatGPT OAuth bearer token plus `ChatGPT-Account-Id`
- Source: catalog reference
- Probe status: HTTP 200, JSON object, about 38 KB

## Response Shape

Top-level fields observed:

- `data`
- `units`
- `group_by`

`data` is an array of daily rows. The probe returned 30 rows. Each row contains:

- `date`
- `product_surface_usage_values`
- `models`

`product_surface_usage_values` contains numeric values for product surfaces:

- `cli`
- `vscode`
- `web`
- `slack`
- `linear`
- `jetbrains`
- `sdk`
- `exec`
- `github`
- `desktop_app`
- `github_code_review`
- `agent_identity`
- `unknown`

`models[]` contains:

- `model`
- `speed`
- `credits`

## What The Data Means

This endpoint is a daily credit/token-like breakdown by product surface and
model speed. It helps explain where usage came from: CLI, VS Code, web, desktop,
GitHub code review, and other integrations.

The `units` field is important. The field names say "token usage", but the
model rows also expose `credits`. Product meaning should be derived from
`units`, not assumed from the endpoint name alone.

## Sensitivity

- Contains account identifiers: not observed in body
- Contains user identifiers: not observed in body
- Contains email/name: not observed
- Contains detailed usage history: yes
- Safe to store raw: no

## Product Value

- Tray quota: not needed
- History chart: useful
- Optional analytics: high value
- Debug only: no

## Storage Recommendation

Store normalized daily rows by product surface and model:

- date
- units
- product surface values
- model, speed, credits

Avoid raw storage.

## Notes

This endpoint may overlap with `daily_workspace_usage`, but it gives a different
breakdown axis. Keep both in the analysis phase, then decide which chart story
is more useful.
