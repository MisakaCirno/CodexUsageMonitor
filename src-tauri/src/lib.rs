mod api_client;
mod app_server;
mod codex_account_share;
mod codex_periods;
mod codex_sessions;
mod codex_statistics;
mod codex_usage;
mod collection_plan;
mod credentials;
mod data_sources;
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
use endpoints::{
    core_endpoints, APP_SERVER_RATE_LIMITS, APP_SERVER_RATE_LIMIT_RESET_CREDITS,
    DAILY_WORKSPACE_USAGE, RATE_LIMIT_RESET_CREDITS, WHAM_USAGE,
};
use metrics::{
    DerivedDashboardMetrics, MetricConfig, PriceProfileConfig, UsageAlertConfig, WeeklyQuotaConfig,
};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    path::Path,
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
    data_sources: data_sources::DashboardDataSources,
    #[serde(skip)]
    shadow_endpoint_results: Vec<EndpointResult>,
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
        .manage(app_server::AppServerManager::default())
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
            get_data_source_diagnostics,
            get_app_server_account,
            get_account_token_activity,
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
            get_codex_statistics,
            cancel_codex_statistics,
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
async fn get_codex_statistics(
    app: tauri::AppHandle,
    request: codex_statistics::StatisticsRequest,
    on_progress: tauri::ipc::Channel<codex_statistics::ScanProgress>,
) -> Result<codex_statistics::StatisticsReport, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    let auth_path = settings::resolve_codex_auth_path(&app_settings);
    let account_id = credentials::read_codex_credentials(&app_settings).account_id;
    let scan_app = app.clone();
    let scan = tauri::async_runtime::spawn_blocking(move || {
        let as_of_ms = now_ms();
        let live = tray::usage_summary(&scan_app);
        let periods = codex_periods::load(&db_path, &app_settings, live.as_ref(), as_of_ms);
        codex_statistics::scan(
            &db_path,
            &app_settings.price_profiles,
            request,
            periods,
            |progress| {
                let _ = on_progress.send(progress);
            },
        )
    });
    let manager = app.state::<app_server::AppServerManager>();
    let usage = async {
        let result = if account_id.is_some() {
            manager.inner().read_account_usage(&auth_path).await
        } else {
            Err("无法识别当前账号，未读取账号消耗。".into())
        };
        (result, now_ms())
    };
    let (result, (usage_result, queried_at_ms)) = tokio::join!(scan, usage);
    let mut report = result.map_err(|e| format!("统计任务失败：{e}"))??;
    let current_account = settings::load_settings(&app)
        .ok()
        .and_then(|s| credentials::read_codex_credentials(&s).account_id);
    let usage_result = if current_account != account_id {
        Err("统计期间账号发生变化，请重新统计。".into())
    } else {
        usage_result
    };
    let (data, error) = match usage_result {
        Ok(data) => (Some(data), None),
        Err(error) => (None, Some(error)),
    };
    let snapshot = codex_account_share::AccountUsageSnapshot {
        data,
        queried_at_ms,
        error,
    };
    report.account_lifetime_share = Some(codex_account_share::lifetime(
        report.all_local_tokens,
        &snapshot,
    ));
    for period in &mut report.periods {
        period.account_share = Some(codex_account_share::for_period(
            period,
            &snapshot,
            report.utc_offset_minutes,
        ));
    }
    Ok(report)
}

#[tauri::command]
fn cancel_codex_statistics() {
    codex_statistics::cancel_scan();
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

#[tauri::command]
async fn get_data_source_diagnostics(
    app: tauri::AppHandle,
    state: tauri::State<'_, app_server::AppServerManager>,
) -> Result<data_sources::DataSourceDiagnostics, String> {
    let auth_path = settings::load_settings(&app)
        .map(|app_settings| settings::resolve_codex_auth_path(&app_settings))
        .unwrap_or_else(|_| settings::resolve_codex_auth_path(&settings::AppSettings::default()));
    let (latest_resolutions, runtime_error) = latest_runtime_resolutions(&app);
    Ok(data_sources::collect_diagnostics(
        state.inner(),
        &auth_path,
        latest_resolutions,
        runtime_error,
    )
    .await)
}

#[tauri::command]
async fn get_app_server_account(
    app: tauri::AppHandle,
    state: tauri::State<'_, app_server::AppServerManager>,
) -> Result<app_server::AccountReadResult, String> {
    let app_settings = settings::load_settings(&app)?;
    let auth_path = settings::resolve_codex_auth_path(&app_settings);
    state.inner().read_account(&auth_path).await
}

#[tauri::command]
async fn get_account_token_activity(
    app: tauri::AppHandle,
    state: tauri::State<'_, app_server::AppServerManager>,
) -> Result<app_server::AccountUsageReadResult, String> {
    let app_settings = settings::load_settings(&app)?;
    let auth_path = settings::resolve_codex_auth_path(&app_settings);
    state.inner().read_account_usage(&auth_path).await
}

fn latest_runtime_resolutions(
    app: &tauri::AppHandle,
) -> (Vec<data_sources::RuntimeResolution>, Option<String>) {
    let result = (|| {
        let app_settings = settings::load_settings(app)?;
        let db_path = settings::resolve_database_path(app, &app_settings)?;
        storage::latest_capability_provenance(&db_path)?
            .into_iter()
            .map(data_sources::RuntimeResolution::from_storage)
            .collect::<Result<Vec<_>, _>>()
    })();

    match result {
        Ok(resolutions) => (resolutions, None),
        Err(error) => (Vec::new(), Some(error)),
    }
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
                DashboardCollectionPayload {
                    usage: api_client::empty_endpoint_result(
                        &WHAM_USAGE,
                        credentials.message.clone(),
                    ),
                    daily_workspace: api_client::empty_endpoint_result(
                        &DAILY_WORKSPACE_USAGE,
                        credentials.message.clone(),
                    ),
                    reset_credits: api_client::empty_endpoint_result(
                        &RATE_LIMIT_RESET_CREDITS,
                        credentials.message.clone(),
                    ),
                    data_sources: unavailable_dashboard_data_sources(
                        now_ms(),
                        credentials.message.clone(),
                    ),
                    shadow_endpoint_results: Vec::new(),
                    error: credentials.message.clone(),
                },
            );
        }
    };
    let credentials = credentials::read_codex_credentials(&app_settings);

    let backend_error = credentials
        .message
        .clone()
        .unwrap_or_else(|| "Codex OAuth access_token is unavailable.".to_string());
    let backend_token = matches!(
        credentials.status,
        CredentialStatus::Valid | CredentialStatus::Expired
    )
    .then_some(credentials.access_token.clone())
    .flatten()
    .filter(|token| !token.is_empty());
    let token = backend_token.as_deref();

    let endpoints = core_endpoints();
    let usage_request = async {
        match token {
            Some(token) => {
                api_client::query_json_endpoint(
                    client,
                    &endpoints[0],
                    token,
                    credentials.account_id.as_deref(),
                )
                .await
            }
            None => api_client::empty_endpoint_result(&WHAM_USAGE, Some(backend_error.clone())),
        }
    };
    let daily_workspace_range = daily_workspace_usage_date_range(app, &app_settings);
    let daily_workspace_url = api_client::endpoint_url_with_query(
        &endpoints[1],
        &[
            ("start_date", daily_workspace_range.start_date.as_str()),
            ("end_date", daily_workspace_range.end_date.as_str()),
        ],
    );
    let cached_daily_workspace = cached_daily_workspace_result(
        app,
        &app_settings,
        &daily_workspace_url,
        credentials.account_id.as_deref(),
        now_ms(),
    )
    .ok()
    .flatten();
    let daily_workspace_request = async {
        match cached_daily_workspace {
            Some(result) => result,
            None if token.is_some() => {
                api_client::query_json_endpoint_with_url(
                    client,
                    &endpoints[1],
                    &daily_workspace_url,
                    token.expect("checked backend token"),
                    credentials.account_id.as_deref(),
                )
                .await
            }
            None => api_client::empty_endpoint_result(
                &DAILY_WORKSPACE_USAGE,
                Some(backend_error.clone()),
            ),
        }
    };
    let reset_credits_request = async {
        match token {
            Some(token) => {
                api_client::query_json_endpoint(
                    client,
                    &RATE_LIMIT_RESET_CREDITS,
                    token,
                    credentials.account_id.as_deref(),
                )
                .await
            }
            None => api_client::empty_endpoint_result(
                &RATE_LIMIT_RESET_CREDITS,
                Some(backend_error.clone()),
            ),
        }
    };
    let app_server_quota_request = query_app_server_quota(app, &credentials.auth_path);
    let (app_server_quota, backend_usage, daily_workspace, mut backend_reset_credits) = tokio::join!(
        app_server_quota_request,
        usage_request,
        daily_workspace_request,
        reset_credits_request
    );
    backend_reset_credits.raw_response =
        sanitized_reset_credit_payload(backend_reset_credits.parsed_response.as_ref());
    let app_server_quota_available = app_server_quota.result.is_ok();
    let credentials = if api_client::endpoint_is_auth_error(&daily_workspace)
        || (!app_server_quota_available
            && (api_client::endpoint_is_auth_error(&backend_usage)
                || api_client::endpoint_is_auth_error(&backend_reset_credits)))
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
    let collected_at_ms = now_ms();
    let routed_quota = route_quota_capability(
        app_server_quota,
        backend_usage,
        backend_reset_credits,
        collected_at_ms,
    );
    let data_sources = data_sources::DashboardDataSources {
        resolutions: vec![
            routed_quota.resolution,
            workspace_daily_resolution(&daily_workspace, collected_at_ms),
        ],
    };
    finalize_dashboard(
        app,
        &app_settings,
        &credentials,
        DashboardCollectionPayload {
            usage: routed_quota.usage,
            daily_workspace,
            reset_credits: routed_quota.reset_credits,
            data_sources,
            shadow_endpoint_results: routed_quota.shadow_endpoint_results,
            error: None,
        },
    )
}

fn cached_daily_workspace_result(
    app: &tauri::AppHandle,
    app_settings: &settings::AppSettings,
    request_url: &str,
    account_id: Option<&str>,
    now_ms: i64,
) -> Result<Option<EndpointResult>, String> {
    let Some(account_id) = account_id.filter(|account_id| !account_id.is_empty()) else {
        return Ok(None);
    };
    let db_path = settings::resolve_database_path(app, app_settings)?;
    let Some(sample) = storage::latest_endpoint_sample_for_url_and_account(
        &db_path,
        DAILY_WORKSPACE_USAGE.key,
        request_url,
        account_id,
    )?
    else {
        return Ok(None);
    };

    if !sample.ok || !daily_workspace_cache_is_fresh(sample.collected_at_ms, now_ms) {
        return Ok(None);
    }

    let Some(detail) = storage::get_snapshot_detail(&db_path, &sample.snapshot_id)? else {
        return Ok(None);
    };
    if detail.snapshot.account_id.as_deref() != Some(account_id) {
        return Ok(None);
    }

    let result = cached_daily_workspace_endpoint_result(sample, detail);
    Ok(result.ok.then_some(result))
}

fn daily_workspace_cache_is_fresh(cached_at_ms: i64, now_ms: i64) -> bool {
    now_ms.saturating_sub(cached_at_ms) <= collection_plan::DAILY_WORKSPACE_CACHE_TTL_MS
}

fn cached_daily_workspace_endpoint_result(
    sample: storage::EndpointSampleRecord,
    detail: storage::SnapshotDetail,
) -> EndpointResult {
    let cached_at_ms = sample.collected_at_ms;
    let projected_response = parsers::ParsedEndpointData::DailyWorkspaceUsage {
        rows: cached_daily_workspace_rows(&sample.id, &detail),
    };
    let stored_parser_warnings = detail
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
        .collect::<Vec<_>>();
    let (raw_response, parsed_response, parser_warnings, validation_error) = match sample
        .raw_json
        .as_deref()
    {
        Some(raw) => match serde_json::from_str(raw) {
            Ok(value) => {
                let (parsed_response, parser_warnings) =
                    parsers::parse_endpoint(&DAILY_WORKSPACE_USAGE, &value);
                let semantic_error = parsers::validate_endpoint_semantics(
                    &DAILY_WORKSPACE_USAGE,
                    &value,
                    parsed_response.as_ref(),
                )
                .err()
                .map(|error| api_client::endpoint_semantic_error(&DAILY_WORKSPACE_USAGE, &error));
                (
                    Some(value),
                    parsed_response,
                    parser_warnings,
                    semantic_error,
                )
            }
            Err(error) => (
                None,
                None,
                stored_parser_warnings,
                Some(format!("Cached raw JSON could not be parsed: {error}")),
            ),
        },
        None if sample.parser_name == DAILY_WORKSPACE_USAGE.parser.name
            && sample.parser_version == DAILY_WORKSPACE_USAGE.parser.version =>
        {
            (None, Some(projected_response), stored_parser_warnings, None)
        }
        None => (
            None,
            None,
            stored_parser_warnings,
            Some(format!(
                "Cached projection uses {}@{} but the current parser is {}@{}.",
                sample.parser_name,
                sample.parser_version,
                DAILY_WORKSPACE_USAGE.parser.name,
                DAILY_WORKSPACE_USAGE.parser.version,
            )),
        ),
    };
    let ok = sample.ok && validation_error.is_none() && parsed_response.is_some();
    let error = if ok {
        None
    } else {
        sample
            .error
            .clone()
            .or(validation_error)
            .or_else(|| Some("Cached endpoint sample is not usable.".to_string()))
    };
    EndpointResult {
        key: DAILY_WORKSPACE_USAGE.key.to_string(),
        endpoint: sample.url,
        method: sample.method,
        parser_name: sample.parser_name,
        parser_version: sample.parser_version,
        purpose: DAILY_WORKSPACE_USAGE.purpose.to_string(),
        ok,
        status: sample.status_code,
        duration_ms: 0,
        raw_response,
        parsed_response: ok.then_some(parsed_response).flatten(),
        parser_warnings,
        error,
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
                totals: parsers::DailyUsageTotals {
                    users: client.users,
                    threads: client.threads,
                    turns: client.turns,
                    credits: client.credits,
                    uncached_text_input_tokens: client.uncached_text_input_tokens,
                    cached_text_input_tokens: client.cached_text_input_tokens,
                    text_output_tokens: client.text_output_tokens,
                    text_total_tokens: client.text_total_tokens,
                },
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
            totals: parsers::DailyUsageTotals {
                users: row.users,
                threads: row.threads,
                turns: row.turns,
                credits: row.credits,
                uncached_text_input_tokens: row.uncached_text_input_tokens,
                cached_text_input_tokens: row.cached_text_input_tokens,
                text_output_tokens: row.text_output_tokens,
                text_total_tokens: row.text_total_tokens,
            },
            clients: clients_by_date.remove(&row.usage_date).unwrap_or_default(),
            models: models_by_date.remove(&row.usage_date).unwrap_or_default(),
        })
        .collect()
}

struct AppServerQuotaAttempt {
    result: Result<app_server::AppServerQuotaSnapshot, String>,
    duration_ms: i64,
}

struct RoutedQuota {
    usage: EndpointResult,
    reset_credits: EndpointResult,
    resolution: data_sources::RuntimeResolution,
    shadow_endpoint_results: Vec<EndpointResult>,
}

async fn query_app_server_quota(app: &tauri::AppHandle, auth_path: &Path) -> AppServerQuotaAttempt {
    let started_at = now_ms();
    let result = match app.try_state::<app_server::AppServerManager>() {
        Some(manager) => manager.read_quota_snapshot(auth_path).await,
        None => Err("Codex app-server runtime is unavailable.".to_string()),
    };
    AppServerQuotaAttempt {
        result,
        duration_ms: now_ms().saturating_sub(started_at),
    }
}

fn route_quota_capability(
    app_server_attempt: AppServerQuotaAttempt,
    backend_usage: EndpointResult,
    backend_reset_credits: EndpointResult,
    collected_at_ms: i64,
) -> RoutedQuota {
    match app_server_attempt.result {
        Ok(snapshot) => {
            let selected_bucket_id = snapshot.selected_bucket_id.clone();
            let shadow_endpoint_results = [&backend_usage, &backend_reset_credits]
                .into_iter()
                .filter(|endpoint| endpoint.source != EndpointResultSource::Empty)
                .cloned()
                .collect();
            let (usage, reset_credits, supplemental_providers) = app_server_quota_endpoint_results(
                snapshot,
                app_server_attempt.duration_ms,
                &backend_usage,
                &backend_reset_credits,
            );
            let shadow = match (
                usage.parsed_response.as_ref(),
                reset_credits.parsed_response.as_ref(),
                backend_usage.parsed_response.as_ref(),
                backend_reset_credits.parsed_response.as_ref(),
            ) {
                (
                    Some(primary_usage),
                    Some(primary_reset),
                    Some(shadow_usage),
                    Some(shadow_reset),
                ) if backend_usage.ok && backend_reset_credits.ok => {
                    data_sources::compare_quota_shadow(
                        primary_usage,
                        primary_reset,
                        shadow_usage,
                        shadow_reset,
                    )
                }
                _ => data_sources::shadow_unavailable(
                    "Backend shadow quota data was unavailable for comparison.",
                ),
            };
            let bucket_detail = Some(format!(
                "Codex app-server quota bucket '{selected_bucket_id}' selected."
            ));

            RoutedQuota {
                usage,
                reset_credits,
                resolution: data_sources::RuntimeResolution {
                    capability_key: data_sources::QUOTA_CAPABILITY_KEY.to_string(),
                    provider: Some(data_sources::ProviderKind::AppServer),
                    supplemental_providers,
                    fallback_used: false,
                    transport_source: data_sources::TransportSource::Live,
                    status: data_sources::RouteStatus::Success,
                    adapter_version: Some(app_server::APP_SERVER_QUOTA_ADAPTER_VERSION.to_string()),
                    collected_at_ms,
                    detail: bucket_detail,
                    shadow: Some(shadow),
                },
                shadow_endpoint_results,
            }
        }
        Err(app_server_error) => {
            let provider = (backend_usage.ok || backend_reset_credits.ok)
                .then_some(data_sources::ProviderKind::BackendApi);
            let status = route_status(backend_usage.ok, backend_reset_credits.ok);
            let transport_source = if backend_usage.ok {
                transport_source(backend_usage.source)
            } else if backend_reset_credits.ok {
                transport_source(backend_reset_credits.source)
            } else {
                data_sources::TransportSource::Empty
            };

            RoutedQuota {
                usage: backend_usage,
                reset_credits: backend_reset_credits,
                resolution: data_sources::RuntimeResolution {
                    capability_key: data_sources::QUOTA_CAPABILITY_KEY.to_string(),
                    provider,
                    supplemental_providers: Vec::new(),
                    fallback_used: true,
                    transport_source,
                    status,
                    adapter_version: provider.map(|_| "wham_usage_v2+reset_credits_v1".to_string()),
                    collected_at_ms,
                    detail: Some(app_server_error.clone()),
                    shadow: Some(data_sources::ShadowComparison {
                        status: data_sources::ShadowStatus::Unavailable,
                        primary_provider: data_sources::ProviderKind::BackendApi,
                        shadow_provider: data_sources::ProviderKind::AppServer,
                        differing_fields: Vec::new(),
                        summary: app_server_error,
                    }),
                },
                shadow_endpoint_results: Vec::new(),
            }
        }
    }
}

fn app_server_quota_endpoint_results(
    mut snapshot: app_server::AppServerQuotaSnapshot,
    duration_ms: i64,
    backend_usage: &EndpointResult,
    backend_reset_credits: &EndpointResult,
) -> (
    EndpointResult,
    EndpointResult,
    Vec<data_sources::ProviderKind>,
) {
    let mut access = snapshot.access;
    let mut windows = snapshot.windows;
    let mut backend_supplemented = false;
    if let Some(parsers::ParsedEndpointData::WhamUsage {
        windows: backend_windows,
        access: backend_access,
    }) = backend_usage
        .parsed_response
        .as_ref()
        .filter(|_| backend_usage.ok)
    {
        backend_supplemented |= supplement_app_server_windows(&mut windows, backend_windows);
        if access.plan_type.is_none() && backend_access.plan_type.is_some() {
            access.plan_type = backend_access.plan_type.clone();
            backend_supplemented = true;
        }
        if access.allowed.is_none() && backend_access.allowed.is_some() {
            access.allowed = backend_access.allowed;
            backend_supplemented = true;
        }
        if backend_access.limit_reached.is_some() {
            access.limit_reached = backend_access.limit_reached;
            backend_supplemented = true;
        }
        if backend_access.rate_limit_reached_type.is_some() {
            access.rate_limit_reached_type = backend_access.rate_limit_reached_type.clone();
            backend_supplemented = true;
        }
        if backend_access.rate_limit_reached_details.is_some() {
            access.rate_limit_reached_details = backend_access.rate_limit_reached_details.clone();
            backend_supplemented = true;
        }
    }
    let total_earned_count = match backend_reset_credits
        .parsed_response
        .as_ref()
        .filter(|_| backend_reset_credits.ok)
    {
        Some(parsers::ParsedEndpointData::RateLimitResetCredits {
            available_count,
            total_earned_count,
            ..
        }) => {
            if snapshot.reset_credit_available_count.is_none() && available_count.is_some() {
                snapshot.reset_credit_available_count = *available_count;
                backend_supplemented = true;
            }
            backend_supplemented |= total_earned_count.is_some();
            *total_earned_count
        }
        _ => None,
    };
    let usage = app_server_endpoint_result(
        &APP_SERVER_RATE_LIMITS,
        duration_ms,
        parsers::ParsedEndpointData::WhamUsage { windows, access },
    );
    let mut reset_credits = app_server_endpoint_result(
        &APP_SERVER_RATE_LIMIT_RESET_CREDITS,
        duration_ms,
        parsers::ParsedEndpointData::RateLimitResetCredits {
            available_count: snapshot.reset_credit_available_count,
            total_earned_count,
            credits: snapshot.reset_credits,
        },
    );
    reset_credits.raw_response =
        sanitized_reset_credit_payload(reset_credits.parsed_response.as_ref());
    let supplemental_providers = if backend_supplemented {
        vec![data_sources::ProviderKind::BackendApi]
    } else {
        Vec::new()
    };

    (usage, reset_credits, supplemental_providers)
}

fn supplement_app_server_windows(
    app_server_windows: &mut Vec<parsers::ParsedUsageWindow>,
    backend_windows: &[parsers::ParsedUsageWindow],
) -> bool {
    let mut supplemented = false;

    for backend_window in backend_windows {
        let matching_index = app_server_windows.iter().position(|app_server_window| {
            quota_windows_are_equivalent(app_server_window, backend_window)
        });
        if let Some(index) = matching_index {
            let app_server_window = &mut app_server_windows[index];
            supplemented |= fill_missing(
                &mut app_server_window.used_percent,
                backend_window.used_percent,
            );
            supplemented |= fill_missing(
                &mut app_server_window.limit_window_seconds,
                backend_window.limit_window_seconds,
            );
            supplemented |= fill_missing(&mut app_server_window.reset_at, backend_window.reset_at);
            supplemented |= fill_missing(
                &mut app_server_window.reset_at_ms,
                backend_window.reset_at_ms,
            );
            supplemented |= fill_missing(
                &mut app_server_window.reset_after_seconds,
                backend_window.reset_after_seconds,
            );
            continue;
        }

        let mut supplemental_window = backend_window.clone();
        if app_server_windows
            .iter()
            .any(|window| window.window_key == supplemental_window.window_key)
        {
            supplemental_window.window_key =
                unique_supplemental_window_key(app_server_windows, backend_window);
        }
        app_server_windows.push(supplemental_window);
        supplemented = true;
    }

    supplemented
}

fn quota_windows_are_equivalent(
    app_server_window: &parsers::ParsedUsageWindow,
    backend_window: &parsers::ParsedUsageWindow,
) -> bool {
    match (
        app_server_window.limit_window_seconds,
        backend_window.limit_window_seconds,
    ) {
        (Some(app_server_seconds), Some(backend_seconds)) => app_server_seconds == backend_seconds,
        _ => app_server_window.window_key == backend_window.window_key,
    }
}

fn fill_missing<T: Copy>(target: &mut Option<T>, supplemental: Option<T>) -> bool {
    if target.is_none() && supplemental.is_some() {
        *target = supplemental;
        true
    } else {
        false
    }
}

fn unique_supplemental_window_key(
    existing: &[parsers::ParsedUsageWindow],
    window: &parsers::ParsedUsageWindow,
) -> String {
    let base = window
        .limit_window_seconds
        .map(|seconds| format!("backend_{seconds}"))
        .unwrap_or_else(|| format!("backend_{}", window.window_key));
    let mut candidate = base.clone();
    let mut suffix = 2;
    while existing.iter().any(|window| window.window_key == candidate) {
        candidate = format!("{base}_{suffix}");
        suffix += 1;
    }
    candidate
}

fn app_server_endpoint_result(
    endpoint: &endpoints::EndpointDefinition,
    duration_ms: i64,
    parsed_response: parsers::ParsedEndpointData,
) -> EndpointResult {
    EndpointResult {
        key: endpoint.key.to_string(),
        endpoint: endpoint.url.to_string(),
        method: endpoint.method.as_str().to_string(),
        parser_name: endpoint.parser.name.to_string(),
        parser_version: endpoint.parser.version,
        purpose: endpoint.purpose.to_string(),
        ok: true,
        status: None,
        duration_ms,
        raw_response: None,
        parsed_response: Some(parsed_response),
        parser_warnings: Vec::new(),
        error: None,
        source: EndpointResultSource::Live,
        cached_at_ms: None,
    }
}

fn sanitized_reset_credit_payload(
    parsed_response: Option<&parsers::ParsedEndpointData>,
) -> Option<serde_json::Value> {
    let parsers::ParsedEndpointData::RateLimitResetCredits {
        available_count,
        total_earned_count,
        credits,
    } = parsed_response?
    else {
        return None;
    };

    Some(serde_json::json!({
        "available_count": available_count,
        "total_earned_count": total_earned_count,
        "credits": credits.iter().map(|credit| serde_json::json!({
            "status": credit.status,
            "title": credit.title,
            "granted_at": credit.granted_at,
            "granted_at_ms": credit.granted_at_ms,
            "expires_at": credit.expires_at,
            "expires_at_ms": credit.expires_at_ms,
        })).collect::<Vec<_>>(),
        "payload_kind": "sanitized_reset_credit_summary_v1",
    }))
}

fn workspace_daily_resolution(
    daily_workspace: &EndpointResult,
    collected_at_ms: i64,
) -> data_sources::RuntimeResolution {
    let provider = daily_workspace
        .ok
        .then_some(data_sources::ProviderKind::BackendApi);
    data_sources::RuntimeResolution {
        capability_key: data_sources::WORKSPACE_DAILY_CAPABILITY_KEY.to_string(),
        provider,
        supplemental_providers: Vec::new(),
        fallback_used: false,
        transport_source: transport_source(daily_workspace.source),
        status: if daily_workspace.ok {
            data_sources::RouteStatus::Success
        } else {
            data_sources::RouteStatus::Unavailable
        },
        adapter_version: provider.map(|_| "daily_workspace_usage_v1".to_string()),
        collected_at_ms,
        detail: daily_workspace.error.clone(),
        shadow: None,
    }
}

fn route_status(usage_ok: bool, reset_credits_ok: bool) -> data_sources::RouteStatus {
    match (usage_ok, reset_credits_ok) {
        (true, true) => data_sources::RouteStatus::Success,
        (true, false) | (false, true) => data_sources::RouteStatus::Partial,
        (false, false) => data_sources::RouteStatus::Unavailable,
    }
}

fn transport_source(source: EndpointResultSource) -> data_sources::TransportSource {
    match source {
        EndpointResultSource::Live => data_sources::TransportSource::Live,
        EndpointResultSource::Cache => data_sources::TransportSource::Cache,
        EndpointResultSource::Empty => data_sources::TransportSource::Empty,
    }
}

fn unavailable_dashboard_data_sources(
    collected_at_ms: i64,
    detail: Option<String>,
) -> data_sources::DashboardDataSources {
    data_sources::DashboardDataSources {
        resolutions: [
            data_sources::QUOTA_CAPABILITY_KEY,
            data_sources::WORKSPACE_DAILY_CAPABILITY_KEY,
        ]
        .into_iter()
        .map(|capability_key| data_sources::RuntimeResolution {
            capability_key: capability_key.to_string(),
            provider: None,
            supplemental_providers: Vec::new(),
            fallback_used: false,
            transport_source: data_sources::TransportSource::Empty,
            status: data_sources::RouteStatus::Unavailable,
            adapter_version: None,
            collected_at_ms,
            detail: detail.clone(),
            shadow: None,
        })
        .collect(),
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

struct DashboardCollectionPayload {
    usage: EndpointResult,
    daily_workspace: EndpointResult,
    reset_credits: EndpointResult,
    data_sources: data_sources::DashboardDataSources,
    shadow_endpoint_results: Vec<EndpointResult>,
    error: Option<String>,
}

fn finalize_dashboard(
    app: &tauri::AppHandle,
    app_settings: &settings::AppSettings,
    credentials: &CodexCredentials,
    payload: DashboardCollectionPayload,
) -> CodexDashboardResult {
    let DashboardCollectionPayload {
        usage,
        daily_workspace,
        reset_credits,
        data_sources,
        shadow_endpoint_results,
        error,
    } = payload;
    let metric_config = metric_config(app_settings);
    let derived_metrics = metrics::derive_dashboard_metrics_with_config(
        usage.parsed_response.as_ref(),
        daily_workspace.parsed_response.as_ref(),
        &metric_config,
    );
    let error =
        error.or_else(|| dashboard_endpoint_error(&usage, &daily_workspace, &reset_credits));

    let mut result = CodexDashboardResult {
        success: usage.ok && daily_workspace.ok && reset_credits.ok,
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
        data_sources,
        shadow_endpoint_results,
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

fn dashboard_endpoint_error(
    usage: &EndpointResult,
    daily_workspace: &EndpointResult,
    reset_credits: &EndpointResult,
) -> Option<String> {
    let errors = [usage, daily_workspace, reset_credits]
        .into_iter()
        .filter(|endpoint| !endpoint.ok)
        .map(|endpoint| {
            format!(
                "{}: {}",
                endpoint.key,
                endpoint.error.as_deref().unwrap_or("endpoint unavailable")
            )
        })
        .collect::<Vec<_>>();
    (!errors.is_empty()).then(|| errors.join("; "))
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
    if !result.reset_credits.ok {
        candidates.push(notifications::candidate(
            "endpoint_failure:rate_limit_reset_credits",
            "error",
            "Codex reset credits endpoint failed",
            result.reset_credits.error.clone().unwrap_or_else(|| {
                "rate_limit_reset_credits did not return a successful response.".to_string()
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

    let capability_provenance = match result
        .data_sources
        .resolutions
        .iter()
        .map(|resolution| resolution.to_storage(&snapshot_id))
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(provenance) => provenance,
        Err(error) => {
            result.storage_error = Some(error);
            return;
        }
    };

    match storage::write_snapshot_with_provenance(
        &db_path,
        &snapshot,
        &samples,
        &projection,
        &capability_provenance,
    ) {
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
    let mut endpoints = vec![&result.usage];

    if result.daily_workspace.source != EndpointResultSource::Cache {
        endpoints.push(&result.daily_workspace);
    }

    endpoints.push(&result.reset_credits);
    endpoints.extend(
        result
            .shadow_endpoint_results
            .iter()
            .filter(|endpoint| endpoint.source != EndpointResultSource::Empty),
    );

    let mut seen_keys = std::collections::BTreeSet::new();
    let mut samples = Vec::new();
    for endpoint in endpoints {
        if !seen_keys.insert(endpoint.key.as_str()) {
            continue;
        }
        samples.push(endpoint_sample_for_result(
            snapshot_id,
            collected_at_ms,
            endpoint,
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
    let successful_endpoints = [
        result.usage.ok,
        result.daily_workspace.ok,
        result.reset_credits.ok,
    ]
    .into_iter()
    .filter(|ok| *ok)
    .count();
    if successful_endpoints == 3 {
        "success"
    } else if successful_endpoints > 0 {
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

    fn quota_result(windows: Vec<parsers::ParsedUsageWindow>) -> EndpointResult {
        app_server_endpoint_result(
            &WHAM_USAGE,
            20,
            parsers::ParsedEndpointData::WhamUsage {
                windows,
                access: parsers::ParsedUsageAccess {
                    allowed: Some(true),
                    ..parsers::ParsedUsageAccess::default()
                },
            },
        )
    }

    fn reset_credit_result(available_count: i64, total_earned_count: i64) -> EndpointResult {
        app_server_endpoint_result(
            &RATE_LIMIT_RESET_CREDITS,
            20,
            parsers::ParsedEndpointData::RateLimitResetCredits {
                available_count: Some(available_count),
                total_earned_count: Some(total_earned_count),
                credits: Vec::new(),
            },
        )
    }

    fn quota_window(
        key: &str,
        used_percent: f64,
        limit_window_seconds: i64,
        reset_at_ms: i64,
    ) -> parsers::ParsedUsageWindow {
        parsers::ParsedUsageWindow {
            window_key: key.to_string(),
            used_percent: Some(used_percent),
            limit_window_seconds: Some(limit_window_seconds),
            reset_at: Some(reset_at_ms / 1_000),
            reset_at_ms: Some(reset_at_ms),
            reset_after_seconds: Some(60),
        }
    }

    fn empty_snapshot_detail_for_sample(
        sample: &storage::EndpointSampleRecord,
    ) -> storage::SnapshotDetail {
        storage::SnapshotDetail {
            snapshot: storage::SnapshotSummary {
                id: sample.snapshot_id.clone(),
                collected_at_ms: sample.collected_at_ms,
                account_id: Some("account".to_string()),
                credential_status: "valid".to_string(),
                overall_status: "success".to_string(),
                created_at_ms: sample.collected_at_ms,
                endpoint_sample_count: 1,
            },
            endpoint_samples: vec![sample.clone()],
            usage_windows: Vec::new(),
            daily_usage_rows: Vec::new(),
            daily_client_rows: Vec::new(),
            daily_model_rows: Vec::new(),
            parser_warnings: Vec::new(),
            derived_metric_snapshots: Vec::new(),
            capability_provenance: Vec::new(),
        }
    }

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
    fn route_status_maps_the_complete_backend_endpoint_matrix() {
        assert_eq!(route_status(true, true), data_sources::RouteStatus::Success);
        assert_eq!(
            route_status(true, false),
            data_sources::RouteStatus::Partial
        );
        assert_eq!(
            route_status(false, true),
            data_sources::RouteStatus::Partial
        );
        assert_eq!(
            route_status(false, false),
            data_sources::RouteStatus::Unavailable
        );
    }

    #[test]
    fn reset_credit_history_payload_excludes_private_fields() {
        let parsed = parsers::ParsedEndpointData::RateLimitResetCredits {
            available_count: Some(1),
            total_earned_count: Some(2),
            credits: vec![parsers::ParsedResetCredit {
                status: "available".to_string(),
                title: "Weekly reset".to_string(),
                granted_at: Some("2026-08-01T00:00:00Z".to_string()),
                granted_at_ms: Some(1_775_174_400_000),
                expires_at: Some("2026-09-01T00:00:00Z".to_string()),
                expires_at_ms: Some(1_777_852_800_000),
            }],
        };

        let payload = sanitized_reset_credit_payload(Some(&parsed)).expect("sanitized payload");
        let encoded = serde_json::to_string(&payload).expect("serialize payload");

        assert_eq!(payload["available_count"], 1);
        assert_eq!(payload["credits"][0]["title"], "Weekly reset");
        assert_eq!(payload["payload_kind"], "sanitized_reset_credit_summary_v1");
        assert!(!encoded.contains("profile_user_id"));
        assert!(!encoded.contains("profile_image_url"));
        assert!(!encoded.contains("\"id\""));
    }

    #[test]
    fn cached_daily_workspace_result_reparses_current_raw_response() {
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
            raw_json: Some(
                r#"{"data":[{"date":"2026-07-02","totals":{"users":1,"threads":2,"turns":3,"credits":4,"uncached_text_input_tokens":5,"cached_text_input_tokens":6,"text_output_tokens":7,"text_total_tokens":18},"clients":[{"client_id":"codex","users":1,"threads":2,"turns":3,"credits":4,"uncached_text_input_tokens":5,"cached_text_input_tokens":6,"text_output_tokens":7,"text_total_tokens":18}],"models":[{"model":"gpt-5.5","users":1,"threads":2,"turns":3,"credits":4}]}]}"#
                    .to_string(),
            ),
            error: None,
            parser_name: "daily_workspace_usage".to_string(),
            parser_version: DAILY_WORKSPACE_USAGE.parser.version,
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
                parser_version: DAILY_WORKSPACE_USAGE.parser.version,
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
                parser_version: DAILY_WORKSPACE_USAGE.parser.version,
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
                parser_version: DAILY_WORKSPACE_USAGE.parser.version,
            }],
            parser_warnings: vec![storage::ParserWarningRecord {
                id: "warning-daily".to_string(),
                endpoint_sample_id: "sample-daily".to_string(),
                endpoint_key: DAILY_WORKSPACE_USAGE.key.to_string(),
                parser_name: "daily_workspace_usage".to_string(),
                parser_version: DAILY_WORKSPACE_USAGE.parser.version,
                warning_key: "shape".to_string(),
                message: "shape drift".to_string(),
                json_path: Some("$.rows".to_string()),
                created_at_ms: cached_at_ms,
            }],
            derived_metric_snapshots: Vec::new(),
            capability_provenance: Vec::new(),
        };

        let result = cached_daily_workspace_endpoint_result(sample, detail);

        assert_eq!(result.source, EndpointResultSource::Cache);
        assert_eq!(result.cached_at_ms, Some(cached_at_ms));
        assert_eq!(result.duration_ms, 0);
        assert!(result.parser_warnings.is_empty());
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

    #[test]
    fn cached_daily_projection_without_raw_requires_the_current_parser_version() {
        let cached_at_ms = 1_800_000_000_000;
        let current_sample = storage::EndpointSampleRecord {
            id: "sample-current-daily".to_string(),
            snapshot_id: "snapshot-current-daily".to_string(),
            endpoint_key: DAILY_WORKSPACE_USAGE.key.to_string(),
            method: "GET".to_string(),
            url: "https://example.test/daily".to_string(),
            status_code: Some(200),
            duration_ms: 10,
            ok: true,
            raw_json: None,
            error: None,
            parser_name: DAILY_WORKSPACE_USAGE.parser.name.to_string(),
            parser_version: DAILY_WORKSPACE_USAGE.parser.version,
            schema_hash: None,
            collected_at_ms: cached_at_ms,
        };
        let current_result = cached_daily_workspace_endpoint_result(
            current_sample.clone(),
            empty_snapshot_detail_for_sample(&current_sample),
        );

        assert!(current_result.ok);
        assert!(matches!(
            current_result.parsed_response,
            Some(parsers::ParsedEndpointData::DailyWorkspaceUsage { rows }) if rows.is_empty()
        ));

        let stale_sample = storage::EndpointSampleRecord {
            id: "sample-stale-daily".to_string(),
            snapshot_id: "snapshot-stale-daily".to_string(),
            parser_version: DAILY_WORKSPACE_USAGE.parser.version.saturating_add(1),
            ..current_sample
        };
        let stale_result = cached_daily_workspace_endpoint_result(
            stale_sample.clone(),
            empty_snapshot_detail_for_sample(&stale_sample),
        );

        assert!(!stale_result.ok);
        assert!(stale_result.parsed_response.is_none());
        assert!(stale_result
            .error
            .as_deref()
            .is_some_and(|error| error.contains("current parser")));
    }

    #[test]
    fn quota_route_prefers_app_server_and_retains_backend_only_fields() {
        let primary = quota_window("primary", 25.0, 18_000, 1_800_000_000_000);
        let secondary = quota_window("secondary", 40.0, 604_800, 1_800_604_800_000);
        let backend_usage = quota_result(vec![primary.clone(), secondary.clone()]);
        let backend_reset = reset_credit_result(2, 7);
        let routed = route_quota_capability(
            AppServerQuotaAttempt {
                result: Ok(app_server::AppServerQuotaSnapshot {
                    selected_bucket_id: "codex".to_string(),
                    windows: vec![parsers::ParsedUsageWindow {
                        reset_after_seconds: None,
                        ..primary
                    }],
                    access: parsers::ParsedUsageAccess {
                        plan_type: Some("pro".to_string()),
                        allowed: Some(false),
                        ..parsers::ParsedUsageAccess::default()
                    },
                    reset_credit_available_count: Some(2),
                    reset_credits: Vec::new(),
                }),
                duration_ms: 15,
            },
            backend_usage,
            backend_reset,
            1_800_000_000_000,
        );

        assert_eq!(routed.usage.key, APP_SERVER_RATE_LIMITS.key);
        assert_eq!(
            routed.resolution.provider,
            Some(data_sources::ProviderKind::AppServer)
        );
        assert_eq!(
            routed.resolution.supplemental_providers,
            vec![data_sources::ProviderKind::BackendApi]
        );
        assert_eq!(routed.shadow_endpoint_results.len(), 2);
        assert!(matches!(
            routed
                .resolution
                .shadow
                .as_ref()
                .map(|shadow| shadow.status),
            Some(data_sources::ShadowStatus::Mismatch)
        ));
        assert_eq!(
            routed
                .resolution
                .shadow
                .as_ref()
                .map(|shadow| shadow.differing_fields.clone()),
            Some(vec!["access.allowed".to_string()])
        );
        let Some(parsers::ParsedEndpointData::WhamUsage { windows, access }) =
            routed.usage.parsed_response
        else {
            panic!("expected routed quota windows");
        };
        assert_eq!(windows.len(), 2);
        assert_eq!(windows[0].reset_after_seconds, Some(60));
        assert_eq!(windows[1].limit_window_seconds, Some(604_800));
        assert_eq!(access.allowed, Some(false));
        let Some(parsers::ParsedEndpointData::RateLimitResetCredits {
            total_earned_count, ..
        }) = routed.reset_credits.parsed_response
        else {
            panic!("expected routed reset credits");
        };
        assert_eq!(total_earned_count, Some(7));
    }

    #[test]
    fn quota_route_supplements_null_app_server_reset_count_without_falling_back() {
        let primary = quota_window("primary", 25.0, 18_000, 1_800_000_000_000);
        let routed = route_quota_capability(
            AppServerQuotaAttempt {
                result: Ok(app_server::AppServerQuotaSnapshot {
                    selected_bucket_id: "codex".to_string(),
                    windows: vec![primary.clone()],
                    access: parsers::ParsedUsageAccess::default(),
                    reset_credit_available_count: None,
                    reset_credits: Vec::new(),
                }),
                duration_ms: 15,
            },
            quota_result(vec![primary]),
            reset_credit_result(3, 9),
            1_800_000_000_000,
        );

        assert_eq!(routed.usage.key, APP_SERVER_RATE_LIMITS.key);
        assert_eq!(
            routed.reset_credits.key,
            APP_SERVER_RATE_LIMIT_RESET_CREDITS.key
        );
        assert_eq!(
            routed.resolution.provider,
            Some(data_sources::ProviderKind::AppServer)
        );
        assert!(!routed.resolution.fallback_used);
        assert_eq!(
            routed.resolution.supplemental_providers,
            vec![data_sources::ProviderKind::BackendApi]
        );
        let Some(parsers::ParsedEndpointData::RateLimitResetCredits {
            available_count,
            total_earned_count,
            ..
        }) = routed.reset_credits.parsed_response
        else {
            panic!("expected routed reset credits");
        };
        assert_eq!(available_count, Some(3));
        assert_eq!(total_earned_count, Some(9));
    }

    #[test]
    fn quota_route_falls_back_to_backend_when_app_server_is_unavailable() {
        let backend_usage = quota_result(vec![quota_window(
            "primary",
            25.0,
            18_000,
            1_800_000_000_000,
        )]);
        let backend_reset = reset_credit_result(1, 3);
        let routed = route_quota_capability(
            AppServerQuotaAttempt {
                result: Err("app-server unavailable".to_string()),
                duration_ms: 10,
            },
            backend_usage,
            backend_reset,
            1_800_000_000_000,
        );

        assert_eq!(routed.usage.key, WHAM_USAGE.key);
        assert_eq!(
            routed.resolution.provider,
            Some(data_sources::ProviderKind::BackendApi)
        );
        assert!(routed.resolution.fallback_used);
        assert_eq!(routed.resolution.status, data_sources::RouteStatus::Success);
        assert!(routed.shadow_endpoint_results.is_empty());
    }

    #[test]
    fn quota_route_does_not_claim_backend_provider_for_semantically_invalid_results() {
        let mut backend_usage = quota_result(Vec::new());
        backend_usage.ok = false;
        backend_usage.parsed_response = None;
        backend_usage.error = Some("semantic validation failed".to_string());
        let mut backend_reset = reset_credit_result(0, 0);
        backend_reset.ok = false;
        backend_reset.parsed_response = None;
        backend_reset.error = Some("semantic validation failed".to_string());

        let routed = route_quota_capability(
            AppServerQuotaAttempt {
                result: Err("app-server unavailable".to_string()),
                duration_ms: 10,
            },
            backend_usage,
            backend_reset,
            1_800_000_000_000,
        );

        assert_eq!(routed.resolution.provider, None);
        assert_eq!(
            routed.resolution.status,
            data_sources::RouteStatus::Unavailable
        );
        assert_eq!(
            routed.resolution.transport_source,
            data_sources::TransportSource::Empty
        );
    }

    #[test]
    fn app_server_route_ignores_invalid_backend_supplement() {
        let primary = quota_window("primary", 25.0, 18_000, 1_800_000_000_000);
        let mut backend_usage = quota_result(vec![quota_window(
            "secondary",
            40.0,
            604_800,
            1_800_604_800_000,
        )]);
        backend_usage.ok = false;
        let mut backend_reset = reset_credit_result(2, 7);
        backend_reset.ok = false;
        let routed = route_quota_capability(
            AppServerQuotaAttempt {
                result: Ok(app_server::AppServerQuotaSnapshot {
                    selected_bucket_id: "codex".to_string(),
                    windows: vec![primary],
                    access: parsers::ParsedUsageAccess::default(),
                    reset_credit_available_count: Some(2),
                    reset_credits: Vec::new(),
                }),
                duration_ms: 15,
            },
            backend_usage,
            backend_reset,
            1_800_000_000_000,
        );

        assert!(routed.resolution.supplemental_providers.is_empty());
        let Some(parsers::ParsedEndpointData::WhamUsage { windows, .. }) =
            routed.usage.parsed_response
        else {
            panic!("expected App Server quota");
        };
        assert_eq!(windows.len(), 1);
        let Some(parsers::ParsedEndpointData::RateLimitResetCredits {
            total_earned_count, ..
        }) = routed.reset_credits.parsed_response
        else {
            panic!("expected App Server reset credits");
        };
        assert_eq!(total_earned_count, None);
    }
}
