# Tray Runtime

The Tray Runtime owns the desktop shell behavior for the running Tauri app. It
keeps Codex Usage Monitor available as a long-lived tray utility while reusing
the same backend commands and scheduler state as the window UI.

## Responsibilities

- Create the system tray icon and context menu during Tauri startup.
- Reopen and focus the main window from tray interactions.
- Hide the main window on close instead of terminating the process.
- Keep the app single-instance so repeated launches reuse the existing process.
- Show scheduler status and next-run information in the tray menu.
- Expose tray actions for immediate collection and scheduler start/stop.
- Provide a real quit path that bypasses close-to-tray interception.

## Non-Responsibilities

- Reading Codex OAuth credentials.
- Sending endpoint requests directly.
- Parsing or projecting endpoint responses.
- Persisting snapshots or settings.
- Rendering report, settings, or history UI.

Those behaviors stay in the credential, API, scheduler, storage, and frontend
modules.

## Tray Menu

```text
打开窗口
状态：...
下次采集：...
立即采集
启动自动采集
停止自动采集
退出
```

`立即采集` calls the scheduler run-now path, so overlapping collection is still
guarded by `SchedulerState`.

`启动自动采集` and `停止自动采集` call the same scheduler module used by the
settings page. The tray does not maintain a separate refresh loop.

`退出` sets a process-local exit flag before calling `app.exit(0)`. Window close
events only hide the main window while this flag is false.

The status rows are disabled menu items updated from `SchedulerStatus`.
`立即采集` is disabled while a collection is running. `启动自动采集` is disabled
when the scheduler is already enabled, and `停止自动采集` is disabled when it is
not enabled.

## Window Lifecycle

Closing the `main` window prevents the close event and hides the window. This
keeps the scheduler and tray icon alive for long-running quota observation.

In debug builds, closing the `main` window requests process exit instead. This
keeps `npm run tauri:dev` from leaving a hidden tray process and Vite server
behind during development. Release and portable builds keep the normal
close-to-tray behavior.

Left-clicking or double-clicking the tray icon reopens and focuses the main
window. Right-clicking shows the context menu.

The app also prevents Tauri `ExitRequested` events unless the tray exit command
has set the explicit exit flag. This protects the tray process from ending when
the last visible window is hidden.

StartupRuntime may hide the initial main window after the tray icon has been
created. Autostart launches pass `--minimized`, so scheduled background
collection can begin without flashing the dashboard window.

## Single Instance

The app registers Tauri's single-instance plugin during startup. When a second
instance is launched without `--minimized`, the plugin keeps the original
process alive, terminates the secondary launch, and calls back into the tray
runtime to reopen and focus the main window.

When a second instance is launched with `--minimized`, the callback keeps the
original process hidden instead. This preserves the autostart and background
launch contract from StartupRuntime.

This prevents duplicate tray icons, duplicate schedulers, and duplicate snapshot
writes from multiple app processes.

The tray icon handle is retained in managed state so hiding the last visible
window does not drop the tray icon resource.

## Current Implementation

Current code lives in [tray.rs](../../src-tauri/src/tray.rs).
