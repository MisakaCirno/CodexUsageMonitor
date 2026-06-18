# API Client

The API Client sends authenticated requests for endpoint definitions and returns
endpoint samples. It should stay transport-focused.

## Responsibilities

- Build HTTP requests from `EndpointDefinition`.
- Accept a collection-provided request URL when an endpoint needs query params.
- Attach required headers:
  - `Authorization: Bearer ...` when auth is required
  - `Accept: application/json`
  - `User-Agent: codex-cli`
  - `ChatGPT-Account-Id` when available
- Apply endpoint timeout settings.
- Measure request duration.
- Capture HTTP status, raw JSON, and request errors.
- Invoke the parser for successful JSON responses.

## Non-Responsibilities

- Discovering credentials.
- Choosing which endpoints exist.
- Persisting samples.
- Calculating derived metrics.
- Deciding how data is displayed.

## Current Implementation

Current transport code lives in [api_client.rs](../../src-tauri/src/api_client.rs):

- `query_json_endpoint`
- `query_json_endpoint_with_url`
- `endpoint_url_with_query`
- `query_codex_usage`
- `EndpointResult`

Tauri commands and collection orchestration still live in
[lib.rs](../../src-tauri/src/lib.rs).

The API client currently returns `EndpointResult`, which contains:

```text
key
endpoint
method
parser_name
parser_version
purpose
ok
status
duration_ms
raw_response
parsed_response
parser_warnings
error
```

`endpoint` stores the actual request URL used for the call. For
`daily_workspace_usage`, this includes the `start_date` and `end_date` query
params so cached endpoint samples can be audited later.

## Future Work

- Add retry policy only after observing real failure modes.
- Add a raw `EndpointSample` domain type that can be handed directly to
  `SnapshotStore`.
- Avoid parser invocation inside the transport layer if a separate collection
  pipeline is introduced.
