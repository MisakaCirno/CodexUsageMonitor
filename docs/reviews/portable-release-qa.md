# Portable Release QA

This checklist covers the no-installer Windows release path.

## Build

```powershell
npm run portable:package
```

Expected outputs:

```text
src-tauri/target/portable/CodexUsageMonitor-portable/codex-usage-monitor.exe
src-tauri/target/portable/CodexUsageMonitor-portable/portable.json
src-tauri/target/portable/CodexUsageMonitor-portable/README.PORTABLE.txt
src-tauri/target/portable/CodexUsageMonitor-portable-<version>-win-x64.zip
```

## Automated Smoke

```powershell
npm run smoke:portable
```

The smoke script copies the release executable to
`src-tauri/target/portable-smoke/CodexUsageMonitor`, writes `portable.json`, and
checks:

- `data/settings.json` is read before normal AppData settings.
- `startMinimizedToTray=true` starts a hidden tray process.
- `startMinimizedToTray=false` shows the main window.
- Closing the main window keeps the process alive in the tray.
- Launching a second portable instance reopens the first instance and exits.

## Data Layout

When `portable.json` exists beside the executable:

```text
CodexUsageMonitor/
  codex-usage-monitor.exe
  portable.json
  data/
    settings.json
    codex-usage-monitor.sqlite3
    exports/
```

The Codex auth file is not copied into the portable package by default. The app
continues to resolve it from `CODEX_AUTH_PATH`, `CODEX_HOME/auth.json`, then
`~/.codex/auth.json`, unless the user saves an auth path override.

## Manual Spot Check

1. Extract the zip to a writable folder.
2. Run `codex-usage-monitor.exe`.
3. Open Settings and verify `portable_mode = enabled`.
4. Save any setting and verify `data/settings.json` is written.
5. Refresh once and verify `data/codex-usage-monitor.sqlite3` is written.
