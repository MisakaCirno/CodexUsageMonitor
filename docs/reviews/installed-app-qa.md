# Installed App QA

This checklist verifies the packaged Windows app after `npm run smoke:release`
has produced installer artifacts. It intentionally covers OS-facing behavior
that unit tests and dev-mode smoke tests cannot fully prove.

## Artifacts

Expected release outputs:

```text
src-tauri/target/release/codex-usage-monitor.exe
src-tauri/target/release/bundle/msi/Codex Usage Monitor_0.1.0_x64_en-US.msi
src-tauri/target/release/bundle/nsis/Codex Usage Monitor_0.1.0_x64-setup.exe
```

Prefer the NSIS installer for the first manual QA pass because it is the most
typical end-user flow. Use MSI as the second pass if installer behavior needs
comparison.

## Preflight

- Run `npm run smoke:release`.
- Close any dev-mode `codex-usage-monitor.exe` process.
- Record whether an older installed version already exists.
- Decide whether this pass should preserve or remove existing app data.

## Checklist

| Area | Step | Expected Result | Result |
| --- | --- | --- | --- |
| Install | Run the NSIS installer. | Install completes without warnings. |  |
| Launch | Start Codex Usage Monitor from Start Menu or installer finish action. | Main window opens once with title `Codex Usage Monitor`. |  |
| First refresh | Click refresh with valid Codex OAuth available. | Overview shows endpoint status, quota windows, summary cards, and a cached snapshot status. |  |
| Missing auth | Temporarily point Codex auth path override at a missing file. | Overview shows a clear missing-auth guidance panel and does not expose tokens. |  |
| Settings | Save a settings change, close to tray, reopen. | Saved setting persists. |  |
| History | Open history after a successful refresh. | Collection runs and snapshot detail are visible. |  |
| Report | Open report after a successful refresh. | Daily chart and aggregate panels load from SQLite. |  |
| Tray close | Close the window with the title-bar close button. | Window hides to tray; process keeps running. |  |
| Tray show | Use tray menu to show/open the app. | Main window becomes visible again. |  |
| Single instance | Launch the app while it is already running. | Existing window is focused/shown; no second long-running process remains. |  |
| Scheduler run-now | Use Settings -> immediate collection. | Scheduler status updates and a new collection run appears. |  |
| Autostart enable | Enable launch on startup. | Autostart registration succeeds without UI error. |  |
| Start minimized | Enable start minimized to tray, quit, then launch with minimized path if available. | App starts hidden with tray icon available. |  |
| Storage diagnostics | Open Settings. | Database path, schema version, file size, table counts, and latest times render. |  |
| Uninstall | Uninstall from Windows Apps or installer uninstaller. | Program files are removed. |  |
| Post-uninstall data | Inspect app data directory according to the chosen pass policy. | Data is either intentionally preserved or intentionally removed; behavior is recorded. |  |

## Evidence To Record

- Installer path used.
- App version and Tauri identifier.
- Effective settings path.
- Effective database path.
- Whether app data was preserved after uninstall.
- Any Windows security, SmartScreen, WebView2, or autostart warnings.

## Known Follow-Up Decisions

- Decide whether uninstall should preserve local history by default.
- Decide whether app data migration is needed before the first public release.
- Decide whether the current placeholder icon is acceptable for MVP installers.

