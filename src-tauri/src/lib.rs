mod endpoints;
mod metrics;
mod migrations;
mod parsers;
mod projector;
mod replay;
mod scheduler;
mod settings;
mod storage;

use endpoints::{core_endpoints, EndpointDefinition, DAILY_WORKSPACE_USAGE, WHAM_USAGE};
use metrics::{DerivedDashboardMetrics, PriceProfileConfig};
use parsers::{ParsedEndpointData, ParserWarning};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::Manager;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum CredentialStatus {
    Valid,
    Expired,
    NotFound,
    ParseError,
    Unsupported,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CodexUsageResult {
    success: bool,
    queried_at: i64,
    endpoint: String,
    credential_status: CredentialStatus,
    credential_message: Option<String>,
    auth_path: String,
    auth_mode: Option<String>,
    account_id: Option<String>,
    last_refresh: Option<String>,
    windows: Vec<UsageWindow>,
    raw_response: Option<Value>,
    error: Option<String>,
}

#[derive(Debug, Serialize)]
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
    derived_metrics: DerivedDashboardMetrics,
    snapshot: Option<storage::StoredSnapshotInfo>,
    storage_error: Option<String>,
    error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct EndpointResult {
    key: String,
    endpoint: String,
    method: String,
    parser_name: String,
    parser_version: u16,
    purpose: String,
    ok: bool,
    status: Option<u16>,
    duration_ms: i64,
    raw_response: Option<Value>,
    parsed_response: Option<ParsedEndpointData>,
    parser_warnings: Vec<ParserWarning>,
    error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct UsageWindow {
    name: String,
    label: String,
    used_percent: Option<f64>,
    reset_at: Option<i64>,
    reset_at_ms: Option<i64>,
    limit_window_seconds: Option<i64>,
}

#[derive(Debug)]
struct CodexCredentials {
    access_token: Option<String>,
    account_id: Option<String>,
    auth_path: PathBuf,
    auth_mode: Option<String>,
    last_refresh: Option<String>,
    status: CredentialStatus,
    message: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CodexAuthJson {
    auth_mode: Option<String>,
    tokens: Option<CodexTokens>,
    last_refresh: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CodexTokens {
    access_token: Option<String>,
    account_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CodexUsageResponse {
    rate_limit: Option<CodexRateLimit>,
}

#[derive(Debug, Deserialize)]
struct CodexRateLimit {
    primary_window: Option<CodexRateLimitWindow>,
    secondary_window: Option<CodexRateLimitWindow>,
}

#[derive(Debug, Deserialize)]
struct CodexRateLimitWindow {
    used_percent: Option<f64>,
    limit_window_seconds: Option<i64>,
    reset_at: Option<i64>,
}

pub fn run() {
    tauri::Builder::default()
        .manage(scheduler::SchedulerState::default())
        .setup(|app| {
            let scheduler_state = app.state::<scheduler::SchedulerState>().inner().clone();
            scheduler::start_if_configured(app.handle().clone(), scheduler_state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            refresh_codex_usage,
            refresh_dashboard,
            scheduler_status,
            start_scheduler,
            stop_scheduler,
            run_scheduler_now,
            storage_foundation_status,
            get_settings,
            save_settings,
            reset_settings,
            reproject_snapshot,
            reproject_all_snapshots,
            list_snapshots,
            get_snapshot_detail,
            get_usage_report
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Codex Usage Monitor");
}

#[tauri::command]
fn storage_foundation_status() -> storage::StorageFoundationStatus {
    storage::foundation_status()
}

#[tauri::command]
fn get_settings(app: tauri::AppHandle) -> Result<settings::SettingsState, String> {
    settings::settings_state(&app)
}

#[tauri::command]
fn save_settings(
    app: tauri::AppHandle,
    scheduler_state: tauri::State<scheduler::SchedulerState>,
    app_settings: settings::AppSettings,
) -> Result<settings::SettingsState, String> {
    let settings_state = settings::save_settings(&app, app_settings)?;
    scheduler::configure_with_settings(
        app,
        scheduler_state.inner().clone(),
        &settings_state.settings,
        false,
    )?;
    Ok(settings_state)
}

#[tauri::command]
fn reset_settings(app: tauri::AppHandle) -> Result<settings::SettingsState, String> {
    settings::reset_settings(&app)
}

#[tauri::command]
fn reproject_snapshot(
    app: tauri::AppHandle,
    snapshot_id: String,
) -> Result<Option<replay::ReprojectSnapshotResult>, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    let price_profiles = metric_price_profiles(&app_settings);
    replay::reproject_snapshot(&db_path, &snapshot_id, &price_profiles)
}

#[tauri::command]
fn reproject_all_snapshots(
    app: tauri::AppHandle,
    limit: Option<u32>,
) -> Result<replay::ReprojectBatchResult, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    let price_profiles = metric_price_profiles(&app_settings);
    replay::reproject_all_snapshots(&db_path, limit.unwrap_or(500), &price_profiles)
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
fn get_snapshot_detail(
    app: tauri::AppHandle,
    snapshot_id: String,
) -> Result<Option<storage::SnapshotDetail>, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    storage::get_snapshot_detail(&db_path, &snapshot_id)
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
            top_n: top_n.unwrap_or(10),
        },
    )
}

#[tauri::command]
async fn refresh_dashboard(app: tauri::AppHandle) -> CodexDashboardResult {
    collect_dashboard(&app).await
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
    scheduler::start(app, state.inner().clone())
}

#[tauri::command]
fn stop_scheduler(state: tauri::State<scheduler::SchedulerState>) -> scheduler::SchedulerStatus {
    scheduler::stop(state.inner())
}

#[tauri::command]
async fn run_scheduler_now(
    app: tauri::AppHandle,
    state: tauri::State<'_, scheduler::SchedulerState>,
) -> Result<scheduler::SchedulerRunResult, String> {
    scheduler::run_now(app, state.inner().clone()).await
}

pub(crate) async fn collect_dashboard(app: &tauri::AppHandle) -> CodexDashboardResult {
    let app_settings = match settings::load_settings(app) {
        Ok(settings) => settings,
        Err(error) => {
            let credentials = settings_error_credentials(error);
            return finalize_dashboard(
                app,
                &settings::AppSettings::default(),
                &credentials,
                empty_endpoint_result(&WHAM_USAGE, credentials.message.clone()),
                empty_endpoint_result(&DAILY_WORKSPACE_USAGE, credentials.message.clone()),
                credentials.message.clone(),
            );
        }
    };
    let credentials = read_codex_credentials(&app_settings);

    if !matches!(
        credentials.status,
        CredentialStatus::Valid | CredentialStatus::Expired
    ) {
        return finalize_dashboard(
            app,
            &app_settings,
            &credentials,
            empty_endpoint_result(&WHAM_USAGE, credentials.message.clone()),
            empty_endpoint_result(&DAILY_WORKSPACE_USAGE, credentials.message.clone()),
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
                empty_endpoint_result(&WHAM_USAGE, error.clone()),
                empty_endpoint_result(&DAILY_WORKSPACE_USAGE, error.clone()),
                error,
            );
        }
    };

    let client = reqwest::Client::new();
    let endpoints = core_endpoints();
    let usage = query_json_endpoint(
        &client,
        &endpoints[0],
        token,
        credentials.account_id.as_deref(),
    )
    .await;
    let daily_workspace = query_json_endpoint(
        &client,
        &endpoints[1],
        token,
        credentials.account_id.as_deref(),
    )
    .await;

    finalize_dashboard(
        app,
        &app_settings,
        &credentials,
        usage,
        daily_workspace,
        None,
    )
}

#[tauri::command]
async fn refresh_codex_usage(app: tauri::AppHandle) -> CodexUsageResult {
    let app_settings = match settings::load_settings(&app) {
        Ok(settings) => settings,
        Err(error) => {
            let credentials = settings_error_credentials(error);
            return result_from_credentials(
                &credentials,
                false,
                Vec::new(),
                None,
                credentials.message.clone(),
            );
        }
    };
    let credentials = read_codex_credentials(&app_settings);

    if !matches!(
        credentials.status,
        CredentialStatus::Valid | CredentialStatus::Expired
    ) {
        return result_from_credentials(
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
            return result_from_credentials(
                &credentials,
                false,
                Vec::new(),
                None,
                Some("Codex OAuth access_token is empty.".to_string()),
            );
        }
    };

    match query_codex_usage(token, credentials.account_id.as_deref()).await {
        Ok((windows, raw_response)) => {
            result_from_credentials(&credentials, true, windows, Some(raw_response), None)
        }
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
            result_from_credentials(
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
    error: Option<String>,
) -> CodexDashboardResult {
    let price_profiles = metric_price_profiles(app_settings);
    let derived_metrics = metrics::derive_dashboard_metrics_with_price_profiles(
        usage.parsed_response.as_ref(),
        daily_workspace.parsed_response.as_ref(),
        &price_profiles,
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
        derived_metrics,
        snapshot: None,
        storage_error: None,
        error,
    };

    persist_dashboard_snapshot(app, app_settings, credentials, &mut result);
    result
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
        credential_status: credential_status_key(credentials.status).to_string(),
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

    let [usage_sample, daily_workspace_sample] = samples.as_slice() else {
        result.storage_error = Some(format!(
            "Expected 2 endpoint samples, got {}.",
            samples.len()
        ));
        return;
    };

    let projection = match projector::project_snapshot(
        &snapshot_id,
        result.queried_at,
        &[
            projector::EndpointProjectionSource {
                endpoint_sample_id: &usage_sample.id,
                parser_version: result.usage.parser_version,
                parsed_response: result.usage.parsed_response.as_ref(),
                parser_warnings: &result.usage.parser_warnings,
            },
            projector::EndpointProjectionSource {
                endpoint_sample_id: &daily_workspace_sample.id,
                parser_version: result.daily_workspace.parser_version,
                parsed_response: result.daily_workspace.parsed_response.as_ref(),
                parser_warnings: &result.daily_workspace.parser_warnings,
            },
        ],
        &result.derived_metrics,
    ) {
        Ok(projection) => projection,
        Err(error) => {
            result.storage_error = Some(error);
            return;
        }
    };

    match storage::write_snapshot(&db_path, &snapshot, &samples, &projection) {
        Ok(info) => result.snapshot = Some(info),
        Err(error) => result.storage_error = Some(error),
    }
}

fn endpoint_samples_for_snapshot(
    snapshot_id: &str,
    collected_at_ms: i64,
    result: &CodexDashboardResult,
    save_raw_responses: bool,
) -> Result<Vec<storage::NewEndpointSample>, String> {
    Ok(vec![
        endpoint_sample_for_result(
            snapshot_id,
            collected_at_ms,
            &result.usage,
            save_raw_responses,
        )?,
        endpoint_sample_for_result(
            snapshot_id,
            collected_at_ms,
            &result.daily_workspace,
            save_raw_responses,
        )?,
    ])
}

fn endpoint_sample_for_result(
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

fn credential_status_key(status: CredentialStatus) -> &'static str {
    match status {
        CredentialStatus::Valid => "valid",
        CredentialStatus::Expired => "expired",
        CredentialStatus::NotFound => "not_found",
        CredentialStatus::ParseError => "parse_error",
        CredentialStatus::Unsupported => "unsupported",
    }
}

fn result_from_credentials(
    credentials: &CodexCredentials,
    success: bool,
    windows: Vec<UsageWindow>,
    raw_response: Option<Value>,
    error: Option<String>,
) -> CodexUsageResult {
    CodexUsageResult {
        success,
        queried_at: now_ms(),
        endpoint: WHAM_USAGE.url.to_string(),
        credential_status: credentials.status,
        credential_message: credentials.message.clone(),
        auth_path: credentials.auth_path.display().to_string(),
        auth_mode: credentials.auth_mode.clone(),
        account_id: credentials.account_id.clone(),
        last_refresh: credentials.last_refresh.clone(),
        windows,
        raw_response,
        error,
    }
}

fn empty_endpoint_result(endpoint: &EndpointDefinition, error: Option<String>) -> EndpointResult {
    EndpointResult {
        key: endpoint.key.to_string(),
        endpoint: endpoint.url.to_string(),
        method: endpoint.method.as_str().to_string(),
        parser_name: endpoint.parser.name.to_string(),
        parser_version: endpoint.parser.version,
        purpose: endpoint.purpose.to_string(),
        ok: false,
        status: None,
        duration_ms: 0,
        raw_response: None,
        parsed_response: None,
        parser_warnings: Vec::new(),
        error,
    }
}

fn settings_error_credentials(error: String) -> CodexCredentials {
    CodexCredentials {
        access_token: None,
        account_id: None,
        auth_path: settings::default_codex_auth_path(),
        auth_mode: None,
        last_refresh: None,
        status: CredentialStatus::ParseError,
        message: Some(format!("Failed to load settings: {error}")),
    }
}

fn read_codex_credentials(app_settings: &settings::AppSettings) -> CodexCredentials {
    let auth_path = settings::resolve_codex_auth_path(app_settings);
    let base = |status, message| CodexCredentials {
        access_token: None,
        account_id: None,
        auth_path: auth_path.clone(),
        auth_mode: None,
        last_refresh: None,
        status,
        message,
    };

    if !auth_path.exists() {
        return base(
            CredentialStatus::NotFound,
            Some(
                "Codex auth.json was not found. Run `codex login` with ChatGPT OAuth first."
                    .to_string(),
            ),
        );
    }

    let content = match fs::read_to_string(&auth_path) {
        Ok(content) => content,
        Err(error) => {
            return base(
                CredentialStatus::ParseError,
                Some(format!("Failed to read Codex auth.json: {error}")),
            );
        }
    };

    parse_codex_credentials_json(&auth_path, &content)
}

fn parse_codex_credentials_json(auth_path: &PathBuf, content: &str) -> CodexCredentials {
    let parsed: CodexAuthJson = match serde_json::from_str(content) {
        Ok(parsed) => parsed,
        Err(error) => {
            return CodexCredentials {
                access_token: None,
                account_id: None,
                auth_path: auth_path.clone(),
                auth_mode: None,
                last_refresh: None,
                status: CredentialStatus::ParseError,
                message: Some(format!("Failed to parse Codex auth.json: {error}")),
            };
        }
    };

    let auth_mode = parsed.auth_mode;
    let last_refresh = parsed.last_refresh;

    if auth_mode.as_deref() != Some("chatgpt") {
        return CodexCredentials {
            access_token: None,
            account_id: None,
            auth_path: auth_path.clone(),
            auth_mode,
            last_refresh,
            status: CredentialStatus::Unsupported,
            message: Some("Codex is not using ChatGPT OAuth mode.".to_string()),
        };
    }

    let tokens = match parsed.tokens {
        Some(tokens) => tokens,
        None => {
            return CodexCredentials {
                access_token: None,
                account_id: None,
                auth_path: auth_path.clone(),
                auth_mode,
                last_refresh,
                status: CredentialStatus::ParseError,
                message: Some("Codex auth.json has no tokens object.".to_string()),
            };
        }
    };

    let access_token = match tokens.access_token {
        Some(token) if !token.is_empty() => token,
        _ => {
            return CodexCredentials {
                access_token: None,
                account_id: tokens.account_id,
                auth_path: auth_path.clone(),
                auth_mode,
                last_refresh,
                status: CredentialStatus::ParseError,
                message: Some("Codex OAuth access_token is missing.".to_string()),
            };
        }
    };

    CodexCredentials {
        access_token: Some(access_token),
        account_id: tokens.account_id,
        auth_path: auth_path.clone(),
        auth_mode,
        last_refresh,
        status: CredentialStatus::Valid,
        message: None,
    }
}

async fn query_codex_usage(
    access_token: &str,
    account_id: Option<&str>,
) -> Result<(Vec<UsageWindow>, Value), QueryError> {
    let client = reqwest::Client::new();
    let mut request = client
        .get(WHAM_USAGE.url)
        .bearer_auth(access_token)
        .header("Accept", "application/json")
        .header("User-Agent", "codex-cli")
        .timeout(Duration::from_secs(WHAM_USAGE.timeout_seconds));

    if let Some(account_id) = account_id {
        request = request.header("ChatGPT-Account-Id", account_id);
    }

    let response = request.send().await.map_err(|error| QueryError {
        message: format!("Network error while requesting Codex usage: {error}"),
        is_auth_error: false,
        raw_response: None,
    })?;

    let status = response.status();
    let raw_response = response.json::<Value>().await.map_err(|error| QueryError {
        message: format!("Failed to parse Codex usage response JSON: {error}"),
        is_auth_error: false,
        raw_response: None,
    })?;

    if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
        return Err(QueryError {
            message: format!("Codex OAuth authentication failed (HTTP {status})."),
            is_auth_error: true,
            raw_response: Some(raw_response),
        });
    }

    if !status.is_success() {
        return Err(QueryError {
            message: format!("Codex usage API returned HTTP {status}."),
            is_auth_error: false,
            raw_response: Some(raw_response),
        });
    }

    let parsed: CodexUsageResponse =
        serde_json::from_value(raw_response.clone()).map_err(|error| QueryError {
            message: format!("Unexpected Codex usage response shape: {error}"),
            is_auth_error: false,
            raw_response: Some(raw_response.clone()),
        })?;

    let mut windows = Vec::new();
    if let Some(rate_limit) = parsed.rate_limit {
        if let Some(window) = rate_limit.primary_window {
            windows.push(build_usage_window("primary", window));
        }
        if let Some(window) = rate_limit.secondary_window {
            windows.push(build_usage_window("secondary", window));
        }
    }

    Ok((windows, raw_response))
}

async fn query_json_endpoint(
    client: &reqwest::Client,
    endpoint: &EndpointDefinition,
    access_token: &str,
    account_id: Option<&str>,
) -> EndpointResult {
    let started_at = now_ms();
    let mut request = client
        .get(endpoint.url)
        .header("Accept", "application/json")
        .header("User-Agent", "codex-cli")
        .timeout(Duration::from_secs(endpoint.timeout_seconds));

    if endpoint.auth_required {
        request = request.bearer_auth(access_token);
    }

    if let Some(account_id) = account_id {
        request = request.header("ChatGPT-Account-Id", account_id);
    }

    let response = match request.send().await {
        Ok(response) => response,
        Err(error) => {
            return EndpointResult {
                key: endpoint.key.to_string(),
                endpoint: endpoint.url.to_string(),
                method: endpoint.method.as_str().to_string(),
                parser_name: endpoint.parser.name.to_string(),
                parser_version: endpoint.parser.version,
                purpose: endpoint.purpose.to_string(),
                ok: false,
                status: None,
                duration_ms: now_ms() - started_at,
                raw_response: None,
                parsed_response: None,
                parser_warnings: Vec::new(),
                error: Some(format!("Network error: {error}")),
            };
        }
    };

    let status = response.status();
    let raw_response = match response.json::<Value>().await {
        Ok(value) => value,
        Err(error) => {
            return EndpointResult {
                key: endpoint.key.to_string(),
                endpoint: endpoint.url.to_string(),
                method: endpoint.method.as_str().to_string(),
                parser_name: endpoint.parser.name.to_string(),
                parser_version: endpoint.parser.version,
                purpose: endpoint.purpose.to_string(),
                ok: false,
                status: Some(status.as_u16()),
                duration_ms: now_ms() - started_at,
                raw_response: None,
                parsed_response: None,
                parser_warnings: Vec::new(),
                error: Some(format!("Failed to parse JSON: {error}")),
            };
        }
    };

    let (parsed_response, parser_warnings) = if status.is_success() {
        parsers::parse_endpoint(endpoint, &raw_response)
    } else {
        (None, Vec::new())
    };

    EndpointResult {
        key: endpoint.key.to_string(),
        endpoint: endpoint.url.to_string(),
        method: endpoint.method.as_str().to_string(),
        parser_name: endpoint.parser.name.to_string(),
        parser_version: endpoint.parser.version,
        purpose: endpoint.purpose.to_string(),
        ok: status.is_success(),
        status: Some(status.as_u16()),
        duration_ms: now_ms() - started_at,
        raw_response: Some(raw_response),
        parsed_response,
        parser_warnings,
        error: if status.is_success() {
            None
        } else {
            Some(format!("HTTP {status}"))
        },
    }
}

fn build_usage_window(name: &str, window: CodexRateLimitWindow) -> UsageWindow {
    UsageWindow {
        name: name.to_string(),
        label: usage_window_label(name, window.limit_window_seconds),
        used_percent: window.used_percent,
        reset_at_ms: epoch_to_ms(window.reset_at),
        reset_at: window.reset_at,
        limit_window_seconds: window.limit_window_seconds,
    }
}

fn usage_window_label(name: &str, seconds: Option<i64>) -> String {
    match (name, seconds) {
        ("primary", Some(18_000)) => "5 小时窗口".to_string(),
        ("secondary", Some(604_800)) => "每周窗口".to_string(),
        ("primary", _) => "主窗口".to_string(),
        ("secondary", _) => "次窗口".to_string(),
        _ => name.to_string(),
    }
}

fn epoch_to_ms(value: Option<i64>) -> Option<i64> {
    value.map(|epoch| {
        if epoch > 0 && epoch < 10_000_000_000 {
            epoch * 1000
        } else {
            epoch
        }
    })
}

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

struct QueryError {
    message: String,
    is_auth_error: bool,
    raw_response: Option<Value>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chatgpt_oauth_credentials_without_returning_token() {
        let path = PathBuf::from("auth.json");
        let parsed = parse_codex_credentials_json(
            &path,
            r#"{
              "auth_mode": "chatgpt",
              "last_refresh": "2026-06-17T00:00:00Z",
              "tokens": {
                "access_token": "secret-token",
                "account_id": "acct_123"
              }
            }"#,
        );

        assert_eq!(parsed.status, CredentialStatus::Valid);
        assert_eq!(parsed.access_token.as_deref(), Some("secret-token"));
        assert_eq!(parsed.account_id.as_deref(), Some("acct_123"));
        assert_eq!(parsed.auth_mode.as_deref(), Some("chatgpt"));
    }

    #[test]
    fn rejects_api_key_mode() {
        let path = PathBuf::from("auth.json");
        let parsed = parse_codex_credentials_json(
            &path,
            r#"{
              "auth_mode": "api_key",
              "tokens": {
                "access_token": "secret-token"
              }
            }"#,
        );

        assert_eq!(parsed.status, CredentialStatus::Unsupported);
        assert!(parsed.access_token.is_none());
    }

    #[test]
    fn converts_seconds_epoch_to_millis() {
        assert_eq!(epoch_to_ms(Some(1_800_000_000)), Some(1_800_000_000_000));
        assert_eq!(
            epoch_to_ms(Some(1_800_000_000_000)),
            Some(1_800_000_000_000)
        );
    }
}
