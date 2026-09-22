# Codex Request Analysis

This folder tracks the request catalog before product work continues.

Goals:

- Discover every Codex/WHAM backend request that looks relevant to quota,
  analytics, models, tasks, or user settings.
- Record what each response contains in plain language.
- Classify whether the data is useful for the tray app, useful only for
  optional reports, or too sensitive/noisy to store long term.
- Keep raw private response bodies out of git-friendly docs.

## Sources

- Current app code in this repository.
- Browser-observed ChatGPT/Codex requests captured as metadata only.
- External model-catalog reference used to confirm the `codex_models` request
  shape.

## Probe

Run:

```bash
npm run probe:endpoints
npm run probe:app-server
```

The endpoint probe reads `%USERPROFILE%\.codex\auth.json` and uses ChatGPT OAuth.
The app-server probe starts the installed `codex app-server`, completes its
stdio initialization handshake, and checks the documented account, quota,
usage, and model methods. Both write shape-only results to:

```text
docs/request-analysis/probe-results/
```

The probes include request status, timing, JSON top-level keys, and type-only
JSON shapes. The app-server probe intentionally does not write full raw
responses, JSONL lines, tokens, account ids, user ids, emails, thread ids,
titles, prompts, tool arguments, working directories, or file contents. Its
stderr is drained but only the byte count is recorded.

### App-server live result

Probe run: 2026-09-22 with `codex-cli 0.155.0-alpha.9.2`. The stdio handshake
and the Rust typed adapter were both exercised against the installed binary.

| Method | Runtime result | Shape comparison |
| --- | --- | --- |
| `initialize` | Success | Documented fields plus `codexHome` |
| `account/read` | Success | Documented account/auth fields plus version-specific `workspaceRouting` |
| `account/rateLimits/read` | Success | Single- and multi-bucket views, reset credits, and additional version-specific top-level fields |
| `account/usage/read` | Success | Matches summary/daily buckets; runtime also returned nullable `threadUsage` |
| `model/list` | Success | Documented model fields plus additional version-specific capability fields |

This confirms that generated schemas and narrow, unknown-field-tolerant DTOs
must remain version-aware. A method appearing in documentation is not treated
as available until its runtime probe succeeds.

Thread-index and workspace-message probes have been removed because the product
does not consume either dataset. `model/list` remains a developer-only shape
probe and is not exposed as a product capability or through a raw response page.
The product UI uses typed `account/read`, `account/usage/read`, and quota adapters
instead.

## Confirmed Endpoints

Probe run: 2026-06-17. All WHAM candidates below returned HTTP 200 with the
current ChatGPT OAuth credentials. `codex_models` also returned HTTP 200 after
adding `client_version` and `originator`, matching the external model-catalog
request shape.

| Key | Path | Source | Status |
| --- | --- | --- | --- |
| `wham_usage` | `/backend-api/wham/usage` | Active app | Confirmed |
| `daily_workspace_usage` | `/backend-api/wham/analytics/daily-workspace-usage-counts` | Browser-observed reference | Confirmed |
| `daily_token_breakdown` | `/backend-api/wham/usage/daily-token-usage-breakdown` | Catalog reference | Confirmed |
| `credit_usage_events` | `/backend-api/wham/usage/credit-usage-events` | Catalog reference | Confirmed |
| `daily_code_review_metrics` | `/backend-api/wham/analytics/daily-code-review-metrics` | Browser-observed reference | Confirmed |
| `daily_plugin_usage_metrics` | `/backend-api/wham/analytics/daily-plugin-usage-metrics` | Browser-observed reference | Confirmed |
| `daily_skill_usage_metrics` | `/backend-api/wham/analytics/daily-skill-usage-metrics` | Browser-observed reference | Confirmed |
| `settings_user` | `/backend-api/wham/settings/user` | Catalog reference | Confirmed |
| `tasks_list` | `/backend-api/wham/tasks/list` | Catalog reference | Confirmed |
| `codex_models` | `/backend-api/codex/models?client_version=0.1.0` | Model-catalog reference | Confirmed |

## Endpoint Documents

- [wham_usage](endpoints/wham-usage.md)
- [daily_workspace_usage](endpoints/daily-workspace-usage.md)
- [daily_token_breakdown](endpoints/daily-token-breakdown.md)
- [credit_usage_events](endpoints/credit-usage-events.md)
- [daily_code_review_metrics](endpoints/daily-code-review-metrics.md)
- [daily_plugin_usage_metrics](endpoints/daily-plugin-usage-metrics.md)
- [daily_skill_usage_metrics](endpoints/daily-skill-usage-metrics.md)
- [settings_user](endpoints/settings-user.md)
- [tasks_list](endpoints/tasks-list.md)
- [codex_models](endpoints/codex-models.md)

## Discovery Gap

The active OAuth probe only covers known candidate URLs. To discover page-only
or newly added requests, add a metadata-only browser discovery pass later:

- Open `https://chatgpt.com/codex/cloud/settings/analytics`.
- Capture method, path, query key names, status, content type, response size,
  JSON kind, and JSON top-level keys.
- Do not capture request headers, cookies, Authorization values, query values,
  or full response bodies during discovery.

The app-server probe covers known stable method names rather than every emitted
notification. Expand it only with shape-only summaries; never persist raw
notification payloads, conversation bodies, tool arguments, or raw JSONL.
