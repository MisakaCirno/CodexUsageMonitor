# WHAM Response Body Reference

Last checked: 2026-06-18

This document explains the two ChatGPT/Codex WHAM response bodies used by Codex
Usage Monitor:

- `wham_usage`: `GET https://chatgpt.com/backend-api/wham/usage`
- `daily_workspace_usage`: `GET https://chatgpt.com/backend-api/wham/analytics/daily-workspace-usage-counts`

OpenAI does not currently publish a public schema for these ChatGPT
`/backend-api/wham/...` endpoints. Field-level meanings below therefore use
four evidence levels:

- **Official**: directly supported by public OpenAI documentation.
- **UI observed**: directly visible in the Codex analytics page screenshots.
- **Observed**: confirmed from this project's probes, parser, or stored response
  shape, but not publicly documented by OpenAI.
- **Inferred**: a careful interpretation from nearby fields and product behavior.

Do not treat inferred fields as stable API contract. If the parser starts
emitting drift warnings, update this document together with
`src-tauri/src/parsers.rs`.

## Official References

- [Codex pricing](https://developers.openai.com/codex/pricing): Codex is
  included in ChatGPT plans; local messages and cloud tasks share a 5 hour usage
  window; some plans can also have weekly usage limits; the Codex usage
  dashboard shows current limits; credits can extend usage after included limits
  and are calculated from per-million input, cached input, and output token
  rates. The same page documents Code Review usage and banked rate-limit resets.
- [OpenAI token counting](https://help.openai.com/en/articles/4936856-what-are-tokens-and-how-do-i-count-them):
  input tokens are tokens in the request, output tokens are generated response
  tokens, and cached tokens are reused conversation-history tokens.
- [OpenAI usage API reference](https://platform.openai.com/docs/api-reference/usage):
  OpenAI's public usage APIs expose usage buckets with fields such as
  `input_tokens`, `num_model_requests`, model grouping, and `group_by`. The
  WHAM analytics endpoint is not this public API, but its analytics shape uses
  the same broad usage-bucket concepts.
- [OpenAI prompt caching guide](https://platform.openai.com/docs/guides/prompt-caching):
  API responses can expose cached token counts under usage metadata when prompt
  caching is applied.
- [OpenAI API rate limits guide](https://platform.openai.com/docs/guides/rate-limits):
  rate limits are usage restrictions that can be hit and later retried after
  waiting. The WHAM fields are ChatGPT/Codex product limits rather than public
  API RPM/TPM limits, but the `allowed`, `limit_reached`, and reset fields follow
  the same quota-window idea.

## Codex Analytics Page Cross-Check

User-provided screenshots of the Codex analytics page, captured on 2026-06-18,
show the product-level labels that correspond to the WHAM data:

- The page title is `Codex 分析`, with tabs `使用情况` and `代码审查`.
- The top controls include `7天`, `1个月`, `自定义`, and `分组方式：天`.
- The `余额` section says Codex usage is deducted from shared agent usage
  limits and shows:
  - `5 小时使用限额`
  - `每周使用限额`
  - model-specific `GPT-5.3-Codex-Spark 5 小时使用限额`
  - model-specific `GPT-5.3-Codex-Spark 每周使用限额`
  - `剩余额度`
  - `自动充值额度`
- The `使用详情` section shows `个人使用`, grouped by surface/client labels:
  `Desktop App`, `CLI`, `Extension`, and `Uncategorized`.
- The same usage page shows `额度使用记录`, with columns `日期`, `服务`, and
  `已使用的额度`.
- The `轮次` chart can switch `By model` / `By surface` and displays model
  labels such as `gpt-5.4`, `gpt-5.5`, and `gpt-5.4-mini`.
- The `代码审查` tab shows code-review analytics such as `问题数量`, `已审查的
  PR 数量`, `按优先级划分的问题`, `Daily code review reactions`, and
  `Daily code review feedback sentiment`.

These screenshots strengthen the mapping between response fields and UI concepts:

- `rate_limit.primary_window` maps to the UI's 5 hour usage limit.
- `rate_limit.secondary_window` maps to the UI's weekly usage limit.
- `credits.balance` maps to `剩余额度`.
- `clients[].client_id` maps to usage-by-surface/client labels.
- `models[].model` maps to usage-by-model labels.
- `code_review_rate_limit` belongs to the `代码审查` product area.

## `wham_usage`

### Purpose

`wham_usage` is the current quota snapshot endpoint. The app uses it for the
homepage 5h/7d quota cards, reset timing, and the periodic quota-window trend.

The official Codex pricing page says local messages and cloud tasks share a
usage window that resets every 5 hours, and that some plans may also have weekly
usage limits. The Codex analytics page screenshots show the labels `5 小时使用限额`
and `每周使用限额`. In this project's observed responses, those map to:

- `rate_limit.primary_window`: short window, usually `limit_window_seconds =
  18000`, or 5 hours.
- `rate_limit.secondary_window`: long window, usually `limit_window_seconds =
  604800`, or 7 days.

The `primary` / `secondary` labels are project parser labels, not names that
OpenAI documents publicly.

### Observed Shape

```jsonc
{
  "user_id": "user-...",             // Observed. User identifier; sensitive.
  "account_id": "account-...",       // Observed. ChatGPT account/workspace id; sensitive.
  "email": "user@example.com",       // Observed. Account email; sensitive.
  "plan_type": "plus",               // Observed. ChatGPT/Codex subscription plan label.

  "rate_limit": {
    "allowed": true,                 // Observed. Current account may still use the metered feature.
    "limit_reached": false,          // Observed. Whether a quota window is currently exhausted.
    "primary_window": {
      "used_percent": 42.5,          // Observed. Percent of the short quota window already consumed.
      "limit_window_seconds": 18000, // Officially consistent with Codex 5 hour usage windows.
      "reset_after_seconds": 1234,   // Observed. Seconds from response time until this window resets.
      "reset_at": 1800000000         // Observed. Reset timestamp; parser accepts seconds or ms.
    },
    "secondary_window": {
      "used_percent": 18.75,         // Observed. Percent of the long quota window already consumed.
      "limit_window_seconds": 604800,// Officially consistent with weekly Codex limits.
      "reset_after_seconds": 345600, // Observed. Seconds from response time until this window resets.
      "reset_at": 1800000000000      // Observed. Reset timestamp; parser normalizes to ms.
    }
  },

  "code_review_rate_limit": {
    "...": "..."
  },

  "additional_rate_limits": [
    {
      "limit_name": "some_limit",    // Observed. Server-side quota name.
      "metered_feature": "feature",  // Observed. Feature the quota applies to.
      "rate_limit": {
        "...": "..."                 // Observed. Same quota-window family as `rate_limit`.
      }
    }
  ],

  "credits": {
    "has_credits": true,             // Observed. Whether the account has credit balance or entitlement.
    "unlimited": false,              // Observed. Whether credit entitlement is uncapped by balance.
    "overage_limit_reached": false,  // Observed. Whether a spending/overage credit cap has been hit.
    "balance": 123.45,               // Observed. Numeric remaining credit balance.
    "approx_local_messages": 10,     // Observed. Approximate local Codex messages remaining.
    "approx_cloud_messages": 3       // Observed. Approximate cloud Codex tasks remaining.
  },

  "spend_control": {
    "reached": false,                // Observed. Whether spending control has been hit.
    "individual_limit": 100          // Observed. Individual spending limit configured server-side.
  },

  "rate_limit_reached_type": null,   // Observed. Which limit type is currently blocking usage.
  "promo": null,                     // Observed. Promotional entitlement state; not parsed by app.
  "referral_beacon": null,           // Observed. Referral-program state; not parsed by app.
  "rate_limit_reset_credits": {
    "available_count": 0             // Observed. Count of reset credits available to bypass/reset a limit.
  }
}
```

### Field Notes

| JSON path | Meaning | Evidence | App behavior |
| --- | --- | --- | --- |
| `user_id` | Server-side user identifier. Sensitive; useful only for debugging multi-account identity. | Observed | Not parsed. Avoid storing raw value unless explicitly debugging. |
| `account_id` | ChatGPT account/workspace identifier. Sensitive. | Observed | Not parsed. The app should prefer local account hashes if identity is needed. |
| `email` | Account email address. Sensitive PII. | Observed | Not parsed. Avoid storing raw value. |
| `plan_type` | ChatGPT/Codex plan family, such as Free/Plus/Pro/Business/Edu/Enterprise. | Official for plan names; observed for field | Not parsed today. Useful for diagnostics only. |
| `rate_limit` | Current main Codex usage quota state. | Official concept; observed schema | Parsed as quota windows. |
| `rate_limit.allowed` | Whether current usage is allowed by the server quota decision. | Inferred from name and colocated quota fields | Not parsed today. Could drive "blocked" UI later. |
| `rate_limit.limit_reached` | Whether any main quota window is exhausted. | Official concept; observed field | Not parsed today. Existing UI derives remaining from `used_percent`. |
| `rate_limit.primary_window` | Short quota window. Observed as 5h when `limit_window_seconds` is `18000`; shown in UI as `5 小时使用限额`. | Official 5h window concept; UI observed; observed mapping | Parsed as `window_key = "primary"`. |
| `rate_limit.secondary_window` | Long quota window. Observed as 7d when `limit_window_seconds` is `604800`; shown in UI as `每周使用限额`. | Official weekly limit concept; UI observed; observed mapping | Parsed as `window_key = "secondary"`. |
| `*.used_percent` | Percent of that quota window consumed. Remaining percent is `100 - used_percent`, clamped by app code. | Observed | Parsed and charted directly. |
| `*.limit_window_seconds` | Window duration in seconds. `18000` = 5 hours; `604800` = 7 days. | Official 5h/weekly concept; observed value | Parsed and used for labels/window domains. |
| `*.reset_after_seconds` | Relative seconds from response time until reset. | Observed | Parsed for display. |
| `*.reset_at` | Absolute reset timestamp. Observed in either Unix seconds or milliseconds; parser normalizes to `reset_at_ms`. | Observed | Parsed and normalized. |
| `code_review_rate_limit` | Quota object for Codex code review feature. Official docs describe Code Review usage; the screenshot shows a separate `代码审查` analytics tab. Exact nested schema is not yet app-owned. | Official concept; UI observed; observed field | Not parsed. |
| `additional_rate_limits[]` | Other metered feature quotas, each with a feature name and quota object. | Observed | Not parsed. |
| `additional_rate_limits[].limit_name` | Server name for the quota. | Observed | Not parsed. |
| `additional_rate_limits[].metered_feature` | Feature being metered by this quota. | Observed | Not parsed. |
| `additional_rate_limits[].rate_limit` | Quota state for that feature. | Observed | Not parsed. |
| `credits` | Credit balance/entitlement state for Codex usage. The UI shows `剩余额度`; official Codex pricing says some usage can scale with credits, but does not publish this response schema. | Official concept; UI observed; observed schema | Not parsed today. |
| `credits.has_credits` | Whether the account has credit entitlement/balance. | Inferred | Not parsed. |
| `credits.unlimited` | Whether credit entitlement is effectively unlimited. | Inferred | Not parsed. |
| `credits.overage_limit_reached` | Whether overage/spend cap blocks more usage. | Inferred | Not parsed. |
| `credits.balance` | Numeric remaining credit balance; the UI label is `剩余额度`. Unit is not publicly documented for this endpoint. | UI observed; observed field | Not parsed. |
| `credits.approx_local_messages` | Approximate remaining local Codex messages. Official docs distinguish local messages from cloud tasks. | Official concept; observed field | Not parsed. |
| `credits.approx_cloud_messages` | Approximate remaining Codex cloud tasks. | Official concept; observed field | Not parsed. |
| `spend_control` | Spend-control state for the account. | Observed | Not parsed. |
| `spend_control.reached` | Whether spend control has blocked more usage. | Inferred | Not parsed. |
| `spend_control.individual_limit` | Per-user spend/control limit. Unit is not publicly documented for this endpoint. | Inferred | Not parsed. |
| `rate_limit_reached_type` | Server-provided reason/type when a limit is reached. | Observed | Not parsed. |
| `promo` | Promotional entitlement state. Exact shape not app-owned. | Observed | Not parsed. |
| `referral_beacon` | Referral-program state. Exact shape not app-owned. | Observed | Not parsed. |
| `rate_limit_reset_credits.available_count` | Count of banked reset credits available. Official docs mention banked rate-limit resets, but do not publish this response schema. | Official concept; observed field | Not parsed. |

## `daily_workspace_usage`

### Purpose

`daily_workspace_usage` is the daily analytics endpoint. The app uses it for
API-range daily charts, reports, client breakdowns, model activity, and local
token/cost estimates.

The Codex analytics screenshot shows this data family in the `使用详情` section:
daily personal usage can be grouped by surface/client (`Desktop App`, `CLI`,
`Extension`, `Uncategorized`) and the `轮次` chart can switch between `By model`
and `By surface`.

The endpoint accepts:

```text
start_date=YYYY-MM-DD
end_date=YYYY-MM-DD
```

Project probes observed that `end_date` behaves like an exclusive upper bound
for completed daily rows and that a 364-day range succeeds while a 365-day date
diff returns `400 {"detail":"Date range must be between 1 and 365 days."}`.
That range behavior is observed, not public OpenAI contract.

### Observed Shape

```jsonc
{
  "data": [
    {
      "date": "2026-06-17",          // Observed. Usage date for this daily row.
      "totals": {
        "users": 1,                  // Observed. Distinct users represented in this row.
        "threads": 2,                // Observed. Conversation/thread count.
        "turns": 3,                  // Observed. User/model interaction turns.
        "credits": 4.5,              // Observed. Codex credit consumption, not public API dollars.
        "uncached_text_input_tokens": 100,
        "cached_text_input_tokens": 50,
        "text_output_tokens": 25,
        "text_total_tokens": 175
      },
      "clients": [
        {
          "client_id": "codex",      // Observed. Product/client surface for the usage.
          "users": 1,
          "threads": 2,
          "turns": 3,
          "credits": 4,
          "uncached_text_input_tokens": 10,
          "cached_text_input_tokens": 5,
          "text_output_tokens": 2,
          "text_total_tokens": 17
        }
      ],
      "models": [
        {
          "model": "gpt-5.5",        // Observed. Model label used by this row.
          "users": 1,
          "threads": 2,
          "turns": 3,
          "credits": 4
        }
      ]
    }
  ],
  "group_by": ["date"]               // Observed. Server grouping metadata; app does not parse it.
}
```

### Field Notes

| JSON path | Meaning | Evidence | App behavior |
| --- | --- | --- | --- |
| `data` | Array of daily usage rows. | Observed | Required by parser; missing/non-array emits warning and returns no rows. |
| `data[].date` | Date key for the daily row, formatted `YYYY-MM-DD`. | Observed | Required; rows without date are skipped. |
| `data[].totals` | Aggregate counters for the whole day. | Observed | Parsed; if missing, parser falls back to row-level fields. |
| `data[].totals.users` | Distinct users counted in this aggregate. | Observed/inferred from analytics convention | Parsed as integer. |
| `data[].totals.threads` | Count of conversation threads represented in the aggregate. | Observed/inferred | Parsed as integer. |
| `data[].totals.turns` | Count of interaction turns represented in the aggregate. | Observed/inferred | Parsed as integer. |
| `data[].totals.credits` | Codex credit consumption for this aggregate. This is not the public API dollar cost. | Official Codex credit concept; observed field | Parsed as float; app may convert separately to API-equivalent cost using local settings. |
| `data[].totals.uncached_text_input_tokens` | Input text tokens that were not served from prompt cache. OpenAI official docs define input tokens as request tokens. | Official token concept; observed field | Parsed as integer. |
| `data[].totals.cached_text_input_tokens` | Input text tokens served from cache. OpenAI official docs define cached tokens as reused tokens. | Official token concept; observed field | Parsed as integer. |
| `data[].totals.text_output_tokens` | Text tokens generated in responses. | Official token concept; observed field | Parsed as integer. |
| `data[].totals.text_total_tokens` | Sum-like total of text input/output token categories for this row. In observed parser tests, `100 + 50 + 25 = 175`. | Observed | Parsed as integer and used as primary chart/report token total. |
| `data[].clients` | Per-client or per-surface breakdown for the same daily row. The UI displays surface labels such as `Desktop App`, `CLI`, `Extension`, and `Uncategorized`. | UI observed; observed field | Optional; non-array emits warning. |
| `data[].clients[].client_id` | Product/client/surface label that generated usage. | UI observed; observed field | Required for client row; missing value becomes `unknown`. |
| `data[].clients[].users` | Distinct users for this client on this date. | Observed/inferred | Parsed as integer. |
| `data[].clients[].threads` | Thread count for this client on this date. | Observed/inferred | Parsed as integer. |
| `data[].clients[].turns` | Turn count for this client on this date. | Observed/inferred | Parsed as integer. |
| `data[].clients[].credits` | Credit consumption for this client on this date. | Observed | Parsed as float. |
| `data[].clients[].uncached_text_input_tokens` | Uncached input tokens for this client/date. | Official token concept; observed field | Parsed as integer. |
| `data[].clients[].cached_text_input_tokens` | Cached input tokens for this client/date. | Official token concept; observed field | Parsed as integer. |
| `data[].clients[].text_output_tokens` | Output tokens for this client/date. | Official token concept; observed field | Parsed as integer. |
| `data[].clients[].text_total_tokens` | Total text tokens for this client/date. | Observed | Parsed as integer. |
| `data[].models` | Per-model breakdown for the same daily row. The UI has a `By model` mode for the `轮次` chart. | UI observed; observed field | Optional; non-array emits warning. |
| `data[].models[].model` | Model label for this model aggregate, such as `gpt-5.4`, `gpt-5.5`, or `gpt-5.4-mini` in the screenshot. | Official concept; UI observed; observed field | Required for model row; missing value becomes `unknown`. |
| `data[].models[].users` | Distinct users for this model/date. | Observed/inferred | Parsed as integer. |
| `data[].models[].threads` | Thread count for this model/date. | Observed/inferred | Parsed as integer. |
| `data[].models[].turns` | Turn count for this model/date. | Observed/inferred | Parsed as integer. |
| `data[].models[].credits` | Credit consumption for this model/date. | Observed | Parsed as float. |
| `group_by` | Grouping dimensions used by the server for this response. OpenAI's public usage API uses a similar `group_by` concept. | Official concept; observed field | Not parsed today. |

## Parser-Owned Normalization

The raw response is stored separately from normalized fields. Parser v1 currently
normalizes only the fields the app needs:

```text
wham_usage@1
  windows[]
    window_key
    used_percent
    limit_window_seconds
    reset_at
    reset_at_ms
    reset_after_seconds

daily_workspace_usage@1
  rows[]
    date
    totals
    clients[]
    models[]
```

Notable parser behavior:

- `reset_at` may arrive in seconds or milliseconds. The parser converts small
  positive values below `10_000_000_000` to milliseconds.
- `daily_workspace_usage.data[]` rows are sorted by `date`.
- Missing daily `totals` falls back to row-level fields for resilience.
- Missing `client_id` or `model` is normalized to `unknown`.
- Missing high-level structures emit parser warnings but do not prevent raw
  response storage.

## Sensitivity

`wham_usage` can include identity data (`user_id`, `account_id`, `email`) and
current quota/credit state. `daily_workspace_usage` contains detailed usage
history by date, client, and model. Raw bodies should be treated as local-only
diagnostic data and should not be copied into issue reports or telemetry without
redaction.
