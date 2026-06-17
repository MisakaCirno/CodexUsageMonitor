# App Identity

App Identity defines the stable names Tauri and operating systems use for the
desktop application. These values are small, but they affect installers,
autostart entries, app data locations, and future upgrade behavior.

## Current Values

```text
productName: Codex Usage Monitor
identifier: io.github.misakacirno.codexusagemonitor
version: 0.1.0
```

## Responsibilities

- Keep the Tauri `identifier` stable after public releases.
- Avoid temporary identifiers such as `local.*` in release builds.
- Keep product and installer names consistent with the repository name.
- Treat identifier changes as data migration events.

## Change Policy

Changing `identifier` can move the default app data directory and alter the OS
registration identity used by installer and autostart integrations.

Before changing it after a release, add a migration plan for:

- settings file location
- default SQLite database location
- autostart registration
- installer upgrade behavior

## Current Implementation

The values live in [tauri.conf.json](../../src-tauri/tauri.conf.json).

