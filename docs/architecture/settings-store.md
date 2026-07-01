# Settings Store

The Settings Store persists user-controlled application configuration outside
the SQLite usage database. It provides stable defaults and resolves effective
paths for collection and storage.

## Responsibilities

- Store app settings as JSON in the Tauri app config directory, or in the
  portable data directory when portable mode is enabled.
- Replace the settings file atomically so interrupted writes do not leave a
  partial JSON document behind.
- Provide defaults when no settings file exists.
- Normalize and validate user-provided settings before saving.
- Expose Tauri commands for reading, saving, and resetting settings.
- Resolve effective Codex auth and SQLite database paths.
- Feed settings into collection and metric calculation.
- Persist launch behavior flags consumed by StartupRuntime.

## Non-Responsibilities

- Rendering a settings UI.
- Running scheduled collection.
- Pruning old history rows.
- Migrating SQLite schema.
- Reprojecting historical raw responses.

Those are handled by separate modules.

## Current Settings

```text
schema_version
locale
codex_auth_path_override
database_path_override
launch_on_startup
start_minimized_to_tray
auto_refresh_enabled
collect_on_startup
auto_refresh_interval_minutes
history_retention_days
save_raw_responses
active_price_profile_id
price_profiles[]
weekly_quota
usage_alerts
```

## Effective Path Rules

Codex auth path:

```text
CODEX_AUTH_PATH env
  -> settings.codex_auth_path_override
  -> CODEX_HOME/auth.json
  -> ~/.codex/auth.json
```

SQLite database path:

```text
CODEX_USAGE_MONITOR_DB_PATH env
  -> settings.database_path_override
  -> portable data dir/codex-usage-monitor.sqlite3 when executable sibling portable.json exists
  -> Tauri app data dir/codex-usage-monitor.sqlite3
```

Environment variables stay highest priority so local development and tests can
override paths without rewriting user settings.

Settings path:

```text
executable sibling portable.json exists
  -> executable sibling data/settings.json
  -> otherwise Tauri app config dir/settings.json
```

Report exports use the same default data root as SQLite:

```text
portable data dir/exports
  -> otherwise Tauri app data dir/exports
```

The portable marker is intentionally a file next to the executable, not a saved
setting. That lets a packaged folder opt into portable behavior before any
settings file exists.

## Tauri Commands

```text
get_settings
save_settings
reset_settings
```

The returned state includes both the saved settings and effective resolved
paths:

```text
settings
settings_path
effective_codex_auth_path
effective_database_path
portable_mode
portable_data_dir
```

## Current Runtime Integration

- `refresh_dashboard` reads settings before collecting.
- `refresh_codex_usage` reads settings before collecting.
- `list_snapshots` and `get_snapshot_detail` use the effective database path.
- `save_settings` applies scheduler enable/disable and interval changes.
- When `launch_on_startup` changes, `save_settings` synchronizes the OS
  autostart entry before replacing the settings file. If the file replace
  fails, it attempts to roll autostart back to its previous OS state.
- `StartupRuntime` consumes `launch_on_startup` and
  `start_minimized_to_tray`.
- `FrontendBoundary` consumes `locale` for UI language selection. Unsupported
  locale values normalize to `zh-CN`.
- `BackgroundScheduler` consumes `auto_refresh_enabled`, `collect_on_startup`,
  and `auto_refresh_interval_minutes`.
- `SnapshotStore` consumes `history_retention_days` after successful collection
  to prune old snapshots and collection run logs.
- `save_raw_responses = false` stores structured projections without raw JSON.
- `price_profiles` drive API-equivalent cost estimates.
- `active_price_profile_id` marks the price profile used by primary cost
  summaries.
  The Settings UI can edit the active profile label and per-million token
  prices. These values are user assumptions for API-equivalent reporting, not
  live pricing fetched from OpenAI.
- `weekly_quota` controls local weekly token quota estimation:

```text
enabled
min_observed_tokens
fallback_total_tokens
```

The fallback total is optional and should be treated as a user-provided
assumption rather than API truth.
- `usage_alerts` controls local alert evaluation:

```text
enabled
primary_remaining_percent_warning
secondary_remaining_percent_warning
estimate_unavailable_warning
```

These alerts are local estimates. They do not mean the Codex service sent a
notification or enforced a quota event.

## Versioning

Settings have a `schema_version` independent of SQLite `user_version`.

The first version is `1`. Future versions should be normalized on load and saved
back through `save_settings`.

## Current Implementation

Current code lives in [settings.rs](../../src-tauri/src/settings.rs).

## Future Work

- Add import/export for settings backup.
