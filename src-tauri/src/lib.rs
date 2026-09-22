mod api_client;
mod codex_sessions;
mod collection_plan;
mod credentials;
mod endpoints;
mod history_sync;
mod metrics;
mod migrations;
mod notifications;
mod parsers;
mod projector;
mod quota_resets;
mod replay;
mod report_export;
mod scheduler;
mod settings;
mod startup;
mod storage;
mod subscription;
mod tray;
mod tray_icon;
mod trends;

use api_client::{CodexUsageResult, EndpointResult, EndpointResultSource};
use credentials::{CodexCredentials, CredentialStatus};
use endpoints::{core_endpoints, DAILY_WORKSPACE_USAGE, RATE_LIMIT_RESET_CREDITS, WHAM_USAGE};
use metrics::{
    DerivedDashboardMetrics, MetricConfig, PriceProfileConfig, UsageAlertConfig, WeeklyQuotaConfig,
};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    sync::Mutex,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{Emitter, Manager};

pub(crate) const SETTINGS_UPDATED_EVENT: &str = "settings-updated";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CodexDashboardResult {
    success: bool,
    queried_at: i64,
    credential_status: CredentialStatus,
    credential_message: Option<String>,
    auth_path: String,
    auth_mode: Option<String>,
    account_id: Option<String>,
    last_refresh: Option<String>,
    usage: EndpointResult,
    daily_workspace: EndpointResult,
    reset_credits: EndpointResult,
    manual_subscription: Option<subscription::ManualSubscriptionInfo>,
    subscription_period: Option<storage::SubscriptionPeriodRecord>,
    derived_metrics: DerivedDashboardMetrics,
    snapshot: Option<storage::StoredSnapshotInfo>,
    storage_error: Option<String>,
    error: Option<String>,
}

struct DashboardRefreshState {
    gate: tokio::sync::Mutex<()>,
    latest: Mutex<Option<CompletedDashboardRefresh>>,
    client: reqwest::Client,
}

struct CompletedDashboardRefresh {
    completed_at: Instant,
    result: CodexDashboardResult,
}

impl Default for DashboardRefreshState {
    fn default() -> Self {
        Self {
            gate: tokio::sync::Mutex::new(()),
            latest: Mutex::new(None),
            client: reqwest::Client::new(),
        }
    }
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if !startup::args_request_minimized(args) {
                tray::show_main_window(app);
            }
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .args([startup::START_MINIMIZED_ARG])
                .app_name("Codex Usage Monitor")
                .build(),
        )
        .manage(scheduler::SchedulerState::default())
        .manage(notifications::NotificationState::default())
        .manage(tray::AppExitState::default())
        .manage(tray::TrayUsageState::default())
        .manage(DashboardRefreshState::default())
        .manage(tray::MainWindowGeometryState::default())
        .manage(tray::MiniWindowGeometryState::default())
        .setup(|app| {
            tray::setup(app)?;
            match settings::load_settings(app.handle()) {
                Ok(app_settings) => {
                    let _ = startup::sync_autostart(app.handle(), &app_settings);
                    tray::restore_main_window_geometry(app.handle(), &app_settings);
                    tray::restore_mini_window_geometry(app.handle(), &app_settings);
                    tray::apply_mini_window_visibility(
                        app.handle(),
                        app_settings.mini_window.enabled,
                    );
                    startup::apply_initial_window_visibility(app.handle(), &app_settings);
                }
                Err(_) => {
                    startup::apply_initial_window_visibility(
                        app.handle(),
                        &settings::AppSettings::default(),
                    );
                }
            }
            let scheduler_state = app.state::<scheduler::SchedulerState>().inner().clone();
            scheduler::recover_unfinished_runs(app.handle(), &scheduler_state);
            scheduler::start_if_configured(app.handle().clone(), scheduler_state);
            tray::refresh_status(app.handle());
            Ok(())
        })
        .on_window_event(tray::handle_window_event)
        .invoke_handler(tauri::generate_handler![
            refresh_codex_usage,
            refresh_dashboard,
            scheduler_status,
            start_scheduler,
            stop_scheduler,
            run_scheduler_now,
            notification_status,
            storage_foundation_status,
            storage_maintenance_status,
            get_settings,
            save_settings,
            reset_settings,
            parse_subscription_import,
            reproject_snapshot,
            reproject_all_snapshots,
            list_snapshots,
            list_collection_runs,
            list_endpoint_samples,
            get_snapshot_detail,
            get_daily_usage_history_bounds,
            get_usage_report,
            get_usage_trends,
            get_usage_window_history,
            get_quota_reset_events,
            get_mini_usage,
            show_mini_window,
            hide_mini_window,
            toggle_mini_window,
            save_mini_window_mode,
            save_overview_reset_credit_list_collapsed,
            recenter_mini_window,
            open_main_window,
            get_history_sync_status,
            run_history_backfill,
            list_codex_threads,
            enrich_codex_threads,
            get_codex_thread_detail,
            get_codex_thread_timeline,
            export_usage_report,
            save_usage_report_export
        ])
        .build(tauri::generate_context!())
        .expect("failed to build Codex Usage Monitor");

    app.run(|app, event| {
        tray::handle_run_event(app, &event);
    });
}

#[tauri::command]
fn storage_foundation_status() -> storage::StorageFoundationStatus {
    storage::foundation_status()
}

#[tauri::command]
fn storage_maintenance_status(
    app: tauri::AppHandle,
) -> Result<storage::StorageMaintenanceStatus, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    storage::maintenance_status(&db_path)
}

#[tauri::command]
fn list_codex_threads(
    limit: Option<u32>,
    include_archived: bool,
) -> Result<codex_sessions::CodexThreadListResult, String> {
    codex_sessions::list_threads(limit, include_archived)
}

#[tauri::command]
fn enrich_codex_threads(
    app: tauri::AppHandle,
    thread_ids: Vec<String>,
) -> Result<Vec<codex_sessions::CodexThreadSummary>, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    codex_sessions::enrich_threads(thread_ids, Some(&db_path))
}

#[tauri::command]
fn get_codex_thread_detail(
    app: tauri::AppHandle,
    thread_id: String,
    max_messages: Option<u32>,
    max_calls: Option<u32>,
) -> Result<codex_sessions::CodexThreadDetail, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    codex_sessions::thread_detail(&thread_id, max_messages, max_calls, Some(&db_path))
}

#[tauri::command]
fn get_codex_thread_timeline(
    thread_id: String,
    offset: Option<u32>,
    limit: Option<u32>,
) -> Result<codex_sessions::CodexThreadTimelinePage, String> {
    codex_sessions::thread_timeline(&thread_id, offset, limit)
}

#[tauri::command]
fn get_settings(app: tauri::AppHandle) -> Result<settings::SettingsState, String> {
    settings::settings_state(&app)
}

#[tauri::command]
fn save_settings(
    app: tauri::AppHandle,
    scheduler_state: tauri::State<scheduler::SchedulerState>,
    mut app_settings: settings::AppSettings,
) -> Result<settings::SettingsState, String> {
    if let Ok(current_settings) = settings::load_settings(&app) {
        app_settings.mini_window.position_x = current_settings.mini_window.position_x;
        app_settings.mini_window.position_y = current_settings.mini_window.position_y;
        app_settings.mini_window.width = current_settings.mini_window.width;
        app_settings.mini_window.height = current_settings.mini_window.height;
        app_settings.main_window = current_settings.main_window;
        app_settings.overview_ui = current_settings.overview_ui;
    }
    let settings_state = save_settings_with_external_side_effects(&app, app_settings)?;
    scheduler::configure_with_settings(
        app.clone(),
        scheduler_state.inner().clone(),
        &settings_state.settings,
        false,
    )?;
    tray::apply_mini_window_visibility(&app, settings_state.settings.mini_window.enabled);
    tray::refresh_status(&app);
    let _ = app.emit(SETTINGS_UPDATED_EVENT, settings_state.settings.clone());
    Ok(settings_state)
}

#[tauri::command]
fn reset_settings(
    app: tauri::AppHandle,
    scheduler_state: tauri::State<scheduler::SchedulerState>,
) -> Result<settings::SettingsState, String> {
    let settings_state =
        save_settings_with_external_side_effects(&app, settings::AppSettings::default())?;
    scheduler::configure_with_settings(
        app.clone(),
        scheduler_state.inner().clone(),
        &settings_state.settings,
        false,
    )?;
    tray::apply_mini_window_visibility(&app, settings_state.settings.mini_window.enabled);
    tray::refresh_status(&app);
    let _ = app.emit(SETTINGS_UPDATED_EVENT, settings_state.settings.clone());
    Ok(settings_state)
}

#[tauri::command]
fn parse_subscription_import(raw_text: String) -> subscription::SubscriptionImportPreview {
    subscription::parse_subscription_import(&raw_text)
}

fn save_settings_with_external_side_effects(
    app: &tauri::AppHandle,
    app_settings: settings::AppSettings,
) -> Result<settings::SettingsState, String> {
    let app_settings = settings::normalize_app_settings(app_settings);
    let previous_settings = settings::load_settings(app).unwrap_or_default();
    let autostart_changed = previous_settings.launch_on_startup != app_settings.launch_on_startup;
    let previous_autostart_enabled = if autostart_changed {
        Some(startup::autostart_enabled(app)?)
    } else {
        None
    };

    if autostart_changed {
        startup::set_autostart_enabled(app, app_settings.launch_on_startup)?;
    }

    match settings::save_settings(app, app_settings) {
        Ok(settings_state) => Ok(settings_state),
        Err(error) => {
            let Some(previous_autostart_enabled) = previous_autostart_enabled else {
                return Err(error);
            };

            match startup::set_autostart_enabled(app, previous_autostart_enabled) {
                Ok(()) => Err(error),
                Err(rollback_error) => Err(format!(
                    "{error}; additionally failed to roll back autostart state: {rollback_error}"
                )),
            }
        }
    }
}

#[tauri::command]
fn reproject_snapshot(
    app: tauri::AppHandle,
    snapshot_id: String,
) -> Result<Option<replay::ReprojectSnapshotResult>, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    let metric_config = metric_config(&app_settings);
    replay::reproject_snapshot(&db_path, &snapshot_id, &metric_config)
}

#[tauri::command]
fn reproject_all_snapshots(
    app: tauri::AppHandle,
    limit: Option<u32>,
) -> Result<replay::ReprojectBatchResult, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    let metric_config = metric_config(&app_settings);
    replay::reproject_all_snapshots(&db_path, limit.unwrap_or(500), &metric_config)
}

#[tauri::command]
fn list_snapshots(
    app: tauri::AppHandle,
    limit: Option<u32>,
) -> Result<Vec<storage::SnapshotSummary>, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    storage::list_snapshots(&db_path, limit.unwrap_or(50))
}

#[tauri::command]
fn list_collection_runs(
    app: tauri::AppHandle,
    limit: Option<u32>,
) -> Result<Vec<storage::CollectionRunRecord>, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    storage::list_collection_runs(&db_path, limit.unwrap_or(50))
}

#[tauri::command]
fn list_endpoint_samples(
    app: tauri::AppHandle,
    limit: Option<u32>,
) -> Result<Vec<storage::EndpointSampleRecord>, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    storage::list_endpoint_samples(&db_path, limit.unwrap_or(500))
}

#[tauri::command]
fn get_snapshot_detail(
    app: tauri::AppHandle,
    snapshot_id: String,
) -> Result<Option<storage::SnapshotDetail>, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    storage::get_snapshot_detail(&db_path, &snapshot_id)
}

#[tauri::command]
fn get_daily_usage_history_bounds(
    app: tauri::AppHandle,
) -> Result<storage::DailyUsageHistoryBounds, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    storage::daily_usage_history_bounds(&db_path)
}

#[tauri::command]
fn get_usage_report(
    app: tauri::AppHandle,
    from_date: Option<String>,
    to_date: Option<String>,
    top_n: Option<u32>,
) -> Result<storage::UsageReport, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    storage::get_usage_report(
        &db_path,
        storage::UsageReportQuery {
            from_date,
            to_date,
            top_n,
        },
    )
}

#[tauri::command]
fn get_usage_trends(
    app: tauri::AppHandle,
    from_date: Option<String>,
    to_date: Option<String>,
) -> Result<trends::UsageTrends, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    let report = storage::get_usage_report(
        &db_path,
        storage::UsageReportQuery {
            from_date,
            to_date,
            top_n: Some(1),
        },
    )?;
    Ok(trends::build_usage_trends(
        &report.daily_totals,
        &report.latest_usage_windows,
        now_ms(),
    ))
}

#[tauri::command]
fn get_usage_window_history(
    app: tauri::AppHandle,
    limit: Option<u32>,
    from_ms: Option<i64>,
    to_ms: Option<i64>,
) -> Result<Vec<storage::ReportUsageWindow>, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    storage::list_usage_window_history(&db_path, limit.unwrap_or(500), from_ms, to_ms)
}

#[tauri::command]
fn get_quota_reset_events(
    app: tauri::AppHandle,
    limit: Option<u32>,
) -> Result<Vec<quota_resets::QuotaResetEvent>, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    let history = storage::list_usage_window_history(&db_path, 50_000, None, None)?;
    let mut events = quota_resets::detect_reset_events(&history);
    let keep = usize::try_from(limit.unwrap_or(100).clamp(1, 1_000)).unwrap_or(100);
    if events.len() > keep {
        events.drain(0..events.len() - keep);
    }
    Ok(events)
}

#[tauri::command]
fn get_mini_usage(app: tauri::AppHandle) -> quota_resets::MiniUsageSummary {
    let live = tray::usage_summary(&app);
    let history_result = settings::load_settings(&app)
        .and_then(|app_settings| settings::resolve_database_path(&app, &app_settings))
        .and_then(|db_path| storage::list_usage_window_history(&db_path, 3_000, None, None));
    let (history, storage_error) = match history_result {
        Ok(history) => (history, None),
        Err(error) => (Vec::new(), Some(error)),
    };

    quota_resets::build_mini_usage(&history, live.as_ref(), now_ms(), storage_error)
}

#[tauri::command]
fn get_history_sync_status(
    app: tauri::AppHandle,
) -> Result<history_sync::HistorySyncStatus, String> {
    history_sync::sync_status(&app)
}

#[tauri::command]
async fn run_history_backfill(
    app: tauri::AppHandle,
    max_windows: Option<u32>,
) -> Result<history_sync::HistoryBackfillResult, String> {
    history_sync::run_backfill(app, max_windows).await
}

#[tauri::command]
fn export_usage_report(
    app: tauri::AppHandle,
    format: String,
    from_date: Option<String>,
    to_date: Option<String>,
    top_n: Option<u32>,
) -> Result<report_export::UsageReportExport, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    let report = storage::get_usage_report(
        &db_path,
        storage::UsageReportQuery {
            from_date,
            to_date,
            top_n,
        },
    )?;
    let usage_trends =
        trends::build_usage_trends(&report.daily_totals, &report.latest_usage_windows, now_ms());

    report_export::export_usage_report_with_trends(&report, Some(&usage_trends), &format)
}

#[tauri::command]
fn save_usage_report_export(
    app: tauri::AppHandle,
    format: String,
    from_date: Option<String>,
    to_date: Option<String>,
    top_n: Option<u32>,
) -> Result<report_export::SavedUsageReportExport, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    let report = storage::get_usage_report(
        &db_path,
        storage::UsageReportQuery {
            from_date,
            to_date,
            top_n,
        },
    )?;
    let usage_trends =
        trends::build_usage_trends(&report.daily_totals, &report.latest_usage_windows, now_ms());
    let export_dir = settings::default_export_dir(&app)?;

    report_export::save_usage_report_export_with_trends(
        &report,
        Some(&usage_trends),
        &format,
        &export_dir,
    )
}

#[tauri::command]
async fn refresh_dashboard(app: tauri::AppHandle) -> CodexDashboardResult {
    collect_dashboard(&app).await
}

#[tauri::command]
fn show_mini_window(app: tauri::AppHandle) -> Result<(), String> {
    tray::show_mini_window(&app)
}

#[tauri::command]
fn hide_mini_window(app: tauri::AppHandle) -> Result<(), String> {
    tray::hide_mini_window(&app)
}

#[tauri::command]
fn toggle_mini_window(app: tauri::AppHandle) -> Result<bool, String> {
    tray::toggle_mini_window(&app)
}

#[tauri::command]
fn save_mini_window_mode(
    app: tauri::AppHandle,
    display_mode: String,
) -> Result<settings::MiniWindowSettings, String> {
    let app_settings = settings::save_mini_window_mode(&app, display_mode)?;
    let mini_window = app_settings.mini_window.clone();
    let _ = app.emit(SETTINGS_UPDATED_EVENT, app_settings);
    Ok(mini_window)
}

#[tauri::command]
fn save_overview_reset_credit_list_collapsed(
    app: tauri::AppHandle,
    collapsed: bool,
) -> Result<settings::AppSettings, String> {
    let app_settings = settings::save_overview_reset_credit_list_collapsed(&app, collapsed)?;
    let _ = app.emit(SETTINGS_UPDATED_EVENT, app_settings.clone());
    Ok(app_settings)
}

#[tauri::command]
fn recenter_mini_window(app: tauri::AppHandle) -> Result<settings::MiniWindowSettings, String> {
    let position = tray::center_mini_window(&app)?;
    let app_settings =
        settings::save_mini_window_visibility(&app, true, Some((position.x, position.y)))?;
    let mini_window = app_settings.mini_window.clone();
    let _ = app.emit(SETTINGS_UPDATED_EVENT, app_settings);
    Ok(mini_window)
}

#[tauri::command]
fn open_main_window(app: tauri::AppHandle) {
    tray::show_main_window(&app);
}

#[tauri::command]
fn scheduler_status(state: tauri::State<scheduler::SchedulerState>) -> scheduler::SchedulerStatus {
    scheduler::status(state.inner())
}

#[tauri::command]
fn start_scheduler(
    app: tauri::AppHandle,
    state: tauri::State<scheduler::SchedulerState>,
) -> Result<scheduler::SchedulerStatus, String> {
    let status = scheduler::start(app.clone(), state.inner().clone())?;
    tray::refresh_status(&app);
    Ok(status)
}

#[tauri::command]
fn stop_scheduler(
    app: tauri::AppHandle,
    state: tauri::State<scheduler::SchedulerState>,
) -> scheduler::SchedulerStatus {
    let status = scheduler::stop(state.inner());
    tray::refresh_status(&app);
    status
}

#[tauri::command]
async fn run_scheduler_now(
    app: tauri::AppHandle,
    state: tauri::State<'_, scheduler::SchedulerState>,
) -> Result<scheduler::SchedulerRunResult, String> {
    let result = scheduler::run_now(app.clone(), state.inner().clone()).await;
    tray::refresh_status(&app);
    result
}

#[tauri::command]
fn notification_status(
    state: tauri::State<notifications::NotificationState>,
) -> notifications::NotificationStatus {
    notifications::status(state.inner())
}

pub(crate) async fn collect_dashboard(app: &tauri::AppHandle) -> CodexDashboardResult {
    let requested_at = Instant::now();
    let Some(state) = app.try_state::<DashboardRefreshState>() else {
        let client = reqwest::Client::new();
        return collect_dashboard_fresh(app, &client).await;
    };
    let _gate = state.gate.lock().await;

    let shared_result = state.latest.lock().ok().and_then(|latest| {
        latest
            .as_ref()
            .filter(|completed| refresh_satisfies_request(completed.completed_at, requested_at))
            .map(|completed| completed.result.clone())
    });
    if let Some(result) = shared_result {
        return result;
    }

    let result = collect_dashboard_fresh(app, &state.client).await;
    if let Ok(mut latest) = state.latest.lock() {
        *latest = Some(CompletedDashboardRefresh {
            completed_at: Instant::now(),
            result: result.clone(),
        });
    }
    result
}

fn refresh_satisfies_request(completed_at: Instant, requested_at: Instant) -> bool {
    completed_at >= requested_at
}

async fn collect_dashboard_fresh(
    app: &tauri::AppHandle,
    client: &reqwest::Client,
) -> CodexDashboardResult {
    let app_settings = match settings::load_settings(app) {
        Ok(settings) => settings,
        Err(error) => {
            let credentials = credentials::settings_error_credentials(error);
            return finalize_dashboard(
                app,
                &settings::AppSettings::default(),
                &credentials,
                api_client::empty_endpoint_result(&WHAM_USAGE, credentials.message.clone()),
                api_client::empty_endpoint_result(
                    &DAILY_WORKSPACE_USAGE,
                    credentials.message.clone(),
                ),
                api_client::empty_endpoint_result(
                    &RATE_LIMIT_RESET_CREDITS,
                    credentials.message.clone(),
                ),
                credentials.message.clone(),
            );
        }
    };
    let credentials = credentials::read_codex_credentials(&app_settings);

    if !matches!(
        credentials.status,
        CredentialStatus::Valid | CredentialStatus::Expired
    ) {
        return finalize_dashboard(
            app,
            &app_settings,
            &credentials,
            api_client::empty_endpoint_result(&WHAM_USAGE, credentials.message.clone()),
            api_client::empty_endpoint_result(&DAILY_WORKSPACE_USAGE, credentials.message.clone()),
            api_client::empty_endpoint_result(
                &RATE_LIMIT_RESET_CREDITS,
                credentials.message.clone(),
            ),
            credentials.message.clone(),
        );
    }

    let token = match credentials.access_token.as_deref() {
        Some(token) if !token.is_empty() => token,
        _ => {
            let error = Some("Codex OAuth access_token is empty.".to_string());
            return finalize_dashboard(
                app,
                &app_settings,
                &credentials,
                api_client::empty_endpoint_result(&WHAM_USAGE, error.clone()),
                api_client::empty_endpoint_result(&DAILY_WORKSPACE_USAGE, error.clone()),
                api_client::empty_endpoint_result(&RATE_LIMIT_RESET_CREDITS, error.clone()),
                error,
            );
        }
    };

    let endpoints = core_endpoints();
    let usage_request = api_client::query_json_endpoint(
        client,
        &endpoints[0],
        token,
        credentials.account_id.as_deref(),
    );
    let daily_workspace_range = daily_workspace_usage_date_range(app, &app_settings);
    let daily_workspace_url = api_client::endpoint_url_with_query(
        &endpoints[1],
        &[
            ("start_date", daily_workspace_range.start_date.as_str()),
            ("end_date", daily_workspace_range.end_date.as_str()),
        ],
    );
    let cached_daily_workspace =
        cached_daily_workspace_result(app, &app_settings, &daily_workspace_url, now_ms())
            .ok()
            .flatten();
    let daily_workspace_request = async {
        match cached_daily_workspace {
            Some(result) => result,
            None => {
                api_client::query_json_endpoint_with_url(
                    client,
                    &endpoints[1],
                    &daily_workspace_url,
                    token,
                    credentials.account_id.as_deref(),
                )
                .await
            }
        }
    };
    let reset_credits_request = api_client::query_json_endpoint(
        client,
        &RATE_LIMIT_RESET_CREDITS,
        token,
        credentials.account_id.as_deref(),
    );
    let (usage, daily_workspace, mut reset_credits) = tokio::join!(
        usage_request,
        daily_workspace_request,
        reset_credits_request
    );
    reset_credits.raw_response = None;
    let credentials = if api_client::endpoint_is_auth_error(&usage)
        || api_client::endpoint_is_auth_error(&daily_workspace)
        || api_client::endpoint_is_auth_error(&reset_credits)
    {
        CodexCredentials {
            status: CredentialStatus::Expired,
            message: Some(
                "Codex OAuth authentication failed. Run `codex login` again.".to_string(),
            ),
            ..credentials
        }
    } else {
        credentials
    };

    finalize_dashboard(
        app,
        &app_settings,
        &credentials,
        usage,
        daily_workspace,
        reset_credits,
        None,
    )
}

fn cached_daily_workspace_result(
    app: &tauri::AppHandle,
    app_settings: &settings::AppSettings,
    request_url: &str,
    now_ms: i64,
) -> Result<Option<EndpointResult>, String> {
    let db_path = settings::resolve_database_path(app, app_settings)?;
    let Some(sample) =
        storage::latest_endpoint_sample_for_url(&db_path, DAILY_WORKSPACE_USAGE.key, request_url)?
    else {
        return Ok(None);
    };

    if !daily_workspace_cache_is_fresh(sample.collected_at_ms, now_ms) {
        return Ok(None);
    }

    let Some(detail) = storage::get_snapshot_detail(&db_path, &sample.snapshot_id)? else {
        return Ok(None);
    };

    Ok(Some(cached_daily_workspace_endpoint_result(sample, detail)))
}

fn daily_workspace_cache_is_fresh(cached_at_ms: i64, now_ms: i64) -> bool {
    now_ms.saturating_sub(cached_at_ms) <= collection_plan::DAILY_WORKSPACE_CACHE_TTL_MS
}

fn cached_daily_workspace_endpoint_result(
    sample: storage::EndpointSampleRecord,
    detail: storage::SnapshotDetail,
) -> EndpointResult {
    let cached_at_ms = sample.collected_at_ms;
    let raw_response = sample
        .raw_json
        .as_deref()
        .and_then(|raw| serde_json::from_str(raw).ok());
    let parsed_response = Some(parsers::ParsedEndpointData::DailyWorkspaceUsage {
        rows: cached_daily_workspace_rows(&sample.id, &detail),
    });
    let parser_warnings = detail
        .parser_warnings
        .into_iter()
        .filter(|warning| warning.endpoint_sample_id == sample.id)
        .map(|warning| parsers::ParserWarning {
            parser_name: warning.parser_name,
            parser_version: warning.parser_version,
            warning_key: warning.warning_key,
            message: warning.message,
            json_path: warning.json_path,
        })
        .collect();

    EndpointResult {
        key: DAILY_WORKSPACE_USAGE.key.to_string(),
        endpoint: sample.url,
        method: sample.method,
        parser_name: sample.parser_name,
        parser_version: sample.parser_version,
        purpose: DAILY_WORKSPACE_USAGE.purpose.to_string(),
        ok: true,
        status: sample.status_code,
        duration_ms: 0,
        raw_response,
        parsed_response,
        parser_warnings,
        error: None,
        source: EndpointResultSource::Cache,
        cached_at_ms: Some(cached_at_ms),
    }
}

fn cached_daily_workspace_rows(
    sample_id: &str,
    detail: &storage::SnapshotDetail,
) -> Vec<parsers::DailyUsageRow> {
    let mut clients_by_date = BTreeMap::<String, Vec<parsers::DailyClientUsage>>::new();
    for client in detail
        .daily_client_rows
        .iter()
        .filter(|row| row.endpoint_sample_id == sample_id)
    {
        clients_by_date
            .entry(client.usage_date.clone())
            .or_default()
            .push(parsers::DailyClientUsage {
                client_id: client.client_id.clone(),
                totals: daily_usage_totals(
                    client.users,
                    client.threads,
                    client.turns,
                    client.credits,
                    client.uncached_text_input_tokens,
                    client.cached_text_input_tokens,
                    client.text_output_tokens,
                    client.text_total_tokens,
                ),
            });
    }

    let mut models_by_date = BTreeMap::<String, Vec<parsers::DailyModelUsage>>::new();
    for model in detail
        .daily_model_rows
        .iter()
        .filter(|row| row.endpoint_sample_id == sample_id)
    {
        models_by_date
            .entry(model.usage_date.clone())
            .or_default()
            .push(parsers::DailyModelUsage {
                model: model.model.clone(),
                totals: parsers::DailyModelTotals {
                    users: model.users,
                    threads: model.threads,
                    turns: model.turns,
                    credits: model.credits,
                },
            });
    }

    detail
        .daily_usage_rows
        .iter()
        .filter(|row| row.endpoint_sample_id == sample_id)
        .map(|row| parsers::DailyUsageRow {
            date: row.usage_date.clone(),
            totals: daily_usage_totals(
                row.users,
                row.threads,
                row.turns,
                row.credits,
                row.uncached_text_input_tokens,
                row.cached_text_input_tokens,
                row.text_output_tokens,
                row.text_total_tokens,
            ),
            clients: clients_by_date.remove(&row.usage_date).unwrap_or_default(),
            models: models_by_date.remove(&row.usage_date).unwrap_or_default(),
        })
        .collect()
}

fn daily_usage_totals(
    users: i64,
    threads: i64,
    turns: i64,
    credits: f64,
    uncached_text_input_tokens: i64,
    cached_text_input_tokens: i64,
    text_output_tokens: i64,
    text_total_tokens: i64,
) -> parsers::DailyUsageTotals {
    parsers::DailyUsageTotals {
        users,
        threads,
        turns,
        credits,
        uncached_text_input_tokens,
        cached_text_input_tokens,
        text_output_tokens,
        text_total_tokens,
    }
}

#[tauri::command]
async fn refresh_codex_usage(app: tauri::AppHandle) -> CodexUsageResult {
    let app_settings = match settings::load_settings(&app) {
        Ok(settings) => settings,
        Err(error) => {
            let credentials = credentials::settings_error_credentials(error);
            return api_client::result_from_credentials(
                &credentials,
                false,
                Vec::new(),
                None,
                credentials.message.clone(),
            );
        }
    };
    let credentials = credentials::read_codex_credentials(&app_settings);

    if !matches!(
        credentials.status,
        CredentialStatus::Valid | CredentialStatus::Expired
    ) {
        return api_client::result_from_credentials(
            &credentials,
            false,
            Vec::new(),
            None,
            credentials.message.clone(),
        );
    }

    let token = match credentials.access_token.as_deref() {
        Some(token) if !token.is_empty() => token,
        _ => {
            return api_client::result_from_credentials(
                &credentials,
                false,
                Vec::new(),
                None,
                Some("Codex OAuth access_token is empty.".to_string()),
            );
        }
    };

    match api_client::query_codex_usage(token, credentials.account_id.as_deref()).await {
        Ok((windows, raw_response)) => api_client::result_from_credentials(
            &credentials,
            true,
            windows,
            Some(raw_response),
            None,
        ),
        Err(error) => {
            let status = if error.is_auth_error {
                CredentialStatus::Expired
            } else {
                credentials.status
            };
            let credentials = CodexCredentials {
                status,
                message: Some(error.message.clone()),
                ..credentials
            };
            api_client::result_from_credentials(
                &credentials,
                false,
                Vec::new(),
                error.raw_response,
                Some(error.message),
            )
        }
    }
}

fn finalize_dashboard(
    app: &tauri::AppHandle,
    app_settings: &settings::AppSettings,
    credentials: &CodexCredentials,
    usage: EndpointResult,
    daily_workspace: EndpointResult,
    reset_credits: EndpointResult,
    error: Option<String>,
) -> CodexDashboardResult {
    let metric_config = metric_config(app_settings);
    let derived_metrics = metrics::derive_dashboard_metrics_with_config(
        usage.parsed_response.as_ref(),
        daily_workspace.parsed_response.as_ref(),
        &metric_config,
    );

    let mut result = CodexDashboardResult {
        success: usage.ok && daily_workspace.ok,
        queried_at: now_ms(),
        credential_status: credentials.status,
        credential_message: credentials.message.clone(),
        auth_path: credentials.auth_path.display().to_string(),
        auth_mode: credentials.auth_mode.clone(),
        account_id: credentials.account_id.clone(),
        last_refresh: credentials.last_refresh.clone(),
        usage,
        daily_workspace,
        reset_credits,
        manual_subscription: subscription::manual_subscription_info(
            &app_settings.manual_subscription.raw_text,
            &app_settings.manual_subscription.chatgpt_plan,
            &app_settings.manual_subscription.billing_period,
            &app_settings.manual_subscription.renewal_or_expiration_date,
            app_settings.manual_subscription.renewal_or_expiration_at_ms,
        ),
        subscription_period: None,
        derived_metrics,
        snapshot: None,
        storage_error: None,
        error,
    };

    persist_dashboard_snapshot(app, app_settings, credentials, &mut result);
    refresh_dashboard_subscription_period(app, app_settings, &mut result);
    record_tray_usage_summary(app, &result);
    record_dashboard_notifications(app, &result);
    result
}

fn refresh_dashboard_subscription_period(
    app: &tauri::AppHandle,
    app_settings: &settings::AppSettings,
    result: &mut CodexDashboardResult,
) {
    let Some(manual_subscription) = result.manual_subscription.as_ref() else {
        return;
    };
    let update = (|| {
        let db_path = settings::resolve_database_path(app, app_settings)?;
        let mut period = subscription::sync_subscription_period(
            &db_path,
            manual_subscription,
            result.queried_at,
        )?;
        let quota_api_is_available =
            result.usage.ok && result.usage.source == EndpointResultSource::Live;
        if quota_api_is_available {
            if let Some(available_period) =
                subscription::record_subscription_availability(&db_path, result.queried_at)?
            {
                period = available_period;
            }
        }
        Ok::<_, String>(period)
    })();

    match update {
        Ok(period) => result.subscription_period = Some(period),
        Err(error) => append_storage_error(result, error),
    }
}

fn append_storage_error(result: &mut CodexDashboardResult, error: String) {
    result.storage_error = Some(match result.storage_error.take() {
        Some(existing) => format!("{existing}; {error}"),
        None => error,
    });
}

fn record_dashboard_notifications(app: &tauri::AppHandle, result: &CodexDashboardResult) {
    let Some(notification_state) = app.try_state::<notifications::NotificationState>() else {
        return;
    };
    let mut candidates = Vec::new();

    if !matches!(result.credential_status, CredentialStatus::Valid) {
        candidates.push(notifications::candidate(
            format!(
                "credential_status:{}",
                credentials::credential_status_key(result.credential_status)
            ),
            "error",
            "Codex OAuth needs attention",
            result
                .credential_message
                .clone()
                .unwrap_or_else(|| "Codex credentials are not valid.".to_string()),
            "credentials",
        ));
    }
    if !result.usage.ok {
        candidates.push(notifications::candidate(
            "endpoint_failure:wham_usage",
            "error",
            "Codex quota endpoint failed",
            result
                .usage
                .error
                .clone()
                .unwrap_or_else(|| "wham_usage did not return a successful response.".to_string()),
            "api",
        ));
    }
    if !result.daily_workspace.ok {
        candidates.push(notifications::candidate(
            "endpoint_failure:daily_workspace_usage",
            "error",
            "Codex daily usage endpoint failed",
            result.daily_workspace.error.clone().unwrap_or_else(|| {
                "daily_workspace_usage did not return a successful response.".to_string()
            }),
            "api",
        ));
    }
    if let Some(error) = result.storage_error.clone() {
        candidates.push(notifications::candidate(
            "storage_error",
            "error",
            "Usage history cache failed",
            error,
            "storage",
        ));
    }
    for alert in &result.derived_metrics.usage_estimate.alerts {
        candidates.push(notifications::candidate(
            format!("usage_alert:{}", alert.alert_key),
            alert.severity.clone(),
            "Codex usage alert",
            alert.message.clone(),
            alert.source.clone(),
        ));
    }

    notifications::record_candidates(notification_state.inner(), result.queried_at, candidates);
}

fn record_tray_usage_summary(app: &tauri::AppHandle, result: &CodexDashboardResult) {
    let usage_estimate = &result.derived_metrics.usage_estimate;
    tray::record_usage_summary(
        app,
        tray::UsageSummary {
            queried_at_ms: result.queried_at,
            success: result.success && result.storage_error.is_none(),
            primary_remaining_percent: result.derived_metrics.remaining.primary_remaining_percent,
            secondary_remaining_percent: result
                .derived_metrics
                .remaining
                .secondary_remaining_percent,
            alert_count: usage_estimate.alerts.len(),
            confidence: usage_estimate.confidence.clone(),
            windows: usage_estimate.window_estimates.clone(),
            error: result
                .storage_error
                .clone()
                .or_else(|| result.error.clone()),
        },
    );
    tray::refresh_status(app);
}

fn persist_dashboard_snapshot(
    app: &tauri::AppHandle,
    app_settings: &settings::AppSettings,
    credentials: &CodexCredentials,
    result: &mut CodexDashboardResult,
) {
    let db_path = match settings::resolve_database_path(app, app_settings) {
        Ok(path) => path,
        Err(error) => {
            result.storage_error = Some(error);
            return;
        }
    };

    let snapshot_id = storage::next_id("snapshot", result.queried_at);
    let snapshot = storage::NewSnapshot {
        id: snapshot_id.clone(),
        collected_at_ms: result.queried_at,
        account_id: credentials.account_id.clone(),
        credential_status: credentials::credential_status_key(credentials.status).to_string(),
        overall_status: dashboard_overall_status(result).to_string(),
        created_at_ms: now_ms(),
    };

    let samples = match endpoint_samples_for_snapshot(
        &snapshot_id,
        result.queried_at,
        result,
        app_settings.save_raw_responses,
    ) {
        Ok(samples) => samples,
        Err(error) => {
            result.storage_error = Some(error);
            return;
        }
    };

    let Some(usage_sample) = samples
        .iter()
        .find(|sample| sample.endpoint_key == result.usage.key)
    else {
        result.storage_error = Some("Expected wham_usage endpoint sample.".to_string());
        return;
    };

    let mut projection_sources = vec![projector::EndpointProjectionSource {
        endpoint_sample_id: &usage_sample.id,
        parser_version: result.usage.parser_version,
        parsed_response: result.usage.parsed_response.as_ref(),
        parser_warnings: &result.usage.parser_warnings,
    }];

    if let Some(daily_workspace_sample) = samples
        .iter()
        .find(|sample| sample.endpoint_key == result.daily_workspace.key)
    {
        projection_sources.push(projector::EndpointProjectionSource {
            endpoint_sample_id: &daily_workspace_sample.id,
            parser_version: result.daily_workspace.parser_version,
            parsed_response: result.daily_workspace.parsed_response.as_ref(),
            parser_warnings: &result.daily_workspace.parser_warnings,
        });
    }

    let projection = match projector::project_snapshot(
        &snapshot_id,
        result.queried_at,
        &projection_sources,
        &result.derived_metrics,
    ) {
        Ok(projection) => projection,
        Err(error) => {
            result.storage_error = Some(error);
            return;
        }
    };

    match storage::write_snapshot(&db_path, &snapshot, &samples, &projection) {
        Ok(info) => {
            result.snapshot = Some(info);
            if let Some(retention_days) = app_settings.history_retention_days {
                if let Err(error) = storage::prune_old_snapshots(&db_path, retention_days, now_ms())
                {
                    result.storage_error = Some(error);
                }
            }
        }
        Err(error) => result.storage_error = Some(error),
    }
}

fn endpoint_samples_for_snapshot(
    snapshot_id: &str,
    collected_at_ms: i64,
    result: &CodexDashboardResult,
    save_raw_responses: bool,
) -> Result<Vec<storage::NewEndpointSample>, String> {
    let mut samples = vec![endpoint_sample_for_result(
        snapshot_id,
        collected_at_ms,
        &result.usage,
        save_raw_responses,
    )?];

    if result.daily_workspace.source != EndpointResultSource::Cache {
        samples.push(endpoint_sample_for_result(
            snapshot_id,
            collected_at_ms,
            &result.daily_workspace,
            save_raw_responses,
        )?);
    }

    Ok(samples)
}

pub(crate) fn endpoint_sample_for_result(
    snapshot_id: &str,
    collected_at_ms: i64,
    endpoint: &EndpointResult,
    save_raw_responses: bool,
) -> Result<storage::NewEndpointSample, String> {
    let raw_json = if save_raw_responses {
        endpoint
            .raw_response
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|error| {
                format!(
                    "Failed to serialize raw response for endpoint '{}': {error}",
                    endpoint.key
                )
            })?
    } else {
        None
    };

    Ok(storage::NewEndpointSample {
        id: storage::next_id(&format!("sample-{}", endpoint.key), collected_at_ms),
        snapshot_id: snapshot_id.to_string(),
        endpoint_key: endpoint.key.clone(),
        method: endpoint.method.clone(),
        url: endpoint.endpoint.clone(),
        status_code: endpoint.status,
        duration_ms: endpoint.duration_ms,
        ok: endpoint.ok,
        raw_json,
        error: endpoint.error.clone(),
        parser_name: endpoint.parser_name.clone(),
        parser_version: endpoint.parser_version,
        schema_hash: None,
        collected_at_ms,
    })
}

fn dashboard_overall_status(result: &CodexDashboardResult) -> &'static str {
    if result.usage.ok && result.daily_workspace.ok {
        "success"
    } else if result.usage.ok || result.daily_workspace.ok {
        "partial_failure"
    } else {
        "failure"
    }
}

pub(crate) fn metric_config(app_settings: &settings::AppSettings) -> MetricConfig {
    MetricConfig {
        price_profiles: metric_price_profiles(app_settings),
        active_price_profile_id: Some(app_settings.active_price_profile_id.clone()),
        weekly_quota: WeeklyQuotaConfig {
            enabled: app_settings.weekly_quota.enabled,
            min_observed_tokens: app_settings.weekly_quota.min_observed_tokens,
            fallback_total_tokens: app_settings.weekly_quota.fallback_total_tokens,
        },
        usage_alerts: UsageAlertConfig {
            enabled: app_settings.usage_alerts.enabled,
            primary_remaining_percent_warning: app_settings
                .usage_alerts
                .primary_remaining_percent_warning,
            secondary_remaining_percent_warning: app_settings
                .usage_alerts
                .secondary_remaining_percent_warning,
            estimate_unavailable_warning: app_settings.usage_alerts.estimate_unavailable_warning,
        },
    }
}

fn metric_price_profiles(app_settings: &settings::AppSettings) -> Vec<PriceProfileConfig> {
    app_settings
        .price_profiles
        .iter()
        .map(|profile| PriceProfileConfig {
            id: profile.id.clone(),
            label: profile.label.clone(),
            input_per_million: profile.input_per_million,
            cached_input_per_million: profile.cached_input_per_million,
            output_per_million: profile.output_per_million,
        })
        .collect()
}

fn daily_workspace_usage_date_range(
    app: &tauri::AppHandle,
    app_settings: &settings::AppSettings,
) -> collection_plan::DailyWorkspaceUsageDateRange {
    let bounds = settings::resolve_database_path(app, app_settings)
        .ok()
        .and_then(|db_path| storage::daily_usage_history_bounds(&db_path).ok());
    collection_plan::daily_workspace_usage_date_range(bounds.as_ref())
}

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completed_refresh_only_satisfies_requests_that_were_already_waiting() {
        let first_request = Instant::now();
        let completion = first_request + std::time::Duration::from_millis(10);
        let later_request = completion + std::time::Duration::from_millis(10);

        assert!(refresh_satisfies_request(completion, first_request));
        assert!(!refresh_satisfies_request(completion, later_request));
    }

    #[test]
    fn daily_workspace_cache_freshness_uses_eight_hour_ttl() {
        let now = 1_800_000_000_000;

        assert!(daily_workspace_cache_is_fresh(now, now));
        assert!(daily_workspace_cache_is_fresh(
            now - collection_plan::DAILY_WORKSPACE_CACHE_TTL_MS,
            now
        ));
        assert!(!daily_workspace_cache_is_fresh(
            now - collection_plan::DAILY_WORKSPACE_CACHE_TTL_MS - 1,
            now
        ));
    }

    #[test]
    fn cached_daily_workspace_result_rehydrates_projected_rows() {
        let cached_at_ms = 1_800_000_000_000;
        let sample = storage::EndpointSampleRecord {
            id: "sample-daily".to_string(),
            snapshot_id: "snapshot-daily".to_string(),
            endpoint_key: DAILY_WORKSPACE_USAGE.key.to_string(),
            method: "GET".to_string(),
            url: "https://example.test/daily".to_string(),
            status_code: Some(200),
            duration_ms: 345,
            ok: true,
            raw_json: Some(r#"{"rows":[]}"#.to_string()),
            error: None,
            parser_name: "daily_workspace_usage".to_string(),
            parser_version: 2,
            schema_hash: None,
            collected_at_ms: cached_at_ms,
        };
        let detail = storage::SnapshotDetail {
            snapshot: storage::SnapshotSummary {
                id: "snapshot-daily".to_string(),
                collected_at_ms: cached_at_ms,
                account_id: Some("account".to_string()),
                credential_status: "valid".to_string(),
                overall_status: "success".to_string(),
                created_at_ms: cached_at_ms,
                endpoint_sample_count: 1,
            },
            endpoint_samples: vec![sample.clone()],
            usage_windows: Vec::new(),
            daily_usage_rows: vec![storage::DailyUsageRowRecord {
                snapshot_id: "snapshot-daily".to_string(),
                endpoint_sample_id: "sample-daily".to_string(),
                endpoint_key: DAILY_WORKSPACE_USAGE.key.to_string(),
                usage_date: "2026-07-02".to_string(),
                users: 1,
                threads: 2,
                turns: 3,
                credits: 4.0,
                uncached_text_input_tokens: 5,
                cached_text_input_tokens: 6,
                text_output_tokens: 7,
                text_total_tokens: 18,
                parser_version: 2,
            }],
            daily_client_rows: vec![storage::DailyClientRowRecord {
                snapshot_id: "snapshot-daily".to_string(),
                endpoint_sample_id: "sample-daily".to_string(),
                endpoint_key: DAILY_WORKSPACE_USAGE.key.to_string(),
                usage_date: "2026-07-02".to_string(),
                client_id: "codex".to_string(),
                users: 1,
                threads: 2,
                turns: 3,
                credits: 4.0,
                uncached_text_input_tokens: 5,
                cached_text_input_tokens: 6,
                text_output_tokens: 7,
                text_total_tokens: 18,
                parser_version: 2,
            }],
            daily_model_rows: vec![storage::DailyModelRowRecord {
                snapshot_id: "snapshot-daily".to_string(),
                endpoint_sample_id: "sample-daily".to_string(),
                endpoint_key: DAILY_WORKSPACE_USAGE.key.to_string(),
                usage_date: "2026-07-02".to_string(),
                model: "gpt-5.5".to_string(),
                users: 1,
                threads: 2,
                turns: 3,
                credits: 4.0,
                parser_version: 2,
            }],
            parser_warnings: vec![storage::ParserWarningRecord {
                id: "warning-daily".to_string(),
                endpoint_sample_id: "sample-daily".to_string(),
                endpoint_key: DAILY_WORKSPACE_USAGE.key.to_string(),
                parser_name: "daily_workspace_usage".to_string(),
                parser_version: 2,
                warning_key: "shape".to_string(),
                message: "shape drift".to_string(),
                json_path: Some("$.rows".to_string()),
                created_at_ms: cached_at_ms,
            }],
            derived_metric_snapshots: Vec::new(),
        };

        let result = cached_daily_workspace_endpoint_result(sample, detail);

        assert_eq!(result.source, EndpointResultSource::Cache);
        assert_eq!(result.cached_at_ms, Some(cached_at_ms));
        assert_eq!(result.duration_ms, 0);
        assert_eq!(result.parser_warnings.len(), 1);
        let Some(parsers::ParsedEndpointData::DailyWorkspaceUsage { rows }) =
            result.parsed_response
        else {
            panic!("expected cached daily workspace rows");
        };
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].date, "2026-07-02");
        assert_eq!(rows[0].totals.text_total_tokens, 18);
        assert_eq!(rows[0].clients[0].client_id, "codex");
        assert_eq!(rows[0].models[0].model, "gpt-5.5");
    }
}
