# Endpoint Registry

The Endpoint Registry is the source of truth for which ChatGPT backend endpoints
the app knows how to collect.

## Responsibilities

- Define stable endpoint keys.
- Store method, URL, timeout, auth requirement, parser name, parser version, and
  purpose.
- Provide the current product-critical endpoint set to the collector.
- Keep endpoint metadata close to parser version metadata.

## Non-Responsibilities

- Reading credentials.
- Sending HTTP requests.
- Parsing response bodies.
- Storing samples.
- Deciding UI layout.

## Current Core Endpoints

| Key | Parser | Purpose |
| --- | --- | --- |
| `wham_usage` | `wham_usage@1` | Quota windows, reset timing, and usage percentage |
| `daily_workspace_usage` | `daily_workspace_usage@1` | Daily totals, client breakdown, and model activity |

Current code lives in [endpoints.rs](../../src-tauri/src/endpoints.rs).

## Output Contract

```text
EndpointDefinition
  key
  method
  url
  auth_required
  timeout_seconds
  parser
    name
    version
  purpose
```

The registry should be boring and explicit. Adding a new endpoint should be a
small metadata change plus a parser decision.

## Future Work

- Add an enabled/disabled flag if optional endpoints become product features.
- Add endpoint categories such as `quota`, `usage`, `reference`, and `research`.
- Keep probed-but-unused endpoints documented in
  [request analysis](../request-analysis/README.md) until they graduate into the
  registry.

