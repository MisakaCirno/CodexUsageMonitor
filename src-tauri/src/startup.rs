use tauri::Manager;
use tauri_plugin_autostart::ManagerExt;

use crate::{settings, tray};

pub const START_MINIMIZED_ARG: &str = "--minimized";

pub fn sync_autostart(
    app: &tauri::AppHandle,
    app_settings: &settings::AppSettings,
) -> Result<(), String> {
    set_autostart_enabled(app, app_settings.launch_on_startup)
}

pub fn autostart_enabled(app: &tauri::AppHandle) -> Result<bool, String> {
    app.autolaunch()
        .is_enabled()
        .map_err(|error| format!("Failed to read autostart state: {error}"))
}

pub fn set_autostart_enabled(app: &tauri::AppHandle, enabled: bool) -> Result<(), String> {
    let autolaunch = app.autolaunch();
    let current_enabled = autolaunch
        .is_enabled()
        .map_err(|error| format!("Failed to read autostart state: {error}"))?;

    match (enabled, current_enabled) {
        (true, false) => autolaunch
            .enable()
            .map_err(|error| format!("Failed to enable autostart: {error}")),
        (false, true) => autolaunch
            .disable()
            .map_err(|error| format!("Failed to disable autostart: {error}")),
        _ => Ok(()),
    }
}

pub fn apply_initial_window_visibility(
    app: &tauri::AppHandle,
    app_settings: &settings::AppSettings,
) {
    if let Some(window) = app.get_webview_window(tray::MAIN_WINDOW_LABEL) {
        if should_start_minimized(app_settings) {
            let _ = window.hide();
        } else {
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }
}

fn should_start_minimized(app_settings: &settings::AppSettings) -> bool {
    app_settings.start_minimized_to_tray || args_request_minimized(std::env::args())
}

pub fn args_request_minimized<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter()
        .any(|arg| arg.as_ref() == START_MINIMIZED_ARG)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_minimized_setting_enables_hidden_start() {
        let settings = settings::AppSettings {
            start_minimized_to_tray: true,
            ..settings::AppSettings::default()
        };

        assert!(should_start_minimized(&settings));
    }

    #[test]
    fn minimized_arg_is_detected() {
        assert!(args_request_minimized([
            "codex-usage-monitor",
            "--minimized"
        ]));
        assert!(!args_request_minimized(["codex-usage-monitor"]));
    }
}
