# Tray Runtime

The Tray Runtime owns the desktop shell behavior for the running Tauri app. It
keeps Codex Usage Monitor available as a long-lived tray utility while reusing
the same backend commands and scheduler state as the window UI.

## Responsibilities

- Create the system tray icon and context menu during Tauri startup.
- Reopen and focus the main window from tray interactions.
- Hide the main window on close instead of terminating the process.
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

## Window Lifecycle

Closing the `main` window prevents the close event and hides the window. This
keeps the scheduler and tray icon alive for long-running quota observation.

Left-clicking or double-clicking the tray icon reopens and focuses the main
window. Right-clicking shows the context menu.

## Current Implementation

Current code lives in [tray.rs](../../src-tauri/src/tray.rs).
