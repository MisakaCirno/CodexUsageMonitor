# Startup Runtime

The Startup Runtime owns desktop launch behavior that happens before the user
interacts with the window. It connects saved settings to system autostart and to
the initial tray-first launch path.

## Responsibilities

- Synchronize the saved `launch_on_startup` setting with the OS autostart entry.
- Register autostart launches with the `--minimized` argument.
- Hide the initial main window when `start_minimized_to_tray` is enabled.
- Hide the initial main window when the process was launched with `--minimized`.

## Non-Responsibilities

- Persisting settings JSON.
- Rendering the settings UI.
- Creating the tray icon.
- Running scheduled collection.
- Deciding whether collection should run on startup.

Those behaviors belong to SettingsStore, TrayRuntime, and BackgroundScheduler.

## Settings

```text
launch_on_startup
start_minimized_to_tray
```

`launch_on_startup` controls whether the app registers itself with the OS login
startup mechanism through Tauri's autostart plugin.

`start_minimized_to_tray` controls normal launches. Autostart launches also pass
`--minimized`, so the app can start as a tray process even if a user later
chooses to show the window for manual launches.

When a second instance is launched with `--minimized`, the single-instance
callback keeps the existing process hidden instead of reopening the main window.

## Current Implementation

Current code lives in [startup.rs](../../src-tauri/src/startup.rs).
