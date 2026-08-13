use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::Manager;

use crate::{storage, subscription};

pub const SETTINGS_SCHEMA_VERSION: u16 = 9;
pub const DEFAULT_SETTINGS_FILE_NAME: &str = "settings.json";
pub const PORTABLE_MARKER_FILE_NAME: &str = "portable.json";
pub const PORTABLE_DATA_DIR_NAME: &str = "data";
const CODEX_AUTH_PATH_ENV: &str = "CODEX_AUTH_PATH";
const CODEX_HOME_ENV: &str = "CODEX_HOME";
const DATABASE_PATH_ENV: &str = "CODEX_USAGE_MONITOR_DB_PATH";
const DEFAULT_LOCALE: &str = "zh-CN";
static SETTINGS_FILE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub schema_version: u16,
    pub locale: String,
    pub codex_auth_path_override: Option<String>,
    pub database_path_override: Option<String>,
    pub launch_on_startup: bool,
    pub start_minimized_to_tray: bool,
    pub auto_refresh_enabled: bool,
    pub collect_on_startup: bool,
    pub auto_refresh_interval_minutes: u32,
    pub history_retention_days: Option<u32>,
    pub save_raw_responses: bool,
    pub active_price_profile_id: String,
    pub price_profiles: Vec<PriceProfileSetting>,
    pub weekly_quota: WeeklyQuotaSettings,
    pub usage_alerts: UsageAlertSettings,
    pub manual_subscription: ManualSubscriptionSettings,
    pub main_window: MainWindowSettings,
    #[serde(alias = "miniWindowAppearance")]
    pub mini_window: MiniWindowSettings,
    pub overview_ui: OverviewUiSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct PriceProfileSetting {
    pub id: String,
    pub label: String,
    pub input_per_million: f64,
    pub cached_input_per_million: f64,
    pub output_per_million: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct WeeklyQuotaSettings {
    pub enabled: bool,
    pub min_observed_tokens: i64,
    pub fallback_total_tokens: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct UsageAlertSettings {
    pub enabled: bool,
    pub primary_remaining_percent_warning: f64,
    pub secondary_remaining_percent_warning: f64,
    pub estimate_unavailable_warning: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ManualSubscriptionSettings {
    pub raw_text: String,
    pub chatgpt_plan: String,
    pub billing_period: String,
    pub renewal_or_expiration_date: String,
    pub renewal_or_expiration_at_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct MiniWindowSettings {
    pub enabled: bool,
    pub display_mode: String,
    pub content_padding_px: u16,
    pub border_radius_px: u16,
    pub position_x: Option<i32>,
    pub position_y: Option<i32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct MainWindowSettings {
    pub position_x: Option<i32>,
    pub position_y: Option<i32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub maximized: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct OverviewUiSettings {
    pub reset_credit_list_collapsed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsState {
    pub settings: AppSettings,
    pub settings_path: String,
    pub effective_codex_auth_path: String,
    pub effective_database_path: String,
    pub portable_mode: bool,
    pub portable_data_dir: Option<String>,
    pub manual_subscription: Option<subscription::ManualSubscriptionInfo>,
    pub subscription_period: Option<storage::SubscriptionPeriodRecord>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: SETTINGS_SCHEMA_VERSION,
            locale: DEFAULT_LOCALE.to_string(),
            codex_auth_path_override: None,
            database_path_override: None,
            launch_on_startup: false,
            start_minimized_to_tray: false,
            auto_refresh_enabled: false,
            collect_on_startup: true,
            auto_refresh_interval_minutes: 30,
            history_retention_days: Some(180),
            save_raw_responses: true,
            active_price_profile_id: "gpt-5.5".to_string(),
            price_profiles: default_price_profiles(),
            weekly_quota: WeeklyQuotaSettings::default(),
            usage_alerts: UsageAlertSettings::default(),
            manual_subscription: ManualSubscriptionSettings::default(),
            main_window: MainWindowSettings::default(),
            mini_window: MiniWindowSettings::default(),
            overview_ui: OverviewUiSettings::default(),
        }
    }
}

impl Default for PriceProfileSetting {
    fn default() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            input_per_million: 0.0,
            cached_input_per_million: 0.0,
            output_per_million: 0.0,
        }
    }
}

impl Default for WeeklyQuotaSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            min_observed_tokens: 1,
            fallback_total_tokens: None,
        }
    }
}

impl Default for UsageAlertSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            primary_remaining_percent_warning: 20.0,
            secondary_remaining_percent_warning: 20.0,
            estimate_unavailable_warning: true,
        }
    }
}

impl Default for MiniWindowSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            display_mode: "ring".to_string(),
            content_padding_px: 2,
            border_radius_px: 6,
            position_x: None,
            position_y: None,
            width: None,
            height: None,
        }
    }
}

pub fn load_settings(app: &tauri::AppHandle) -> Result<AppSettings, String> {
    load_settings_file(&settings_path(app)?)
}

pub fn save_settings(
    app: &tauri::AppHandle,
    settings: AppSettings,
) -> Result<SettingsState, String> {
    let _guard = SETTINGS_FILE_LOCK
        .lock()
        .map_err(|_| "Settings file lock is poisoned.".to_string())?;
    save_settings_unlocked(app, settings)
}

fn save_settings_unlocked(
    app: &tauri::AppHandle,
    settings: AppSettings,
) -> Result<SettingsState, String> {
    let path = settings_path(app)?;
    let settings = normalize_app_settings(settings);
    save_settings_file(&path, &settings)?;
    settings_state_from_settings(app, settings)
}

pub fn settings_state(app: &tauri::AppHandle) -> Result<SettingsState, String> {
    let settings = load_settings(app)?;
    settings_state_from_settings(app, settings)
}

pub fn settings_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    if let Some(path) = portable_data_dir() {
        return Ok(path.join(DEFAULT_SETTINGS_FILE_NAME));
    }

    app.path()
        .app_config_dir()
        .map(|path| path.join(DEFAULT_SETTINGS_FILE_NAME))
        .map_err(|error| format!("Failed to resolve app config directory: {error}"))
}

pub fn load_settings_file(path: &Path) -> Result<AppSettings, String> {
    if !path.exists() {
        return Ok(AppSettings::default());
    }

    let content = fs::read_to_string(path)
        .map_err(|error| format!("Failed to read settings '{}': {error}", path.display()))?;
    let content = content.strip_prefix('\u{feff}').unwrap_or(&content);
    let settings = serde_json::from_str::<AppSettings>(content)
        .map_err(|error| format!("Failed to parse settings '{}': {error}", path.display()))?;

    Ok(normalize_settings(settings))
}

pub fn save_settings_file(path: &Path, settings: &AppSettings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            format!(
                "Failed to create settings directory '{}': {error}",
                parent.display()
            )
        })?;
    }

    let settings = normalize_app_settings(settings.clone());
    let content = serde_json::to_string_pretty(&settings)
        .map_err(|error| format!("Failed to serialize settings: {error}"))?;
    atomic_write_string(path, &content)
}

pub fn save_mini_window_mode(
    app: &tauri::AppHandle,
    display_mode: String,
) -> Result<AppSettings, String> {
    update_settings(app, |settings| {
        settings.mini_window.display_mode = display_mode;
    })
}

pub fn save_mini_window_position(
    app: &tauri::AppHandle,
    position_x: i32,
    position_y: i32,
) -> Result<AppSettings, String> {
    update_settings(app, |settings| {
        settings.mini_window.position_x = Some(position_x);
        settings.mini_window.position_y = Some(position_y);
    })
}

pub fn save_mini_window_geometry(
    app: &tauri::AppHandle,
    position: Option<(i32, i32)>,
    size: Option<(u32, u32)>,
) -> Result<AppSettings, String> {
    update_settings(app, |settings| {
        if let Some((position_x, position_y)) = position {
            settings.mini_window.position_x = Some(position_x);
            settings.mini_window.position_y = Some(position_y);
        }
        if let Some((width, height)) = size {
            settings.mini_window.width = Some(width);
            settings.mini_window.height = Some(height);
        }
    })
}

pub fn save_main_window_geometry(
    app: &tauri::AppHandle,
    position: Option<(i32, i32)>,
    size: Option<(u32, u32)>,
    maximized: Option<bool>,
) -> Result<AppSettings, String> {
    update_settings(app, |settings| {
        if let Some((position_x, position_y)) = position {
            settings.main_window.position_x = Some(position_x);
            settings.main_window.position_y = Some(position_y);
        }
        if let Some((width, height)) = size {
            settings.main_window.width = Some(width);
            settings.main_window.height = Some(height);
        }
        if let Some(maximized) = maximized {
            settings.main_window.maximized = maximized;
        }
    })
}

pub fn save_mini_window_enabled(
    app: &tauri::AppHandle,
    enabled: bool,
) -> Result<AppSettings, String> {
    update_settings(app, |settings| {
        settings.mini_window.enabled = enabled;
    })
}

pub fn save_overview_reset_credit_list_collapsed(
    app: &tauri::AppHandle,
    collapsed: bool,
) -> Result<AppSettings, String> {
    update_settings(app, |settings| {
        settings.overview_ui.reset_credit_list_collapsed = collapsed;
    })
}

fn update_settings(
    app: &tauri::AppHandle,
    update: impl FnOnce(&mut AppSettings),
) -> Result<AppSettings, String> {
    let _guard = SETTINGS_FILE_LOCK
        .lock()
        .map_err(|_| "Settings file lock is poisoned.".to_string())?;
    let mut settings = load_settings(app)?;
    update(&mut settings);
    save_settings_unlocked(app, settings).map(|state| state.settings)
}

pub(crate) fn normalize_app_settings(settings: AppSettings) -> AppSettings {
    normalize_settings(settings)
}

pub fn resolve_codex_auth_path(settings: &AppSettings) -> PathBuf {
    if let Some(path) = env::var_os(CODEX_AUTH_PATH_ENV) {
        return PathBuf::from(path);
    }

    if let Some(path) = non_empty_path(&settings.codex_auth_path_override) {
        return path;
    }

    default_codex_auth_path()
}

pub fn resolve_database_path(
    app: &tauri::AppHandle,
    settings: &AppSettings,
) -> Result<PathBuf, String> {
    if let Some(path) = env::var_os(DATABASE_PATH_ENV) {
        return Ok(PathBuf::from(path));
    }

    if let Some(path) = non_empty_path(&settings.database_path_override) {
        return Ok(path);
    }

    default_data_dir(app).map(|path| path.join(storage::DEFAULT_DATABASE_FILE_NAME))
}

pub fn default_data_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    if let Some(path) = portable_data_dir() {
        return Ok(path);
    }

    app.path()
        .app_data_dir()
        .map_err(|error| format!("Failed to resolve app data directory: {error}"))
}

pub fn default_export_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    default_data_dir(app).map(|path| path.join("exports"))
}

pub fn default_codex_auth_path() -> PathBuf {
    if let Some(path) = env::var_os(CODEX_HOME_ENV) {
        return PathBuf::from(path).join("auth.json");
    }

    home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".codex")
        .join("auth.json")
}

fn settings_state_from_settings(
    app: &tauri::AppHandle,
    settings: AppSettings,
) -> Result<SettingsState, String> {
    let portable_data_dir = portable_data_dir();
    let settings_path = settings_path(app)?;
    let effective_codex_auth_path = resolve_codex_auth_path(&settings);
    let effective_database_path = resolve_database_path(app, &settings)?;
    let manual_subscription = subscription::manual_subscription_info(
        &settings.manual_subscription.raw_text,
        &settings.manual_subscription.chatgpt_plan,
        &settings.manual_subscription.billing_period,
        &settings.manual_subscription.renewal_or_expiration_date,
        settings.manual_subscription.renewal_or_expiration_at_ms,
    );
    let subscription_period = manual_subscription
        .as_ref()
        .map(|current| {
            subscription::sync_subscription_period(
                &effective_database_path,
                current,
                crate::now_ms(),
            )
        })
        .transpose()?;

    Ok(SettingsState {
        manual_subscription,
        subscription_period,
        settings,
        settings_path: settings_path.display().to_string(),
        effective_codex_auth_path: effective_codex_auth_path.display().to_string(),
        effective_database_path: effective_database_path.display().to_string(),
        portable_mode: portable_data_dir.is_some(),
        portable_data_dir: portable_data_dir.map(|path| path.display().to_string()),
    })
}

fn normalize_settings(mut settings: AppSettings) -> AppSettings {
    settings.schema_version = SETTINGS_SCHEMA_VERSION;
    settings.locale = normalize_locale(settings.locale);
    settings.codex_auth_path_override = normalize_optional_path(settings.codex_auth_path_override);
    settings.database_path_override = normalize_optional_path(settings.database_path_override);
    (
        settings.manual_subscription.raw_text,
        settings.manual_subscription.chatgpt_plan,
        settings.manual_subscription.billing_period,
        settings.manual_subscription.renewal_or_expiration_date,
        settings.manual_subscription.renewal_or_expiration_at_ms,
    ) = subscription::normalized_subscription_fields(
        settings.manual_subscription.raw_text,
        settings.manual_subscription.chatgpt_plan,
        settings.manual_subscription.billing_period,
        settings.manual_subscription.renewal_or_expiration_date,
        settings.manual_subscription.renewal_or_expiration_at_ms,
    );
    settings.auto_refresh_interval_minutes =
        settings.auto_refresh_interval_minutes.clamp(1, 24 * 60);
    settings.history_retention_days = settings
        .history_retention_days
        .map(|days| days.clamp(1, 3650));
    settings.weekly_quota.min_observed_tokens = settings.weekly_quota.min_observed_tokens.max(1);
    settings.weekly_quota.fallback_total_tokens = settings
        .weekly_quota
        .fallback_total_tokens
        .filter(|value| value.is_finite() && *value > 0.0);
    settings.usage_alerts.primary_remaining_percent_warning = normalize_percent_threshold(
        settings.usage_alerts.primary_remaining_percent_warning,
        20.0,
    );
    settings.usage_alerts.secondary_remaining_percent_warning = normalize_percent_threshold(
        settings.usage_alerts.secondary_remaining_percent_warning,
        20.0,
    );
    if settings.main_window.position_x.is_none() || settings.main_window.position_y.is_none() {
        settings.main_window.position_x = None;
        settings.main_window.position_y = None;
    }
    if settings.main_window.width.is_none() || settings.main_window.height.is_none() {
        settings.main_window.width = None;
        settings.main_window.height = None;
    } else {
        settings.main_window.width = settings
            .main_window
            .width
            .map(|width| width.clamp(820, 8_192));
        settings.main_window.height = settings
            .main_window
            .height
            .map(|height| height.clamp(560, 8_192));
    }
    settings.mini_window.display_mode = match settings.mini_window.display_mode.trim() {
        "horizontal" => "horizontal",
        "vertical" => "vertical",
        _ => "ring",
    }
    .to_string();
    settings.mini_window.content_padding_px = settings.mini_window.content_padding_px.clamp(0, 16);
    settings.mini_window.border_radius_px = settings.mini_window.border_radius_px.clamp(0, 24);
    if settings.mini_window.position_x.is_none() || settings.mini_window.position_y.is_none() {
        settings.mini_window.position_x = None;
        settings.mini_window.position_y = None;
    }
    if settings.mini_window.width.is_none() || settings.mini_window.height.is_none() {
        settings.mini_window.width = None;
        settings.mini_window.height = None;
    } else {
        settings.mini_window.width = settings
            .mini_window
            .width
            .map(|width| width.clamp(24, 2_048));
        settings.mini_window.height = settings
            .mini_window
            .height
            .map(|height| height.clamp(24, 2_048));
    }

    settings.price_profiles = normalize_price_profiles(settings.price_profiles);
    if !settings
        .price_profiles
        .iter()
        .any(|profile| profile.id == settings.active_price_profile_id)
    {
        settings.active_price_profile_id = settings
            .price_profiles
            .first()
            .map(|profile| profile.id.clone())
            .unwrap_or_else(|| "gpt-5.5".to_string());
    }

    settings
}

fn normalize_locale(locale: String) -> String {
    match locale.trim() {
        "zh-CN" | "en-US" => locale.trim().to_string(),
        _ => DEFAULT_LOCALE.to_string(),
    }
}

fn normalize_price_profiles(profiles: Vec<PriceProfileSetting>) -> Vec<PriceProfileSetting> {
    let mut normalized = profiles
        .into_iter()
        .filter_map(|mut profile| {
            profile.id = profile.id.trim().to_string();
            profile.label = profile.label.trim().to_string();
            if profile.id.is_empty() || profile.label.is_empty() {
                return None;
            }
            if !profile.input_per_million.is_finite()
                || !profile.cached_input_per_million.is_finite()
                || !profile.output_per_million.is_finite()
            {
                return None;
            }

            profile.input_per_million = profile.input_per_million.max(0.0);
            profile.cached_input_per_million = profile.cached_input_per_million.max(0.0);
            profile.output_per_million = profile.output_per_million.max(0.0);
            Some(profile)
        })
        .collect::<Vec<_>>();

    if normalized.is_empty() {
        normalized = default_price_profiles();
    }

    normalized
}

fn normalize_optional_path(path: Option<String>) -> Option<String> {
    path.map(|path| path.trim().to_string())
        .filter(|path| !path.is_empty())
}

fn normalize_percent_threshold(value: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 100.0)
    } else {
        fallback
    }
}

fn atomic_write_string(path: &Path, content: &str) -> Result<(), String> {
    let temp_path = temporary_settings_path(path);
    let write_result = (|| -> Result<(), String> {
        let mut file = fs::File::create(&temp_path).map_err(|error| {
            format!(
                "Failed to create temporary settings file '{}': {error}",
                temp_path.display()
            )
        })?;
        file.write_all(content.as_bytes()).map_err(|error| {
            format!(
                "Failed to write temporary settings file '{}': {error}",
                temp_path.display()
            )
        })?;
        file.sync_all().map_err(|error| {
            format!(
                "Failed to flush temporary settings file '{}': {error}",
                temp_path.display()
            )
        })?;
        drop(file);

        fs::rename(&temp_path, path).map_err(|error| {
            format!(
                "Failed to replace settings '{}' with temporary file '{}': {error}",
                path.display(),
                temp_path.display()
            )
        })
    })();

    if write_result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }

    write_result
}

fn temporary_settings_path(path: &Path) -> PathBuf {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(DEFAULT_SETTINGS_FILE_NAME);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();

    path.with_file_name(format!(".{file_name}.{}.{}.tmp", std::process::id(), nonce))
}

fn non_empty_path(path: &Option<String>) -> Option<PathBuf> {
    path.as_deref()
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

fn portable_data_dir() -> Option<PathBuf> {
    candidate_executable_paths()
        .into_iter()
        .find_map(|path| portable_data_dir_from_exe(&path))
}

fn portable_data_dir_from_exe(exe_path: &Path) -> Option<PathBuf> {
    let exe_dir = exe_path.parent()?;
    if exe_dir.join(PORTABLE_MARKER_FILE_NAME).is_file() {
        Some(exe_dir.join(PORTABLE_DATA_DIR_NAME))
    } else {
        None
    }
}

fn candidate_executable_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(path) = env::current_exe() {
        paths.push(path);
    }
    if let Some(path) = env::args_os().next().map(PathBuf::from) {
        let path = absolute_arg_path(path);
        if !paths.iter().any(|existing| existing == &path) {
            paths.push(path);
        }
    }
    paths
}

fn absolute_arg_path(path: PathBuf) -> PathBuf {
    if path.is_absolute() {
        path
    } else {
        env::current_dir()
            .map(|current_dir| current_dir.join(&path))
            .unwrap_or(path)
    }
}

fn default_price_profiles() -> Vec<PriceProfileSetting> {
    vec![
        PriceProfileSetting {
            id: "gpt-5.5".to_string(),
            label: "GPT-5.5".to_string(),
            input_per_million: 5.0,
            cached_input_per_million: 0.5,
            output_per_million: 30.0,
        },
        PriceProfileSetting {
            id: "gpt-5.4".to_string(),
            label: "GPT-5.4".to_string(),
            input_per_million: 2.5,
            cached_input_per_million: 0.25,
            output_per_million: 15.0,
        },
        PriceProfileSetting {
            id: "gpt-5.4-mini".to_string(),
            label: "GPT-5.4 mini".to_string(),
            input_per_million: 0.75,
            cached_input_per_million: 0.075,
            output_per_million: 4.5,
        },
    ]
}

fn home_dir() -> Option<PathBuf> {
    env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_defaults_when_settings_file_is_missing() {
        let path = temp_settings_path("missing-settings.json");
        let _ = fs::remove_file(&path);

        let settings = load_settings_file(&path).expect("default settings");

        assert_eq!(settings.schema_version, SETTINGS_SCHEMA_VERSION);
        assert_eq!(settings.locale, "zh-CN");
        assert!(!settings.launch_on_startup);
        assert!(!settings.start_minimized_to_tray);
        assert!(settings.collect_on_startup);
        assert!(settings.save_raw_responses);
        assert_eq!(settings.price_profiles.len(), 3);
        assert_eq!(
            settings.usage_alerts.primary_remaining_percent_warning,
            20.0
        );
        assert_eq!(settings.mini_window.display_mode, "ring");
        assert_eq!(settings.mini_window.content_padding_px, 2);
        assert_eq!(settings.mini_window.border_radius_px, 6);
        assert_eq!(settings.mini_window.position_x, None);
        assert_eq!(settings.mini_window.width, None);
        assert!(!settings.mini_window.enabled);
        assert_eq!(settings.main_window.position_x, None);
        assert_eq!(settings.main_window.width, None);
        assert!(!settings.main_window.maximized);
        assert!(!settings.overview_ui.reset_credit_list_collapsed);
        assert_eq!(settings.manual_subscription.billing_period, "");
    }

    #[test]
    fn migrates_legacy_mini_window_appearance_settings() {
        let path = temp_settings_path("legacy-mini-window-settings.json");
        let _ = fs::remove_file(&path);
        fs::write(
            &path,
            r#"{
                "miniWindowAppearance": {
                    "contentPaddingPx": 5,
                    "borderRadiusPx": 9
                }
            }"#,
        )
        .expect("write legacy settings");

        let settings = load_settings_file(&path).expect("load legacy settings");

        assert_eq!(settings.mini_window.display_mode, "ring");
        assert_eq!(settings.mini_window.content_padding_px, 5);
        assert_eq!(settings.mini_window.border_radius_px, 9);
        assert_eq!(settings.mini_window.position_x, None);

        let _ = fs::remove_file(path);
    }

    #[test]
    fn saves_and_loads_normalized_settings() {
        let path = temp_settings_path("settings-roundtrip.json");
        let _ = fs::remove_file(&path);
        let settings = AppSettings {
            schema_version: 0,
            locale: " unsupported ".to_string(),
            codex_auth_path_override: Some("  C:/codex/auth.json  ".to_string()),
            database_path_override: Some(" ".to_string()),
            launch_on_startup: true,
            start_minimized_to_tray: true,
            auto_refresh_interval_minutes: 0,
            history_retention_days: Some(99_999),
            usage_alerts: UsageAlertSettings {
                primary_remaining_percent_warning: f64::NAN,
                secondary_remaining_percent_warning: 200.0,
                ..UsageAlertSettings::default()
            },
            main_window: MainWindowSettings {
                position_x: Some(120),
                position_y: None,
                width: Some(100),
                height: Some(10_000),
                maximized: true,
            },
            mini_window: MiniWindowSettings {
                enabled: true,
                display_mode: " unsupported ".to_string(),
                content_padding_px: 100,
                border_radius_px: 100,
                position_x: Some(120),
                position_y: None,
                width: Some(10_000),
                height: Some(10),
            },
            price_profiles: vec![PriceProfileSetting {
                id: " custom ".to_string(),
                label: " Custom ".to_string(),
                input_per_million: 1.0,
                cached_input_per_million: 0.1,
                output_per_million: 2.0,
            }],
            active_price_profile_id: "missing".to_string(),
            manual_subscription: ManualSubscriptionSettings {
                chatgpt_plan: "ChatGPT Pro".to_string(),
                billing_period: "ANNUAL".to_string(),
                renewal_or_expiration_date: "2026-08-10".to_string(),
                ..ManualSubscriptionSettings::default()
            },
            ..AppSettings::default()
        };

        save_settings_file(&path, &settings).expect("save settings");
        let loaded = load_settings_file(&path).expect("load settings");

        assert_eq!(loaded.schema_version, SETTINGS_SCHEMA_VERSION);
        assert_eq!(loaded.locale, "zh-CN");
        assert_eq!(
            loaded.codex_auth_path_override.as_deref(),
            Some("C:/codex/auth.json")
        );
        assert!(loaded.database_path_override.is_none());
        assert!(loaded.launch_on_startup);
        assert!(loaded.start_minimized_to_tray);
        assert_eq!(loaded.auto_refresh_interval_minutes, 1);
        assert_eq!(loaded.history_retention_days, Some(3650));
        assert_eq!(loaded.usage_alerts.primary_remaining_percent_warning, 20.0);
        assert_eq!(
            loaded.usage_alerts.secondary_remaining_percent_warning,
            100.0
        );
        assert_eq!(loaded.active_price_profile_id, "custom");
        assert_eq!(loaded.manual_subscription.billing_period, "yearly");
        assert_eq!(loaded.main_window.position_x, None);
        assert_eq!(loaded.main_window.position_y, None);
        assert_eq!(loaded.main_window.width, Some(820));
        assert_eq!(loaded.main_window.height, Some(8_192));
        assert!(loaded.main_window.maximized);
        assert_eq!(loaded.mini_window.display_mode, "ring");
        assert_eq!(loaded.mini_window.content_padding_px, 16);
        assert_eq!(loaded.mini_window.border_radius_px, 24);
        assert_eq!(loaded.mini_window.position_x, None);
        assert_eq!(loaded.mini_window.position_y, None);
        assert_eq!(loaded.mini_window.width, Some(2_048));
        assert_eq!(loaded.mini_window.height, Some(24));
        assert!(loaded.mini_window.enabled);

        let _ = fs::remove_file(path);
    }

    #[test]
    fn save_settings_file_replaces_existing_file_atomically() {
        let dir = temp_test_dir("atomic-replace");
        let path = dir.join(DEFAULT_SETTINGS_FILE_NAME);
        fs::write(&path, "{\"locale\":\"en-US\",\"launchOnStartup\":false}")
            .expect("write existing settings");
        let settings = AppSettings {
            launch_on_startup: true,
            ..AppSettings::default()
        };

        save_settings_file(&path, &settings).expect("replace settings");
        let loaded = load_settings_file(&path).expect("load replaced settings");
        let leftover_temp_files = fs::read_dir(&dir)
            .expect("read temp dir")
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".settings.json.")
            })
            .count();

        assert!(loaded.launch_on_startup);
        assert_eq!(leftover_temp_files, 0);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn loads_settings_with_utf8_bom() {
        let path = temp_settings_path("settings-with-bom.json");
        fs::write(&path, "\u{feff}{\"startMinimizedToTray\":true}").expect("write settings");

        let settings = load_settings_file(&path).expect("load settings");

        assert!(settings.start_minimized_to_tray);

        let _ = fs::remove_file(path);
    }

    #[test]
    fn portable_data_dir_requires_marker_file() {
        let dir = temp_test_dir("portable-no-marker");
        let exe_path = dir.join("codex-usage-monitor.exe");

        let portable_dir = portable_data_dir_from_exe(&exe_path);

        assert!(portable_dir.is_none());

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn portable_data_dir_uses_data_sibling_when_marker_exists() {
        let dir = temp_test_dir("portable-marker");
        let exe_path = dir.join("codex-usage-monitor.exe");
        fs::write(
            dir.join(PORTABLE_MARKER_FILE_NAME),
            "{ \"portable\": true }",
        )
        .expect("write marker");

        let portable_dir = portable_data_dir_from_exe(&exe_path).expect("portable data dir");

        assert_eq!(portable_dir, dir.join(PORTABLE_DATA_DIR_NAME));

        let _ = fs::remove_dir_all(dir);
    }

    fn temp_settings_path(file_name: &str) -> PathBuf {
        env::temp_dir().join(file_name)
    }

    fn temp_test_dir(name: &str) -> PathBuf {
        let path = env::temp_dir().join(format!(
            "codex-usage-monitor-settings-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp test dir");
        path
    }
}
