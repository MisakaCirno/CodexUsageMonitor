# Codex Usage Monitor

Codex Usage Monitor is a Tauri desktop app for tracking Codex usage from local
Codex ChatGPT OAuth credentials. It is being built as a long-running Windows
tray utility with local SQLite history, quota charts, derived token metrics, and
API-equivalent cost estimates.

The app reads Codex OAuth credentials from the local Codex `auth.json` file and
requests the ChatGPT backend usage endpoints used by Codex. Access tokens stay
inside the Rust backend and are never returned to the frontend.

## Current Capabilities

- Reads Codex ChatGPT OAuth credentials from the default Codex auth path or a
  user-configured override.
- Collects `wham_usage` and `daily_workspace_usage`.
- Parses quota windows, daily token totals, client usage, and model usage into
  stable backend models.
- Stores snapshots, endpoint samples, optional raw JSON, parser warnings,
  structured projection rows, and derived metric snapshots in SQLite.
- Keeps collection run logs for manual, startup, and scheduled collection.
- Shows overview, report, history, and settings views.
- Estimates remaining quota and API-equivalent cost from local derived metrics.
- Supports scheduler controls, close-to-tray, single instance, autostart, and
  start-minimized behavior.
- Exposes storage diagnostics for database path, schema version, file size,
  table counts, and raw response volume.
- Builds Windows release artifacts as MSI and NSIS installers.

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

Build release artifacts directly:

```powershell
npm run tauri:build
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
- [Installed App QA](docs/reviews/installed-app-qa.md)

## Next

The current priority is MVP readiness: improve first-run/error UX, reshape the
overview dashboard around quota/token/cost answers, and validate the installed
Windows app lifecycle.
