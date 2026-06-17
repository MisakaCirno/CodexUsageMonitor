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

- Current active app: `D:\TauriProject\CodexUsageMonitor`
- Local reference project: `D:\TypeScript\codex-usage-observer`
- CC Switch reference: `src-tauri/src/services/subscription.rs` and
  `src-tauri/src/services/codex_oauth_models.rs`

## Probe

Run:

```bash
npm run probe:endpoints
```

The probe reads `%USERPROFILE%\.codex\auth.json`, uses ChatGPT OAuth, and writes
shape-only results to:

```text
docs/request-analysis/probe-results/
```

The output includes status code, body size, content type, JSON top-level keys,
and a type-only JSON shape. It intentionally does not write full raw responses,
tokens, account ids, user ids, or emails.

## Confirmed Endpoints

Probe run: 2026-06-17. All WHAM candidates below returned HTTP 200 with the
current ChatGPT OAuth credentials. `codex_models` also returned HTTP 200 after
adding `client_version` and `originator`, matching the CC Switch request shape.

| Key | Path | Source | Status |
| --- | --- | --- | --- |
| `wham_usage` | `/backend-api/wham/usage` | Active app | Confirmed |
| `daily_workspace_usage` | `/backend-api/wham/analytics/daily-workspace-usage-counts` | Browser-observed reference | Confirmed |
| `daily_token_breakdown` | `/backend-api/wham/usage/daily-token-usage-breakdown` | Legacy catalog | Confirmed |
| `credit_usage_events` | `/backend-api/wham/usage/credit-usage-events` | Legacy catalog | Confirmed |
| `daily_code_review_metrics` | `/backend-api/wham/analytics/daily-code-review-metrics` | Browser-observed reference | Confirmed |
| `daily_plugin_usage_metrics` | `/backend-api/wham/analytics/daily-plugin-usage-metrics` | Browser-observed reference | Confirmed |
| `daily_skill_usage_metrics` | `/backend-api/wham/analytics/daily-skill-usage-metrics` | Browser-observed reference | Confirmed |
| `settings_user` | `/backend-api/wham/settings/user` | Legacy catalog | Confirmed |
| `tasks_list` | `/backend-api/wham/tasks/list` | Legacy catalog | Confirmed |
| `codex_models` | `/backend-api/codex/models?client_version=0.1.0` | CC Switch reference | Confirmed |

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
