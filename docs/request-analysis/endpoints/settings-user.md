# settings_user

## Request

- Key: `settings_user`
- Method: `GET`
- Path: `/backend-api/wham/settings/user`
- Auth: ChatGPT OAuth bearer token plus `ChatGPT-Account-Id`
- Source: catalog reference
- Probe status: HTTP 200, JSON object, about 405 bytes

## Response Shape

Top-level fields observed:

- `user_id`
- `git_diff_mode`
- `branch_format`
- `custom_instructions`
- `preferred_github_connector_id`
- `code_review_preference`
- `code_review_trigger_policy`
- `exhaustive_code_review`
- `security_review`
- `alpha_opt_in`
- `allow_credits_for_code_reviews`

## What The Data Means

This endpoint returns WHAM user preferences. It includes code review behavior,
Git diff display mode, branch format, custom instructions, connector
preference, and feature flags.

## Sensitivity

- Contains account identifiers: not observed
- Contains user identifiers: yes
- Contains email/name: no email observed
- Contains detailed usage history: no
- Safe to store raw: no

## Product Value

- Tray quota: not needed
- History chart: not needed
- Optional analytics: low value
- Debug only: mostly

## Storage Recommendation

Do not store this endpoint for the quota monitor. At most, read selected flags
on demand if a future feature needs them.

## Notes

`custom_instructions` can be sensitive when non-null.
