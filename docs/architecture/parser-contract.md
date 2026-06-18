# Parser Contract

The parser layer converts endpoint raw JSON into stable domain data. It does not
own UI labels, chart geometry, price conversion, or quota estimates.

For annotated raw response examples and field meanings, see
[`wham-response-bodies.md`](wham-response-bodies.md).

## Responsibilities

- Read known endpoint response shapes.
- Normalize field names to frontend/Rust camelCase API models.
- Preserve direct API values as parsed fields.
- Normalize timestamps when useful, such as `reset_at_ms`.
- Emit parser warnings when required high-level fields are missing or have the
  wrong type.
- Keep parser name and version attached to every endpoint sample.

## Non-Responsibilities

- Calculating 30-day totals.
- Calculating remaining percentage from `100 - used_percent`.
- Estimating weekly token quota.
- Converting Codex usage into API-equivalent cost.
- Choosing UI text, card grouping, chart colors, or chart dimensions.

Those belong to `DerivedMetricEngine` or the UI/view-model layer.

## Current Parsed Models

### `wham_usage@1`

```text
ParsedEndpointData::WhamUsage
  windows[]
    window_key
    used_percent
    limit_window_seconds
    reset_at
    reset_at_ms
    reset_after_seconds
```

### `daily_workspace_usage@1`

```text
ParsedEndpointData::DailyWorkspaceUsage
  rows[]
    date
    totals
      users
      threads
      turns
      credits
      uncached_text_input_tokens
      cached_text_input_tokens
      text_output_tokens
      text_total_tokens
    clients[]
      client_id
      totals
    models[]
      model
      totals
        users
        threads
        turns
        credits
```

## Warning Policy

Parser warnings are recoverable signals. A warning should not prevent raw
response storage.

Examples:

- `missing_data`: daily workspace response has no `data` array.
- `data_not_array`: `data` exists but is not an array.
- `missing_rate_limit`: wham usage response has no `rate_limit` object.
- `missing_rate_limit_window`: one expected quota window is missing.
- `missing_daily_date`: a daily row cannot be keyed by date and is skipped.

The history database should persist warnings in `parser_warnings`.

`SnapshotProjector` is responsible for that persistence. The parser only emits
warnings; it does not open the database or choose storage keys.
