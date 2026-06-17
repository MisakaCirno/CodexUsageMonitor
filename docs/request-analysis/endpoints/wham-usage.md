# wham_usage

## Request

- Key: `wham_usage`
- Method: `GET`
- Path: `/backend-api/wham/usage`
- Auth: ChatGPT OAuth bearer token plus `ChatGPT-Account-Id`
- Source: active app and browser-observed reference
- Probe status: HTTP 200, JSON object, about 1.6 KB

## Response Shape

Top-level fields observed:

- `user_id`, `account_id`, `email`, `plan_type`
- `rate_limit`
- `code_review_rate_limit`
- `additional_rate_limits`
- `credits`
- `spend_control`
- `rate_limit_reached_type`
- `promo`, `referral_beacon`
- `rate_limit_reset_credits`

Important nested fields:

- `rate_limit.allowed`
- `rate_limit.limit_reached`
- `rate_limit.primary_window.used_percent`
- `rate_limit.primary_window.limit_window_seconds`
- `rate_limit.primary_window.reset_after_seconds`
- `rate_limit.primary_window.reset_at`
- `rate_limit.secondary_window.*`
- `additional_rate_limits[].limit_name`
- `additional_rate_limits[].metered_feature`
- `additional_rate_limits[].rate_limit.*`
- `credits.has_credits`
- `credits.unlimited`
- `credits.overage_limit_reached`
- `credits.balance`
- `credits.approx_local_messages`
- `credits.approx_cloud_messages`
- `spend_control.reached`
- `spend_control.individual_limit`
- `rate_limit_reset_credits.available_count`

## What The Data Means

This is the primary quota endpoint. It describes the current account identity,
plan type, short-window quota, long-window quota, extra feature quotas, credit
balance state, spending control, and whether any limit is currently reached.

`primary_window` maps to the short quota window. In this probe it had a 5 hour
window. `secondary_window` maps to the long quota window. In this probe it had a
weekly window. Both windows include current used percentage and reset time.

## Sensitivity

- Contains account identifiers: yes
- Contains user identifiers: yes
- Contains email/name: yes, email is present
- Contains detailed usage history: no, it is a current snapshot
- Safe to store raw: no

## Product Value

- Tray quota: required
- History chart: required as periodic snapshots
- Optional analytics: useful for credit and extra limit cards
- Debug only: raw identity fields

## Storage Recommendation

Store normalized snapshots only:

- captured time
- primary and secondary used percent
- primary and secondary reset time/window seconds
- allowed and limit reached flags
- credits summary
- plan type if needed

Do not store `email`, raw `user_id`, or raw `account_id` unless a local-only
debug view explicitly needs them. If identity is needed for multi-account
support, store a local hash.

## Notes

This endpoint is enough for the tray MVP.
