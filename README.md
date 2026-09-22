# Codex Usage Monitor

Codex Usage Monitor is a Tauri desktop app for tracking Codex usage from local
Codex ChatGPT OAuth credentials. It is a long-running Windows tray utility with
local SQLite history, quota charts, derived token metrics, and API-equivalent
cost estimates.

The app combines the official Codex app-server protocol with the ChatGPT backend
usage endpoints used by Codex. Overlapping quota data prefers app-server and
falls back to the backend; semantically different datasets remain separate.
Both paths use the same resolved local `auth.json`. Access tokens stay inside
the Rust backend and are never returned to the frontend.

## Current Capabilities

- Reads Codex ChatGPT OAuth credentials from the default Codex auth path or a
  user-configured override.
- Collects quota windows and reset credits through app-server when usable, with
  automatic Backend API fallback and a normalized shadow comparison.
- Collects Backend-only `daily_workspace_usage` separately from app-server's
  account-level token activity.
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
- Exposes a read-only capability matrix, App Server health, automatic routing,
  supplements, fallback state, and persisted per-snapshot provenance.
- Builds Windows release artifacts only as a no-installer portable package.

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

Probe the locally installed Codex app-server contract without storing private
response values:

```bash
npm run probe:app-server
```

Run the Windows desktop smoke test:

```powershell
npm run smoke:desktop
npm run smoke:single-instance
npm run smoke:start-minimized
```

Build the release executable directly:

```powershell
npm run tauri:build
```

Build and stage the portable package:

```powershell
npm run portable:build
npm run portable:package
npm run smoke:portable
```

Run the desktop app:

```bash
npm run tauri:dev
```

## Portable Release

Portable zip is the only supported release format.

`npm run portable:package` creates a no-installer package under
`src-tauri/target/portable`:

- `src-tauri/target/portable/CodexUsageMonitor-portable/codex-usage-monitor.exe`
- `src-tauri/target/portable/CodexUsageMonitor-portable/portable.json`
- `src-tauri/target/portable/CodexUsageMonitor-portable-<version>-win-x64.zip`

`portable.json` is the marker that enables portable data mode. The packaged zip
always includes it next to the executable, so settings, the SQLite database, and
report exports default to the sibling `data` directory.

Codex OAuth credentials still default to the normal Codex auth location
(`CODEX_AUTH_PATH`, `CODEX_HOME/auth.json`, then `~/.codex/auth.json`). App-server
is isolated with the officially supported `CODEX_HOME`, so an override intended
for both providers must point to a file named `auth.json`; other filenames remain
Backend-only to prevent cross-account reads. Windows WebView2 Runtime is still
required.

## Architecture

Start from [docs/architecture/README.md](docs/architecture/README.md) for the
project mind map and module documents. The automatic provider policy is detailed
in [Data Sources and Automatic Routing](docs/architecture/data-sources.md).

## Reviews

- [MVP Readiness Review](docs/reviews/mvp-readiness.md)
- [Portable Release QA](docs/reviews/portable-release-qa.md)

## Next

The current priority is portable release verification: keep first-run/error UX
clear, validate the no-installer lifecycle, and keep provider provenance visible
without exposing credentials or raw app-server protocol messages.
