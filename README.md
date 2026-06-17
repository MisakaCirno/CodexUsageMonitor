# Codex Usage Monitor

Small Tauri desktop prototype for reading local Codex OAuth credentials and
querying Codex usage quota from the ChatGPT backend.

## Stage 1

Implemented:

- Reads Codex OAuth credentials from `%USERPROFILE%\.codex\auth.json`.
- Supports `CODEX_AUTH_PATH` and `CODEX_HOME` overrides for development.
- Requires `auth_mode: "chatgpt"`.
- Requests `https://chatgpt.com/backend-api/wham/usage`.
- Sends `Authorization: Bearer ...`, `User-Agent: codex-cli`, and
  `ChatGPT-Account-Id` when available.
- Parses primary and secondary `rate_limit` windows.
- Exposes the result through the Tauri command `refresh_codex_usage`.
- Shows a minimal desktop verification panel.

The access token is never returned to the frontend.

## Commands

Install dependencies:

```bash
npm install
```

Run checks:

```bash
npm run check
cargo test --manifest-path src-tauri/Cargo.toml
cargo check --manifest-path src-tauri/Cargo.toml
```

Run the Windows desktop smoke test:

```powershell
npm run smoke:desktop
npm run smoke:single-instance
npm run smoke:start-minimized
```

Run the production build smoke test:

```powershell
npm run smoke:release
```

Run the desktop app:

```bash
npm run tauri:dev
```

## Architecture

Start from [docs/architecture/README.md](docs/architecture/README.md) for the
project mind map and module documents.

## Reviews

- [MVP Readiness Review](docs/reviews/mvp-readiness.md)

## Next

The next stage should persist successful snapshots into SQLite, then chart the
quota history and add tray/autostart behavior.
