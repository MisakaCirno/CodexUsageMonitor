# Credential Provider

The Credential Provider owns local Codex authentication discovery. It does not
perform a full OAuth login flow yet; it reads credentials that already exist on
the machine.

## Responsibilities

- Locate Codex `auth.json`.
- Support development overrides:
  - `CODEX_AUTH_PATH`
  - `CODEX_HOME`
- Parse `auth_mode`, `tokens.access_token`, `tokens.account_id`, and
  `last_refresh`.
- Reject unsupported auth modes.
- Return credential status and user-facing diagnostic messages.
- Keep the access token backend-only.

## Non-Responsibilities

- Opening a browser login flow.
- Refreshing OAuth tokens.
- Storing tokens in this app database.
- Returning access tokens to the frontend.
- Deciding which endpoints should be collected.

## Current Implementation

Current code lives in [credentials.rs](../../src-tauri/src/credentials.rs):

- `read_codex_credentials`
- `parse_codex_credentials_json`
- `credential_status_key`

Path resolution remains in [settings.rs](../../src-tauri/src/settings.rs), where
user overrides and development environment variables are normalized.

Current credential statuses:

```text
valid
expired
not_found
parse_error
unsupported
```

## Output Contract

The collection layer expects:

```text
CodexCredentials
  access_token
  account_id
  auth_path
  auth_mode
  last_refresh
  status
  message
```

Only safe metadata should cross the Tauri boundary. The access token must remain
backend-only.

## Future Work

- Add explicit token expiry detection when reliable expiry metadata is
  available.
- Add optional OAuth login/refresh flow after storage and parser foundations are
  stable.
