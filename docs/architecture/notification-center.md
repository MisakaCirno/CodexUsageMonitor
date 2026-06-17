# Notification Center

The Notification Center turns runtime warning signals into local notification
records with per-key cooldown. It is intentionally separate from system
notifications so alert evaluation can be tested before any OS integration.

## Responsibilities

- Accept notification candidates from dashboard collection and scheduler runs.
- Apply cooldown per notification key.
- Keep recent emitted notifications in memory for UI inspection.
- Count notifications suppressed by cooldown.
- Expose current notification state through a Tauri command.

## Non-Responsibilities

- Calculating usage thresholds.
- Reading settings directly.
- Sending HTTP requests.
- Showing OS-native notifications.
- Persisting notification records across app restarts.

Those belong to the metric engine, scheduler, API client, future OS notification
integration, and storage modules.

## Candidate Sources

Current candidate sources:

```text
credentials
api
storage
usage alert estimates
scheduler
```

Dashboard collection emits candidates for credential problems, endpoint
failures, storage errors, and `usage_estimate.alerts`.

Scheduler emits a candidate after two or more consecutive failed collection
runs.

## Cooldown

Cooldown is keyed by `notification_key`. The first candidate for a key is
recorded immediately. Repeated candidates with the same key inside the cooldown
window are suppressed and increment `suppressed_by_cooldown_count`.

Current cooldown:

```text
30 minutes
```

## Tauri Commands

```text
notification_status
```

Returns:

```text
cooldown_ms
recent_notifications
suppressed_by_cooldown_count
```

## Current Implementation

Current code lives in [notifications.rs](../../src-tauri/src/notifications.rs).

The Settings view renders this state as a local notification center. A future
system notification integration should consume the records emitted by this
module rather than reimplementing alert logic.
