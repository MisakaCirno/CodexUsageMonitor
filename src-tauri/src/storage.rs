use crate::migrations;
use chrono::NaiveDate;
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};
use serde::Serialize;
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

pub const STORAGE_SCHEMA_VERSION: u16 = migrations::LATEST_SCHEMA_VERSION;
pub const RAW_RESPONSE_FORMAT_VERSION: u16 = 1;
pub const DEFAULT_DATABASE_FILE_NAME: &str = "codex-usage-monitor.sqlite3";

static ID_SEQUENCE: AtomicU64 = AtomicU64::new(1);
const SQLITE_BUSY_TIMEOUT_MS: u64 = 5_000;

const PLANNED_TABLES: [&str; 14] = [
    "snapshots",
    "endpoint_samples",
    "collection_runs",
    "usage_windows",
    "daily_usage_rows",
    "daily_client_rows",
    "daily_model_rows",
    "parser_warnings",
    "derived_metric_snapshots",
    "codex_thread_rollup_cache",
    "codex_thread_rollup_cache_v2",
    "codex_usage_ledger_cache",
    "subscription_periods",
    "snapshot_capability_provenance",
];

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageFoundationStatus {
    pub schema_version: u16,
    pub raw_response_format_version: u16,
    pub database_file_name: &'static str,
    pub planned_tables: Vec<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageTableCount {
    pub table_name: String,
    pub row_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageMaintenanceStatus {
    pub database_path: String,
    pub existed_before_open: bool,
    pub file_size_bytes: i64,
    pub schema_version: u16,
    pub latest_schema_version: u16,
    pub table_counts: Vec<StorageTableCount>,
    pub raw_response_count: i64,
    pub raw_response_chars: i64,
    pub latest_snapshot_collected_at_ms: Option<i64>,
    pub latest_collection_run_started_at_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyUsageHistoryBounds {
    pub row_count: i64,
    pub first_usage_date: Option<String>,
    pub latest_usage_date: Option<String>,
}

#[derive(Debug)]
pub struct NewSnapshot {
    pub id: String,
    pub collected_at_ms: i64,
    pub account_id: Option<String>,
    pub credential_status: String,
    pub overall_status: String,
    pub created_at_ms: i64,
}

#[derive(Debug)]
pub struct NewEndpointSample {
    pub id: String,
    pub snapshot_id: String,
    pub endpoint_key: String,
    pub method: String,
    pub url: String,
    pub status_code: Option<u16>,
    pub duration_ms: i64,
    pub ok: bool,
    pub raw_json: Option<String>,
    pub error: Option<String>,
    pub parser_name: String,
    pub parser_version: u16,
    pub schema_hash: Option<String>,
    pub collected_at_ms: i64,
}

#[derive(Debug, Clone)]
pub struct NewCapabilityProvenance {
    pub snapshot_id: String,
    pub capability_key: String,
    pub provider: Option<String>,
    pub supplemental_providers_json: String,
    pub transport_source: String,
    pub fallback_used: bool,
    pub route_status: String,
    pub adapter_version: Option<String>,
    pub detail: Option<String>,
    pub shadow_summary_json: Option<String>,
}

#[derive(Debug, Default)]
pub struct NewSnapshotProjection {
    pub usage_windows: Vec<NewUsageWindow>,
    pub daily_usage_rows: Vec<NewDailyUsageRow>,
    pub daily_client_rows: Vec<NewDailyClientRow>,
    pub daily_model_rows: Vec<NewDailyModelRow>,
    pub parser_warnings: Vec<NewParserWarning>,
    pub derived_metric_snapshots: Vec<NewDerivedMetricSnapshot>,
}

#[derive(Debug)]
pub struct NewUsageWindow {
    pub snapshot_id: String,
    pub endpoint_sample_id: String,
    pub window_key: String,
    pub used_percent: Option<f64>,
    pub limit_window_seconds: Option<i64>,
    pub reset_at: Option<i64>,
    pub reset_at_ms: Option<i64>,
    pub reset_after_seconds: Option<i64>,
    pub parser_version: u16,
}

#[derive(Debug)]
pub struct NewDailyUsageRow {
    pub snapshot_id: String,
    pub endpoint_sample_id: String,
    pub usage_date: String,
    pub users: i64,
    pub threads: i64,
    pub turns: i64,
    pub credits: f64,
    pub uncached_text_input_tokens: i64,
    pub cached_text_input_tokens: i64,
    pub text_output_tokens: i64,
    pub text_total_tokens: i64,
    pub parser_version: u16,
}

#[derive(Debug)]
pub struct NewDailyClientRow {
    pub snapshot_id: String,
    pub endpoint_sample_id: String,
    pub usage_date: String,
    pub client_id: String,
    pub users: i64,
    pub threads: i64,
    pub turns: i64,
    pub credits: f64,
    pub uncached_text_input_tokens: i64,
    pub cached_text_input_tokens: i64,
    pub text_output_tokens: i64,
    pub text_total_tokens: i64,
    pub parser_version: u16,
}

#[derive(Debug)]
pub struct NewDailyModelRow {
    pub snapshot_id: String,
    pub endpoint_sample_id: String,
    pub usage_date: String,
    pub model: String,
    pub users: i64,
    pub threads: i64,
    pub turns: i64,
    pub credits: f64,
    pub parser_version: u16,
}

#[derive(Debug)]
pub struct NewParserWarning {
    pub id: String,
    pub endpoint_sample_id: String,
    pub parser_name: String,
    pub parser_version: u16,
    pub warning_key: String,
    pub message: String,
    pub json_path: Option<String>,
    pub created_at_ms: i64,
}

#[derive(Debug)]
pub struct NewDerivedMetricSnapshot {
    pub snapshot_id: String,
    pub metric_key: String,
    pub metric_value_json: String,
    pub formula_name: String,
    pub formula_version: u16,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexThreadRollupCacheEntry {
    pub thread_id: String,
    pub rollout_path: String,
    pub file_size_bytes: i64,
    pub modified_at_ms: i64,
    pub input_tokens: i64,
    pub cached_input_tokens: i64,
    pub cache_write_input_tokens: i64,
    pub output_tokens: i64,
    pub reasoning_output_tokens: i64,
    pub total_tokens: i64,
    pub token_event_count: i64,
    pub parsed_at_ms: i64,
}

#[derive(Debug, Clone)]
pub struct NewSubscriptionPeriod {
    pub chatgpt_plan: String,
    pub billing_period: String,
    pub renewal_status: String,
    pub source: String,
    pub api_period_start_at_ms: i64,
    pub api_period_end_at_ms: i64,
    pub observed_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionPeriodRecord {
    pub id: String,
    pub chatgpt_plan: String,
    pub billing_period: String,
    pub renewal_status: String,
    pub source: String,
    pub api_period_start_at_ms: i64,
    pub api_period_end_at_ms: i64,
    pub effective_period_start_at_ms: i64,
    pub effective_period_end_at_ms: i64,
    pub first_observed_at_ms: i64,
    pub last_observed_at_ms: i64,
    pub last_available_at_ms: Option<i64>,
    pub calibration_status: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredSnapshotInfo {
    pub id: String,
    pub database_path: String,
    pub endpoint_sample_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetentionPruneResult {
    pub retention_days: u32,
    pub cutoff_collected_at_ms: i64,
    pub deleted_snapshots: i64,
    pub deleted_collection_runs: i64,
}

#[derive(Debug)]
pub struct NewCollectionRun {
    pub id: String,
    pub trigger: String,
    pub started_at_ms: i64,
    pub created_at_ms: i64,
}

#[derive(Debug)]
pub struct CollectionRunFinish {
    pub finished_at_ms: i64,
    pub success: bool,
    pub snapshot_id: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionRunRecord {
    pub id: String,
    pub trigger: String,
    pub started_at_ms: i64,
    pub finished_at_ms: Option<i64>,
    pub success: Option<bool>,
    pub snapshot_id: Option<String>,
    pub error: Option<String>,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotSummary {
    pub id: String,
    pub collected_at_ms: i64,
    pub account_id: Option<String>,
    pub credential_status: String,
    pub overall_status: String,
    pub created_at_ms: i64,
    pub endpoint_sample_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EndpointSampleRecord {
    pub id: String,
    pub snapshot_id: String,
    pub endpoint_key: String,
    pub method: String,
    pub url: String,
    pub status_code: Option<u16>,
    pub duration_ms: i64,
    pub ok: bool,
    pub raw_json: Option<String>,
    pub error: Option<String>,
    pub parser_name: String,
    pub parser_version: u16,
    pub schema_hash: Option<String>,
    pub collected_at_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageWindowRecord {
    pub snapshot_id: String,
    pub endpoint_sample_id: String,
    pub endpoint_key: String,
    pub window_key: String,
    pub used_percent: Option<f64>,
    pub limit_window_seconds: Option<i64>,
    pub reset_at: Option<i64>,
    pub reset_at_ms: Option<i64>,
    pub reset_after_seconds: Option<i64>,
    pub parser_version: u16,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyUsageRowRecord {
    pub snapshot_id: String,
    pub endpoint_sample_id: String,
    pub endpoint_key: String,
    pub usage_date: String,
    pub users: i64,
    pub threads: i64,
    pub turns: i64,
    pub credits: f64,
    pub uncached_text_input_tokens: i64,
    pub cached_text_input_tokens: i64,
    pub text_output_tokens: i64,
    pub text_total_tokens: i64,
    pub parser_version: u16,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyClientRowRecord {
    pub snapshot_id: String,
    pub endpoint_sample_id: String,
    pub endpoint_key: String,
    pub usage_date: String,
    pub client_id: String,
    pub users: i64,
    pub threads: i64,
    pub turns: i64,
    pub credits: f64,
    pub uncached_text_input_tokens: i64,
    pub cached_text_input_tokens: i64,
    pub text_output_tokens: i64,
    pub text_total_tokens: i64,
    pub parser_version: u16,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyModelRowRecord {
    pub snapshot_id: String,
    pub endpoint_sample_id: String,
    pub endpoint_key: String,
    pub usage_date: String,
    pub model: String,
    pub users: i64,
    pub threads: i64,
    pub turns: i64,
    pub credits: f64,
    pub parser_version: u16,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParserWarningRecord {
    pub id: String,
    pub endpoint_sample_id: String,
    pub endpoint_key: String,
    pub parser_name: String,
    pub parser_version: u16,
    pub warning_key: String,
    pub message: String,
    pub json_path: Option<String>,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DerivedMetricSnapshotRecord {
    pub snapshot_id: String,
    pub metric_key: String,
    pub metric_value_json: String,
    pub formula_name: String,
    pub formula_version: u16,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityProvenanceRecord {
    pub snapshot_id: String,
    pub collected_at_ms: i64,
    pub capability_key: String,
    pub provider: Option<String>,
    pub supplemental_providers_json: String,
    pub transport_source: String,
    pub fallback_used: bool,
    pub route_status: String,
    pub adapter_version: Option<String>,
    pub detail: Option<String>,
    pub shadow_summary_json: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotDetail {
    pub snapshot: SnapshotSummary,
    pub endpoint_samples: Vec<EndpointSampleRecord>,
    pub usage_windows: Vec<UsageWindowRecord>,
    pub daily_usage_rows: Vec<DailyUsageRowRecord>,
    pub daily_client_rows: Vec<DailyClientRowRecord>,
    pub daily_model_rows: Vec<DailyModelRowRecord>,
    pub parser_warnings: Vec<ParserWarningRecord>,
    pub derived_metric_snapshots: Vec<DerivedMetricSnapshotRecord>,
    pub capability_provenance: Vec<CapabilityProvenanceRecord>,
}

#[derive(Debug, Clone)]
pub struct UsageReportQuery {
    pub from_date: Option<String>,
    pub to_date: Option<String>,
    pub top_n: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageReport {
    pub range: UsageReportRange,
    pub snapshot_stats: ReportSnapshotStats,
    pub latest_snapshot: Option<SnapshotSummary>,
    pub latest_usage_windows: Vec<ReportUsageWindow>,
    pub daily_totals: Vec<ReportDailyUsageTotal>,
    pub client_totals: Vec<ReportClientUsageTotal>,
    pub model_totals: Vec<ReportModelUsageTotal>,
    pub daily_client_totals: Vec<ReportDailyClientUsageTotal>,
    pub daily_model_totals: Vec<ReportDailyModelUsageTotal>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageReportRange {
    pub from_date: Option<String>,
    pub to_date: Option<String>,
    pub top_n: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportSnapshotStats {
    pub total_snapshots: i64,
    pub success_snapshots: i64,
    pub partial_failure_snapshots: i64,
    pub failed_snapshots: i64,
    pub first_collected_at_ms: Option<i64>,
    pub last_collected_at_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportUsageWindow {
    pub source_snapshot_id: String,
    pub source_collected_at_ms: i64,
    pub window_key: String,
    pub used_percent: Option<f64>,
    pub limit_window_seconds: Option<i64>,
    pub reset_at: Option<i64>,
    pub reset_at_ms: Option<i64>,
    pub reset_after_seconds: Option<i64>,
    pub parser_version: u16,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportDailyUsageTotal {
    pub usage_date: String,
    pub source_snapshot_id: String,
    pub source_collected_at_ms: i64,
    pub users: i64,
    pub threads: i64,
    pub turns: i64,
    pub credits: f64,
    pub uncached_text_input_tokens: i64,
    pub cached_text_input_tokens: i64,
    pub text_output_tokens: i64,
    pub text_total_tokens: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportClientUsageTotal {
    pub client_id: String,
    pub days: i64,
    pub first_date: String,
    pub last_date: String,
    pub users: i64,
    pub threads: i64,
    pub turns: i64,
    pub credits: f64,
    pub uncached_text_input_tokens: i64,
    pub cached_text_input_tokens: i64,
    pub text_output_tokens: i64,
    pub text_total_tokens: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportModelUsageTotal {
    pub model: String,
    pub days: i64,
    pub first_date: String,
    pub last_date: String,
    pub users: i64,
    pub threads: i64,
    pub turns: i64,
    pub credits: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportDailyClientUsageTotal {
    pub usage_date: String,
    pub client_id: String,
    pub users: i64,
    pub threads: i64,
    pub turns: i64,
    pub credits: f64,
    pub uncached_text_input_tokens: i64,
    pub cached_text_input_tokens: i64,
    pub text_output_tokens: i64,
    pub text_total_tokens: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportDailyModelUsageTotal {
    pub usage_date: String,
    pub model: String,
    pub users: i64,
    pub threads: i64,
    pub turns: i64,
    pub credits: f64,
}

pub fn foundation_status() -> StorageFoundationStatus {
    StorageFoundationStatus {
        schema_version: STORAGE_SCHEMA_VERSION,
        raw_response_format_version: RAW_RESPONSE_FORMAT_VERSION,
        database_file_name: DEFAULT_DATABASE_FILE_NAME,
        planned_tables: PLANNED_TABLES.to_vec(),
    }
}

pub fn maintenance_status(db_path: &Path) -> Result<StorageMaintenanceStatus, String> {
    let existed_before_open = db_path.exists();
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;

    let schema_version = migrations::user_version(&connection)?;
    let table_counts = PLANNED_TABLES
        .iter()
        .map(|table_name| {
            count_table_rows(&connection, table_name).map(|row_count| StorageTableCount {
                table_name: (*table_name).to_string(),
                row_count,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let raw_response_count = connection
        .query_row(
            "SELECT COALESCE(SUM(CASE WHEN raw_json IS NOT NULL THEN 1 ELSE 0 END), 0) FROM endpoint_samples",
            [],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|error| format!("Failed to count stored raw responses: {error}"))?;
    let raw_response_chars = connection
        .query_row(
            "SELECT COALESCE(SUM(LENGTH(raw_json)), 0) FROM endpoint_samples",
            [],
            |row| row.get::<_, i64>(0),
        )
        .map_err(|error| format!("Failed to measure stored raw responses: {error}"))?;
    let latest_snapshot_collected_at_ms = connection
        .query_row("SELECT MAX(collected_at_ms) FROM snapshots", [], |row| {
            row.get::<_, Option<i64>>(0)
        })
        .map_err(|error| format!("Failed to read latest snapshot time: {error}"))?;
    let latest_collection_run_started_at_ms = connection
        .query_row(
            "SELECT MAX(started_at_ms) FROM collection_runs",
            [],
            |row| row.get::<_, Option<i64>>(0),
        )
        .map_err(|error| format!("Failed to read latest collection run time: {error}"))?;
    let file_size_bytes = fs::metadata(db_path)
        .map(|metadata| metadata.len().min(i64::MAX as u64) as i64)
        .unwrap_or(0);

    Ok(StorageMaintenanceStatus {
        database_path: db_path.display().to_string(),
        existed_before_open,
        file_size_bytes,
        schema_version,
        latest_schema_version: STORAGE_SCHEMA_VERSION,
        table_counts,
        raw_response_count,
        raw_response_chars,
        latest_snapshot_collected_at_ms,
        latest_collection_run_started_at_ms,
    })
}

pub fn next_id(prefix: &str, timestamp_ms: i64) -> String {
    let sequence = ID_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{timestamp_ms}-{sequence}")
}

pub fn upsert_subscription_period(
    db_path: &Path,
    period: &NewSubscriptionPeriod,
) -> Result<SubscriptionPeriodRecord, String> {
    let mut connection = open_database(db_path)?;
    initialize_schema(&connection)?;
    let transaction = connection
        .transaction()
        .map_err(|error| format!("Failed to start subscription period transaction: {error}"))?;
    let existing_id = transaction
        .query_row(
            "SELECT id FROM subscription_periods WHERE api_period_end_at_ms = ?1",
            params![period.api_period_end_at_ms],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| format!("Failed to find subscription period: {error}"))?;

    let id = existing_id.unwrap_or_else(|| next_id("subscription-period", period.observed_at_ms));
    transaction
        .execute(
            r#"
            INSERT INTO subscription_periods (
              id,
              chatgpt_plan,
              billing_period,
              renewal_status,
              source,
              api_period_start_at_ms,
              api_period_end_at_ms,
              effective_period_start_at_ms,
              effective_period_end_at_ms,
              first_observed_at_ms,
              last_observed_at_ms,
              last_available_at_ms,
              calibration_status,
              created_at_ms,
              updated_at_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?6, ?7, ?8, ?8, NULL, 'pending', ?8, ?8)
            ON CONFLICT(api_period_end_at_ms) DO UPDATE SET
              chatgpt_plan = excluded.chatgpt_plan,
              billing_period = excluded.billing_period,
              renewal_status = excluded.renewal_status,
              source = excluded.source,
              api_period_start_at_ms = excluded.api_period_start_at_ms,
              last_observed_at_ms = MAX(subscription_periods.last_observed_at_ms, excluded.last_observed_at_ms),
              updated_at_ms = MAX(subscription_periods.updated_at_ms, excluded.updated_at_ms)
            "#,
            params![
                &id,
                &period.chatgpt_plan,
                &period.billing_period,
                &period.renewal_status,
                &period.source,
                period.api_period_start_at_ms,
                period.api_period_end_at_ms,
                period.observed_at_ms,
            ],
        )
        .map_err(|error| format!("Failed to store subscription period: {error}"))?;

    recalibrate_subscription_periods(&transaction, period.observed_at_ms)?;
    let stored = query_subscription_period_by_end(&transaction, period.api_period_end_at_ms)?
        .ok_or_else(|| "Stored subscription period could not be read back.".to_string())?;
    transaction
        .commit()
        .map_err(|error| format!("Failed to commit subscription period: {error}"))?;
    Ok(stored)
}

pub fn record_subscription_availability(
    db_path: &Path,
    available_at_ms: i64,
) -> Result<Option<SubscriptionPeriodRecord>, String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;
    let current = query_latest_subscription_period(&connection)?;
    let Some(current) = current else {
        return Ok(None);
    };
    if current.calibration_status != "pending" {
        return Ok(Some(current));
    }

    let effective_end_at_ms = current
        .effective_period_end_at_ms
        .max(available_at_ms.saturating_add(1));
    let last_available_at_ms = current
        .last_available_at_ms
        .map(|value| value.max(available_at_ms))
        .unwrap_or(available_at_ms);
    connection
        .execute(
            r#"
            UPDATE subscription_periods
            SET
              effective_period_end_at_ms = ?1,
              last_available_at_ms = ?2,
              updated_at_ms = MAX(updated_at_ms, ?2)
            WHERE id = ?3
            "#,
            params![effective_end_at_ms, last_available_at_ms, &current.id],
        )
        .map_err(|error| format!("Failed to extend effective subscription period: {error}"))?;

    query_latest_subscription_period(&connection)
}

fn recalibrate_subscription_periods(
    transaction: &Transaction<'_>,
    updated_at_ms: i64,
) -> Result<(), String> {
    let mut statement = transaction
        .prepare(
            r#"
            SELECT id, api_period_start_at_ms, api_period_end_at_ms
            FROM subscription_periods
            ORDER BY api_period_end_at_ms ASC, id ASC
            "#,
        )
        .map_err(|error| format!("Failed to prepare subscription calibration: {error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })
        .map_err(|error| format!("Failed to query subscription calibration rows: {error}"))?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| format!("Failed to read subscription calibration rows: {error}"))?;
    drop(statement);

    let Some(first) = rows.first() else {
        return Ok(());
    };
    transaction
        .execute(
            "UPDATE subscription_periods SET effective_period_start_at_ms = ?1 WHERE id = ?2",
            params![first.1, &first.0],
        )
        .map_err(|error| format!("Failed to initialize effective subscription period: {error}"))?;

    for pair in rows.windows(2) {
        let current = &pair[0];
        let next = &pair[1];
        let boundary_at_ms = current.2.max(next.1);
        transaction
            .execute(
                r#"
                UPDATE subscription_periods
                SET
                  effective_period_end_at_ms = ?1,
                  calibration_status = 'confirmed',
                  updated_at_ms = MAX(updated_at_ms, ?2)
                WHERE id = ?3
                "#,
                params![boundary_at_ms, updated_at_ms, &current.0],
            )
            .map_err(|error| format!("Failed to confirm subscription period: {error}"))?;
        transaction
            .execute(
                r#"
                UPDATE subscription_periods
                SET
                  effective_period_start_at_ms = ?1,
                  updated_at_ms = MAX(updated_at_ms, ?2)
                WHERE id = ?3
                "#,
                params![boundary_at_ms, updated_at_ms, &next.0],
            )
            .map_err(|error| format!("Failed to calibrate next subscription period: {error}"))?;
    }

    if let Some(latest) = rows.last() {
        transaction
            .execute(
                r#"
                UPDATE subscription_periods
                SET
                  effective_period_end_at_ms = MAX(effective_period_end_at_ms, api_period_end_at_ms),
                  calibration_status = 'pending',
                  updated_at_ms = MAX(updated_at_ms, ?1)
                WHERE id = ?2
                "#,
                params![updated_at_ms, &latest.0],
            )
            .map_err(|error| format!("Failed to mark current subscription period: {error}"))?;
    }
    Ok(())
}

pub(crate) fn query_subscription_period_by_end(
    connection: &Connection,
    api_period_end_at_ms: i64,
) -> Result<Option<SubscriptionPeriodRecord>, String> {
    connection
        .query_row(
            &format!(
                "{} WHERE api_period_end_at_ms = ?1",
                subscription_period_select_sql()
            ),
            params![api_period_end_at_ms],
            subscription_period_from_row,
        )
        .optional()
        .map_err(|error| format!("Failed to read subscription period: {error}"))
}

fn query_latest_subscription_period(
    connection: &Connection,
) -> Result<Option<SubscriptionPeriodRecord>, String> {
    connection
        .query_row(
            &format!(
                "{} ORDER BY api_period_end_at_ms DESC, id DESC LIMIT 1",
                subscription_period_select_sql()
            ),
            [],
            subscription_period_from_row,
        )
        .optional()
        .map_err(|error| format!("Failed to read current subscription period: {error}"))
}

fn subscription_period_select_sql() -> &'static str {
    r#"
    SELECT
      id,
      chatgpt_plan,
      billing_period,
      renewal_status,
      source,
      api_period_start_at_ms,
      api_period_end_at_ms,
      effective_period_start_at_ms,
      effective_period_end_at_ms,
      first_observed_at_ms,
      last_observed_at_ms,
      last_available_at_ms,
      calibration_status,
      created_at_ms,
      updated_at_ms
    FROM subscription_periods
    "#
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn write_snapshot(
    db_path: &Path,
    snapshot: &NewSnapshot,
    endpoint_samples: &[NewEndpointSample],
    projection: &NewSnapshotProjection,
) -> Result<StoredSnapshotInfo, String> {
    write_snapshot_with_provenance(db_path, snapshot, endpoint_samples, projection, &[])
}

pub fn write_snapshot_with_provenance(
    db_path: &Path,
    snapshot: &NewSnapshot,
    endpoint_samples: &[NewEndpointSample],
    projection: &NewSnapshotProjection,
    capability_provenance: &[NewCapabilityProvenance],
) -> Result<StoredSnapshotInfo, String> {
    let mut connection = open_database(db_path)?;
    initialize_schema(&connection)?;
    let transaction = connection
        .transaction()
        .map_err(|error| format!("Failed to start snapshot transaction: {error}"))?;

    transaction
        .execute(
            r#"
            INSERT INTO snapshots (
              id,
              collected_at_ms,
              account_id,
              credential_status,
              overall_status,
              created_at_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            "#,
            params![
                &snapshot.id,
                snapshot.collected_at_ms,
                &snapshot.account_id,
                &snapshot.credential_status,
                &snapshot.overall_status,
                snapshot.created_at_ms
            ],
        )
        .map_err(|error| format!("Failed to insert snapshot: {error}"))?;

    for sample in endpoint_samples {
        transaction
            .execute(
                r#"
                INSERT INTO endpoint_samples (
                  id,
                  snapshot_id,
                  endpoint_key,
                  method,
                  url,
                  status_code,
                  duration_ms,
                  ok,
                  raw_json,
                  error,
                  parser_name,
                  parser_version,
                  schema_hash,
                  collected_at_ms
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                "#,
                params![
                    &sample.id,
                    &sample.snapshot_id,
                    &sample.endpoint_key,
                    &sample.method,
                    &sample.url,
                    sample.status_code.map(i64::from),
                    sample.duration_ms,
                    sample.ok,
                    &sample.raw_json,
                    &sample.error,
                    &sample.parser_name,
                    i64::from(sample.parser_version),
                    &sample.schema_hash,
                    sample.collected_at_ms
                ],
            )
            .map_err(|error| {
                format!(
                    "Failed to insert endpoint sample '{}': {error}",
                    sample.endpoint_key
                )
            })?;
    }

    for provenance in capability_provenance {
        transaction
            .execute(
                r#"
                INSERT INTO snapshot_capability_provenance (
                  snapshot_id,
                  capability_key,
                  provider,
                  supplemental_providers_json,
                  transport_source,
                  fallback_used,
                  route_status,
                  adapter_version,
                  detail,
                  shadow_summary_json
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                "#,
                params![
                    &provenance.snapshot_id,
                    &provenance.capability_key,
                    &provenance.provider,
                    &provenance.supplemental_providers_json,
                    &provenance.transport_source,
                    provenance.fallback_used,
                    &provenance.route_status,
                    &provenance.adapter_version,
                    &provenance.detail,
                    &provenance.shadow_summary_json
                ],
            )
            .map_err(|error| {
                format!(
                    "Failed to insert capability provenance '{}': {error}",
                    provenance.capability_key
                )
            })?;
    }

    insert_projection(&transaction, projection)?;

    transaction
        .commit()
        .map_err(|error| format!("Failed to commit snapshot transaction: {error}"))?;

    Ok(StoredSnapshotInfo {
        id: snapshot.id.clone(),
        database_path: db_path.display().to_string(),
        endpoint_sample_count: endpoint_samples.len(),
    })
}

pub fn start_collection_run(db_path: &Path, run: &NewCollectionRun) -> Result<(), String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;

    connection
        .execute(
            r#"
            INSERT INTO collection_runs (
              id,
              trigger,
              started_at_ms,
              finished_at_ms,
              success,
              snapshot_id,
              error,
              created_at_ms
            ) VALUES (?1, ?2, ?3, NULL, NULL, NULL, NULL, ?4)
            "#,
            params![&run.id, &run.trigger, run.started_at_ms, run.created_at_ms],
        )
        .map(|_| ())
        .map_err(|error| format!("Failed to insert collection run: {error}"))
}

pub fn finish_collection_run(
    db_path: &Path,
    run_id: &str,
    finish: &CollectionRunFinish,
) -> Result<(), String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;

    let updated = connection
        .execute(
            r#"
            UPDATE collection_runs
            SET
              finished_at_ms = ?1,
              success = ?2,
              snapshot_id = ?3,
              error = ?4
            WHERE id = ?5
            "#,
            params![
                finish.finished_at_ms,
                finish.success,
                &finish.snapshot_id,
                &finish.error,
                run_id
            ],
        )
        .map_err(|error| format!("Failed to finish collection run '{run_id}': {error}"))?;

    if updated == 1 {
        Ok(())
    } else {
        Err(format!("Collection run '{run_id}' was not found."))
    }
}

pub fn mark_unfinished_collection_runs_abandoned(
    db_path: &Path,
    finished_at_ms: i64,
    error: &str,
) -> Result<i64, String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;

    connection
        .execute(
            r#"
            UPDATE collection_runs
            SET
              finished_at_ms = ?1,
              success = 0,
              snapshot_id = NULL,
              error = ?2
            WHERE finished_at_ms IS NULL
            "#,
            params![finished_at_ms, error],
        )
        .map(|count| count as i64)
        .map_err(|error| format!("Failed to mark unfinished collection runs abandoned: {error}"))
}

pub fn replace_snapshot_projection(
    db_path: &Path,
    snapshot_id: &str,
    projection: &NewSnapshotProjection,
) -> Result<(), String> {
    let mut connection = open_database(db_path)?;
    initialize_schema(&connection)?;
    let transaction = connection
        .transaction()
        .map_err(|error| format!("Failed to start reproject transaction: {error}"))?;

    clear_snapshot_projection(&transaction, snapshot_id)?;
    insert_projection(&transaction, projection)?;

    transaction
        .commit()
        .map_err(|error| format!("Failed to commit reproject transaction: {error}"))
}

pub fn prune_old_snapshots(
    db_path: &Path,
    retention_days: u32,
    now_ms: i64,
) -> Result<RetentionPruneResult, String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;
    let retention_days = retention_days.clamp(1, 3650);
    let cutoff_collected_at_ms = now_ms - i64::from(retention_days) * 86_400_000;
    let deleted_snapshots = connection
        .execute(
            "DELETE FROM snapshots WHERE collected_at_ms < ?1",
            params![cutoff_collected_at_ms],
        )
        .map_err(|error| format!("Failed to prune old snapshots: {error}"))?;
    let deleted_collection_runs = connection
        .execute(
            "DELETE FROM collection_runs WHERE started_at_ms < ?1",
            params![cutoff_collected_at_ms],
        )
        .map_err(|error| format!("Failed to prune old collection runs: {error}"))?;

    Ok(RetentionPruneResult {
        retention_days,
        cutoff_collected_at_ms,
        deleted_snapshots: deleted_snapshots as i64,
        deleted_collection_runs: deleted_collection_runs as i64,
    })
}

pub fn list_codex_thread_rollup_cache(
    db_path: &Path,
) -> Result<Vec<CodexThreadRollupCacheEntry>, String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;
    let mut statement = connection
        .prepare(
            r#"
            SELECT
              thread_id,
              rollout_path,
              file_size_bytes,
              modified_at_ms,
              input_tokens,
              cached_input_tokens,
              output_tokens,
              reasoning_output_tokens,
              total_tokens,
              token_event_count,
              parsed_at_ms,
              cache_write_input_tokens
            FROM codex_thread_rollup_cache_v2
            "#,
        )
        .map_err(|error| format!("Failed to prepare Codex thread rollup cache query: {error}"))?;
    let rows = statement
        .query_map([], codex_thread_rollup_cache_from_row)
        .map_err(|error| format!("Failed to query Codex thread rollup cache: {error}"))?;

    collect_rows(rows, "Codex thread rollup cache")
}

pub fn upsert_codex_thread_rollup_cache(
    db_path: &Path,
    entry: &CodexThreadRollupCacheEntry,
) -> Result<(), String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;
    connection
        .execute(
            r#"
            INSERT INTO codex_thread_rollup_cache_v2 (
              thread_id,
              rollout_path,
              file_size_bytes,
              modified_at_ms,
              input_tokens,
              cached_input_tokens,
              output_tokens,
              reasoning_output_tokens,
              total_tokens,
              token_event_count,
              parsed_at_ms,
              cache_write_input_tokens
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            ON CONFLICT(thread_id) DO UPDATE SET
              rollout_path = excluded.rollout_path,
              file_size_bytes = excluded.file_size_bytes,
              modified_at_ms = excluded.modified_at_ms,
              input_tokens = excluded.input_tokens,
              cached_input_tokens = excluded.cached_input_tokens,
              output_tokens = excluded.output_tokens,
              reasoning_output_tokens = excluded.reasoning_output_tokens,
              total_tokens = excluded.total_tokens,
              token_event_count = excluded.token_event_count,
              parsed_at_ms = excluded.parsed_at_ms,
              cache_write_input_tokens = excluded.cache_write_input_tokens
            "#,
            params![
                &entry.thread_id,
                &entry.rollout_path,
                entry.file_size_bytes,
                entry.modified_at_ms,
                entry.input_tokens,
                entry.cached_input_tokens,
                entry.output_tokens,
                entry.reasoning_output_tokens,
                entry.total_tokens,
                entry.token_event_count,
                entry.parsed_at_ms,
                entry.cache_write_input_tokens,
            ],
        )
        .map(|_| ())
        .map_err(|error| {
            format!(
                "Failed to upsert Codex thread rollup cache for '{}': {error}",
                entry.thread_id
            )
        })
}

pub fn daily_usage_history_bounds(db_path: &Path) -> Result<DailyUsageHistoryBounds, String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;

    connection
        .query_row(
            r#"
            SELECT
              COUNT(*),
              MIN(usage_date),
              MAX(usage_date)
            FROM daily_usage_rows
            "#,
            [],
            |row| {
                Ok(DailyUsageHistoryBounds {
                    row_count: row.get(0)?,
                    first_usage_date: row.get(1)?,
                    latest_usage_date: row.get(2)?,
                })
            },
        )
        .map_err(|error| format!("Failed to query daily usage history bounds: {error}"))
}

pub fn list_daily_usage_dates(db_path: &Path) -> Result<Vec<String>, String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;

    let mut statement = connection
        .prepare(
            r#"
            SELECT DISTINCT usage_date
            FROM daily_usage_rows
            ORDER BY usage_date ASC
            "#,
        )
        .map_err(|error| format!("Failed to prepare daily usage date query: {error}"))?;
    let rows = statement
        .query_map([], |row| row.get(0))
        .map_err(|error| format!("Failed to query daily usage dates: {error}"))?;

    collect_rows(rows, "daily usage dates")
}

fn clear_snapshot_projection(
    transaction: &rusqlite::Transaction<'_>,
    snapshot_id: &str,
) -> Result<(), String> {
    for table_name in [
        "usage_windows",
        "daily_usage_rows",
        "daily_client_rows",
        "daily_model_rows",
        "derived_metric_snapshots",
    ] {
        transaction
            .execute(
                &format!("DELETE FROM {table_name} WHERE snapshot_id = ?1"),
                params![snapshot_id],
            )
            .map_err(|error| {
                format!(
                    "Failed to clear table '{table_name}' for snapshot '{snapshot_id}': {error}"
                )
            })?;
    }

    transaction
        .execute(
            r#"
            DELETE FROM parser_warnings
            WHERE endpoint_sample_id IN (
              SELECT id FROM endpoint_samples WHERE snapshot_id = ?1
            )
            "#,
            params![snapshot_id],
        )
        .map_err(|error| {
            format!("Failed to clear parser warnings for snapshot '{snapshot_id}': {error}")
        })?;

    Ok(())
}

fn insert_projection(
    transaction: &rusqlite::Transaction<'_>,
    projection: &NewSnapshotProjection,
) -> Result<(), String> {
    insert_usage_windows(transaction, &projection.usage_windows)?;
    insert_daily_usage_rows(transaction, &projection.daily_usage_rows)?;
    insert_daily_client_rows(transaction, &projection.daily_client_rows)?;
    insert_daily_model_rows(transaction, &projection.daily_model_rows)?;
    insert_parser_warnings(transaction, &projection.parser_warnings)?;
    insert_derived_metric_snapshots(transaction, &projection.derived_metric_snapshots)?;
    Ok(())
}

fn insert_usage_windows(
    transaction: &rusqlite::Transaction<'_>,
    rows: &[NewUsageWindow],
) -> Result<(), String> {
    for row in rows {
        transaction
            .execute(
                r#"
                INSERT OR REPLACE INTO usage_windows (
                  snapshot_id,
                  endpoint_sample_id,
                  window_key,
                  used_percent,
                  limit_window_seconds,
                  reset_at,
                  reset_at_ms,
                  reset_after_seconds,
                  parser_version
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                "#,
                params![
                    &row.snapshot_id,
                    &row.endpoint_sample_id,
                    &row.window_key,
                    row.used_percent,
                    row.limit_window_seconds,
                    row.reset_at,
                    row.reset_at_ms,
                    row.reset_after_seconds,
                    i64::from(row.parser_version)
                ],
            )
            .map_err(|error| {
                format!(
                    "Failed to insert usage window '{}': {error}",
                    row.window_key
                )
            })?;
    }

    Ok(())
}

fn insert_daily_usage_rows(
    transaction: &rusqlite::Transaction<'_>,
    rows: &[NewDailyUsageRow],
) -> Result<(), String> {
    for row in rows {
        transaction
            .execute(
                r#"
                INSERT OR REPLACE INTO daily_usage_rows (
                  snapshot_id,
                  endpoint_sample_id,
                  usage_date,
                  users,
                  threads,
                  turns,
                  credits,
                  uncached_text_input_tokens,
                  cached_text_input_tokens,
                  text_output_tokens,
                  text_total_tokens,
                  parser_version
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                "#,
                params![
                    &row.snapshot_id,
                    &row.endpoint_sample_id,
                    &row.usage_date,
                    row.users,
                    row.threads,
                    row.turns,
                    row.credits,
                    row.uncached_text_input_tokens,
                    row.cached_text_input_tokens,
                    row.text_output_tokens,
                    row.text_total_tokens,
                    i64::from(row.parser_version)
                ],
            )
            .map_err(|error| {
                format!(
                    "Failed to insert daily usage row '{}': {error}",
                    row.usage_date
                )
            })?;
    }

    Ok(())
}

fn insert_daily_client_rows(
    transaction: &rusqlite::Transaction<'_>,
    rows: &[NewDailyClientRow],
) -> Result<(), String> {
    for row in rows {
        transaction
            .execute(
                r#"
                INSERT OR REPLACE INTO daily_client_rows (
                  snapshot_id,
                  endpoint_sample_id,
                  usage_date,
                  client_id,
                  users,
                  threads,
                  turns,
                  credits,
                  uncached_text_input_tokens,
                  cached_text_input_tokens,
                  text_output_tokens,
                  text_total_tokens,
                  parser_version
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                "#,
                params![
                    &row.snapshot_id,
                    &row.endpoint_sample_id,
                    &row.usage_date,
                    &row.client_id,
                    row.users,
                    row.threads,
                    row.turns,
                    row.credits,
                    row.uncached_text_input_tokens,
                    row.cached_text_input_tokens,
                    row.text_output_tokens,
                    row.text_total_tokens,
                    i64::from(row.parser_version)
                ],
            )
            .map_err(|error| {
                format!(
                    "Failed to insert daily client row '{}:{}': {error}",
                    row.usage_date, row.client_id
                )
            })?;
    }

    Ok(())
}

fn insert_daily_model_rows(
    transaction: &rusqlite::Transaction<'_>,
    rows: &[NewDailyModelRow],
) -> Result<(), String> {
    for row in rows {
        transaction
            .execute(
                r#"
                INSERT OR REPLACE INTO daily_model_rows (
                  snapshot_id,
                  endpoint_sample_id,
                  usage_date,
                  model,
                  users,
                  threads,
                  turns,
                  credits,
                  parser_version
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                "#,
                params![
                    &row.snapshot_id,
                    &row.endpoint_sample_id,
                    &row.usage_date,
                    &row.model,
                    row.users,
                    row.threads,
                    row.turns,
                    row.credits,
                    i64::from(row.parser_version)
                ],
            )
            .map_err(|error| {
                format!(
                    "Failed to insert daily model row '{}:{}': {error}",
                    row.usage_date, row.model
                )
            })?;
    }

    Ok(())
}

fn insert_parser_warnings(
    transaction: &rusqlite::Transaction<'_>,
    rows: &[NewParserWarning],
) -> Result<(), String> {
    for row in rows {
        transaction
            .execute(
                r#"
                INSERT INTO parser_warnings (
                  id,
                  endpoint_sample_id,
                  parser_name,
                  parser_version,
                  warning_key,
                  message,
                  json_path,
                  created_at_ms
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                "#,
                params![
                    &row.id,
                    &row.endpoint_sample_id,
                    &row.parser_name,
                    i64::from(row.parser_version),
                    &row.warning_key,
                    &row.message,
                    &row.json_path,
                    row.created_at_ms
                ],
            )
            .map_err(|error| {
                format!(
                    "Failed to insert parser warning '{}': {error}",
                    row.warning_key
                )
            })?;
    }

    Ok(())
}

fn insert_derived_metric_snapshots(
    transaction: &rusqlite::Transaction<'_>,
    rows: &[NewDerivedMetricSnapshot],
) -> Result<(), String> {
    for row in rows {
        transaction
            .execute(
                r#"
                INSERT OR REPLACE INTO derived_metric_snapshots (
                  snapshot_id,
                  metric_key,
                  metric_value_json,
                  formula_name,
                  formula_version,
                  created_at_ms
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                "#,
                params![
                    &row.snapshot_id,
                    &row.metric_key,
                    &row.metric_value_json,
                    &row.formula_name,
                    i64::from(row.formula_version),
                    row.created_at_ms
                ],
            )
            .map_err(|error| {
                format!(
                    "Failed to insert derived metric snapshot '{}': {error}",
                    row.metric_key
                )
            })?;
    }

    Ok(())
}

pub fn list_snapshots(db_path: &Path, limit: u32) -> Result<Vec<SnapshotSummary>, String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;
    let limit = i64::from(limit.clamp(1, 500));
    let mut statement = connection
        .prepare(
            r#"
            SELECT
              s.id,
              s.collected_at_ms,
              s.account_id,
              s.credential_status,
              s.overall_status,
              s.created_at_ms,
              COUNT(e.id) AS endpoint_sample_count
            FROM snapshots s
            LEFT JOIN endpoint_samples e ON e.snapshot_id = s.id
            GROUP BY s.id
            ORDER BY s.collected_at_ms DESC
            LIMIT ?1
            "#,
        )
        .map_err(|error| format!("Failed to prepare snapshot list query: {error}"))?;

    let rows = statement
        .query_map(params![limit], snapshot_summary_from_row)
        .map_err(|error| format!("Failed to query snapshots: {error}"))?;

    collect_rows(rows, "snapshot list")
}

pub fn list_collection_runs(
    db_path: &Path,
    limit: u32,
) -> Result<Vec<CollectionRunRecord>, String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;
    let limit = i64::from(limit.clamp(1, 500));

    let mut statement = connection
        .prepare(
            r#"
            SELECT
              id,
              trigger,
              started_at_ms,
              finished_at_ms,
              success,
              snapshot_id,
              error,
              created_at_ms
            FROM collection_runs
            ORDER BY started_at_ms DESC, created_at_ms DESC
            LIMIT ?1
            "#,
        )
        .map_err(|error| format!("Failed to prepare collection run list query: {error}"))?;

    let rows = statement
        .query_map(params![limit], collection_run_from_row)
        .map_err(|error| format!("Failed to query collection runs: {error}"))?;

    collect_rows(rows, "collection runs")
}

pub fn list_endpoint_samples(
    db_path: &Path,
    limit: u32,
) -> Result<Vec<EndpointSampleRecord>, String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;
    let limit = i64::from(limit.clamp(1, 1_000));

    let mut statement = connection
        .prepare(
            r#"
            SELECT
              id,
              snapshot_id,
              endpoint_key,
              method,
              url,
              status_code,
              duration_ms,
              ok,
              raw_json,
              error,
              parser_name,
              parser_version,
              schema_hash,
              collected_at_ms
            FROM endpoint_samples
            ORDER BY collected_at_ms DESC, endpoint_key ASC
            LIMIT ?1
            "#,
        )
        .map_err(|error| format!("Failed to prepare endpoint sample list query: {error}"))?;

    let rows = statement
        .query_map(params![limit], endpoint_sample_from_row)
        .map_err(|error| format!("Failed to query endpoint sample list: {error}"))?;

    collect_rows(rows, "endpoint sample list")
}

pub fn latest_endpoint_sample_for_url_and_account(
    db_path: &Path,
    endpoint_key: &str,
    url: &str,
    account_id: &str,
) -> Result<Option<EndpointSampleRecord>, String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;

    connection
        .query_row(
            r#"
            SELECT
              e.id,
              e.snapshot_id,
              e.endpoint_key,
              e.method,
              e.url,
              e.status_code,
              e.duration_ms,
              e.ok,
              e.raw_json,
              e.error,
              e.parser_name,
              e.parser_version,
              e.schema_hash,
              e.collected_at_ms
            FROM endpoint_samples e
            JOIN snapshots s ON s.id = e.snapshot_id
            WHERE e.endpoint_key = ?1
              AND e.url = ?2
              AND s.account_id = ?3
              AND e.ok = 1
            ORDER BY e.collected_at_ms DESC, e.id DESC
            LIMIT 1
            "#,
            params![endpoint_key, url, account_id],
            endpoint_sample_from_row,
        )
        .optional()
        .map_err(|error| format!("Failed to query latest endpoint sample: {error}"))
}

pub fn latest_capability_provenance(
    db_path: &Path,
) -> Result<Vec<CapabilityProvenanceRecord>, String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;
    let mut statement = connection
        .prepare(
            r#"
            SELECT
              p.snapshot_id,
              s.collected_at_ms,
              p.capability_key,
              p.provider,
              p.supplemental_providers_json,
              p.transport_source,
              p.fallback_used,
              p.route_status,
              p.adapter_version,
              p.detail,
              p.shadow_summary_json
            FROM snapshot_capability_provenance p
            JOIN snapshots s ON s.id = p.snapshot_id
            ORDER BY s.collected_at_ms DESC, p.snapshot_id DESC, p.capability_key ASC
            "#,
        )
        .map_err(|error| {
            format!("Failed to prepare latest capability provenance query: {error}")
        })?;
    let rows = statement
        .query_map([], capability_provenance_from_row)
        .map_err(|error| format!("Failed to query latest capability provenance: {error}"))?;
    let ordered = collect_rows(rows, "latest capability provenance")?;
    let mut seen = std::collections::BTreeSet::new();

    Ok(ordered
        .into_iter()
        .filter(|record| seen.insert(record.capability_key.clone()))
        .collect())
}

pub fn get_snapshot_detail(
    db_path: &Path,
    snapshot_id: &str,
) -> Result<Option<SnapshotDetail>, String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;

    let snapshot = connection
        .query_row(
            r#"
            SELECT
              s.id,
              s.collected_at_ms,
              s.account_id,
              s.credential_status,
              s.overall_status,
              s.created_at_ms,
              COUNT(e.id) AS endpoint_sample_count
            FROM snapshots s
            LEFT JOIN endpoint_samples e ON e.snapshot_id = s.id
            WHERE s.id = ?1
            GROUP BY s.id
            "#,
            params![snapshot_id],
            snapshot_summary_from_row,
        )
        .optional()
        .map_err(|error| format!("Failed to query snapshot detail: {error}"))?;

    let Some(snapshot) = snapshot else {
        return Ok(None);
    };

    Ok(Some(SnapshotDetail {
        snapshot,
        endpoint_samples: query_endpoint_samples(&connection, snapshot_id)?,
        usage_windows: query_usage_windows(&connection, snapshot_id)?,
        daily_usage_rows: query_daily_usage_rows(&connection, snapshot_id)?,
        daily_client_rows: query_daily_client_rows(&connection, snapshot_id)?,
        daily_model_rows: query_daily_model_rows(&connection, snapshot_id)?,
        parser_warnings: query_parser_warnings(&connection, snapshot_id)?,
        derived_metric_snapshots: query_derived_metric_snapshots(&connection, snapshot_id)?,
        capability_provenance: query_capability_provenance(&connection, snapshot_id)?,
    }))
}

pub fn get_usage_report(db_path: &Path, query: UsageReportQuery) -> Result<UsageReport, String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;
    let range = normalize_report_query(query)?;

    Ok(UsageReport {
        snapshot_stats: query_report_snapshot_stats(&connection)?,
        latest_snapshot: query_latest_snapshot(&connection)?,
        latest_usage_windows: query_report_latest_usage_windows(&connection)?,
        daily_totals: query_report_daily_totals(&connection, &range)?,
        client_totals: query_report_client_totals(&connection, &range)?,
        model_totals: query_report_model_totals(&connection, &range)?,
        daily_client_totals: query_report_daily_client_totals(&connection, &range)?,
        daily_model_totals: query_report_daily_model_totals(&connection, &range)?,
        range,
    })
}

pub fn list_usage_window_history(
    db_path: &Path,
    limit: u32,
    from_collected_at_ms: Option<i64>,
    to_collected_at_ms: Option<i64>,
) -> Result<Vec<ReportUsageWindow>, String> {
    list_usage_window_history_scoped(db_path, limit, from_collected_at_ms, to_collected_at_ms, None)
}

// Period accounting must not infer a reset from snapshots belonging to another account.
pub(crate) fn list_usage_window_history_scoped(
    db_path: &Path,
    limit: u32,
    from_collected_at_ms: Option<i64>,
    to_collected_at_ms: Option<i64>,
    account_id: Option<&str>,
) -> Result<Vec<ReportUsageWindow>, String> {
    let connection = open_database(db_path)?;
    initialize_schema(&connection)?;
    let limit = i64::from(limit.clamp(1, 50_000));
    let (from_collected_at_ms, to_collected_at_ms) =
        normalize_usage_window_history_range(from_collected_at_ms, to_collected_at_ms);
    let mut statement = connection
        .prepare(
            r#"
            WITH recent_windows AS (
              SELECT
                w.snapshot_id,
                s.collected_at_ms AS source_collected_at_ms,
                w.window_key,
                w.used_percent,
                w.limit_window_seconds,
                w.reset_at,
                w.reset_at_ms,
                w.reset_after_seconds,
                w.parser_version
              FROM usage_windows w
              JOIN snapshots s ON s.id = w.snapshot_id
              WHERE (?2 IS NULL OR s.collected_at_ms >= ?2)
                AND (?3 IS NULL OR s.collected_at_ms <= ?3)
                AND (?4 IS NULL OR s.account_id = ?4)
              ORDER BY s.collected_at_ms DESC, w.snapshot_id DESC, w.window_key ASC
              LIMIT ?1
            )
            SELECT
              snapshot_id,
              source_collected_at_ms,
              window_key,
              used_percent,
              limit_window_seconds,
              reset_at,
              reset_at_ms,
              reset_after_seconds,
              parser_version
            FROM recent_windows
            ORDER BY source_collected_at_ms ASC, snapshot_id ASC, window_key ASC
            "#,
        )
        .map_err(|error| format!("Failed to prepare usage window history query: {error}"))?;

    let rows = statement
        .query_map(
            params![limit, from_collected_at_ms, to_collected_at_ms, account_id],
            report_usage_window_from_row,
        )
        .map_err(|error| format!("Failed to query usage window history: {error}"))?;

    collect_rows(rows, "usage window history rows")
}

fn normalize_usage_window_history_range(
    from_collected_at_ms: Option<i64>,
    to_collected_at_ms: Option<i64>,
) -> (Option<i64>, Option<i64>) {
    if let (Some(from), Some(to)) = (from_collected_at_ms, to_collected_at_ms) {
        if from > to {
            return (Some(to), Some(from));
        }
    }

    (from_collected_at_ms, to_collected_at_ms)
}

fn normalize_report_query(query: UsageReportQuery) -> Result<UsageReportRange, String> {
    let mut from_date = normalize_optional_filter(query.from_date)?;
    let mut to_date = normalize_optional_filter(query.to_date)?;
    if let (Some(from), Some(to)) = (&from_date, &to_date) {
        if from > to {
            std::mem::swap(&mut from_date, &mut to_date);
        }
    }

    Ok(UsageReportRange {
        from_date,
        to_date,
        top_n: query.top_n.map(|top_n| top_n.clamp(1, 100)),
    })
}

fn normalize_optional_filter(value: Option<String>) -> Result<Option<String>, String> {
    let Some(value) = value
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
    else {
        return Ok(None);
    };

    validate_report_date_filter(&value)?;
    Ok(Some(value))
}

fn validate_report_date_filter(value: &str) -> Result<(), String> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map(|_| ())
        .map_err(|_| format!("Invalid report date '{value}'. Expected YYYY-MM-DD."))
}

fn query_report_snapshot_stats(connection: &Connection) -> Result<ReportSnapshotStats, String> {
    connection
        .query_row(
            r#"
            SELECT
              COUNT(*) AS total_snapshots,
              COALESCE(SUM(CASE WHEN overall_status = 'success' THEN 1 ELSE 0 END), 0)
                AS success_snapshots,
              COALESCE(SUM(CASE WHEN overall_status = 'partial_failure' THEN 1 ELSE 0 END), 0)
                AS partial_failure_snapshots,
              COALESCE(SUM(CASE WHEN overall_status NOT IN ('success', 'partial_failure') THEN 1 ELSE 0 END), 0)
                AS failed_snapshots,
              MIN(collected_at_ms) AS first_collected_at_ms,
              MAX(collected_at_ms) AS last_collected_at_ms
            FROM snapshots
            "#,
            [],
            |row| {
                Ok(ReportSnapshotStats {
                    total_snapshots: row.get(0)?,
                    success_snapshots: row.get(1)?,
                    partial_failure_snapshots: row.get(2)?,
                    failed_snapshots: row.get(3)?,
                    first_collected_at_ms: row.get(4)?,
                    last_collected_at_ms: row.get(5)?,
                })
            },
        )
        .map_err(|error| format!("Failed to query report snapshot stats: {error}"))
}

fn query_latest_snapshot(connection: &Connection) -> Result<Option<SnapshotSummary>, String> {
    connection
        .query_row(
            r#"
            SELECT
              s.id,
              s.collected_at_ms,
              s.account_id,
              s.credential_status,
              s.overall_status,
              s.created_at_ms,
              COUNT(e.id) AS endpoint_sample_count
            FROM snapshots s
            LEFT JOIN endpoint_samples e ON e.snapshot_id = s.id
            GROUP BY s.id
            ORDER BY s.collected_at_ms DESC, s.id DESC
            LIMIT 1
            "#,
            [],
            snapshot_summary_from_row,
        )
        .optional()
        .map_err(|error| format!("Failed to query latest report snapshot: {error}"))
}

fn query_report_latest_usage_windows(
    connection: &Connection,
) -> Result<Vec<ReportUsageWindow>, String> {
    let mut statement = connection
        .prepare(
            r#"
            WITH latest_window_snapshot AS (
              SELECT s.id, s.collected_at_ms
              FROM snapshots s
              JOIN usage_windows w ON w.snapshot_id = s.id
              GROUP BY s.id
              ORDER BY s.collected_at_ms DESC, s.id DESC
              LIMIT 1
            )
            SELECT
              w.snapshot_id,
              latest_window_snapshot.collected_at_ms,
              w.window_key,
              w.used_percent,
              w.limit_window_seconds,
              w.reset_at,
              w.reset_at_ms,
              w.reset_after_seconds,
              w.parser_version
            FROM usage_windows w
            JOIN latest_window_snapshot ON latest_window_snapshot.id = w.snapshot_id
            ORDER BY w.window_key ASC
            "#,
        )
        .map_err(|error| format!("Failed to prepare latest usage window report query: {error}"))?;

    let rows = statement
        .query_map([], report_usage_window_from_row)
        .map_err(|error| format!("Failed to query latest usage window report rows: {error}"))?;

    collect_rows(rows, "latest usage window report rows")
}

fn query_report_daily_totals(
    connection: &Connection,
    range: &UsageReportRange,
) -> Result<Vec<ReportDailyUsageTotal>, String> {
    let mut statement = connection
        .prepare(
            r#"
            WITH ranked_daily AS (
              SELECT
                d.*,
                s.collected_at_ms AS source_collected_at_ms,
                ROW_NUMBER() OVER (
                  PARTITION BY d.usage_date
                  ORDER BY s.collected_at_ms DESC, d.snapshot_id DESC
                ) AS row_rank
              FROM daily_usage_rows d
              JOIN snapshots s ON s.id = d.snapshot_id
              WHERE (?1 IS NULL OR d.usage_date >= ?1)
                AND (?2 IS NULL OR d.usage_date <= ?2)
            )
            SELECT
              usage_date,
              snapshot_id,
              source_collected_at_ms,
              users,
              threads,
              turns,
              credits,
              uncached_text_input_tokens,
              cached_text_input_tokens,
              text_output_tokens,
              text_total_tokens
            FROM ranked_daily
            WHERE row_rank = 1
            ORDER BY usage_date ASC
            "#,
        )
        .map_err(|error| format!("Failed to prepare daily report query: {error}"))?;

    let rows = statement
        .query_map(
            params![range.from_date.as_deref(), range.to_date.as_deref()],
            report_daily_usage_total_from_row,
        )
        .map_err(|error| format!("Failed to query daily report rows: {error}"))?;

    collect_rows(rows, "daily report rows")
}

fn query_report_client_totals(
    connection: &Connection,
    range: &UsageReportRange,
) -> Result<Vec<ReportClientUsageTotal>, String> {
    let mut statement = connection
        .prepare(
            r#"
            WITH ranked_clients AS (
              SELECT
                c.*,
                s.collected_at_ms AS source_collected_at_ms,
                ROW_NUMBER() OVER (
                  PARTITION BY c.usage_date, c.client_id
                  ORDER BY s.collected_at_ms DESC, c.snapshot_id DESC
                ) AS row_rank
              FROM daily_client_rows c
              JOIN snapshots s ON s.id = c.snapshot_id
              WHERE (?1 IS NULL OR c.usage_date >= ?1)
                AND (?2 IS NULL OR c.usage_date <= ?2)
            ),
            latest_clients AS (
              SELECT * FROM ranked_clients WHERE row_rank = 1
            )
            SELECT
              client_id,
              COUNT(*) AS days,
              MIN(usage_date) AS first_date,
              MAX(usage_date) AS last_date,
              SUM(users) AS users,
              SUM(threads) AS threads,
              SUM(turns) AS turns,
              SUM(credits) AS credits,
              SUM(uncached_text_input_tokens) AS uncached_text_input_tokens,
              SUM(cached_text_input_tokens) AS cached_text_input_tokens,
              SUM(text_output_tokens) AS text_output_tokens,
              SUM(text_total_tokens) AS text_total_tokens
            FROM latest_clients
            GROUP BY client_id
            ORDER BY text_total_tokens DESC, turns DESC, client_id ASC
            LIMIT ?3
            "#,
        )
        .map_err(|error| format!("Failed to prepare client report query: {error}"))?;

    let rows = statement
        .query_map(
            params![
                range.from_date.as_deref(),
                range.to_date.as_deref(),
                report_limit(range.top_n)
            ],
            report_client_usage_total_from_row,
        )
        .map_err(|error| format!("Failed to query client report rows: {error}"))?;

    collect_rows(rows, "client report rows")
}

fn query_report_model_totals(
    connection: &Connection,
    range: &UsageReportRange,
) -> Result<Vec<ReportModelUsageTotal>, String> {
    let mut statement = connection
        .prepare(
            r#"
            WITH ranked_models AS (
              SELECT
                m.*,
                s.collected_at_ms AS source_collected_at_ms,
                ROW_NUMBER() OVER (
                  PARTITION BY m.usage_date, m.model
                  ORDER BY s.collected_at_ms DESC, m.snapshot_id DESC
                ) AS row_rank
              FROM daily_model_rows m
              JOIN snapshots s ON s.id = m.snapshot_id
              WHERE (?1 IS NULL OR m.usage_date >= ?1)
                AND (?2 IS NULL OR m.usage_date <= ?2)
            ),
            latest_models AS (
              SELECT * FROM ranked_models WHERE row_rank = 1
            )
            SELECT
              model,
              COUNT(*) AS days,
              MIN(usage_date) AS first_date,
              MAX(usage_date) AS last_date,
              SUM(users) AS users,
              SUM(threads) AS threads,
              SUM(turns) AS turns,
              SUM(credits) AS credits
            FROM latest_models
            GROUP BY model
            ORDER BY turns DESC, credits DESC, model ASC
            LIMIT ?3
            "#,
        )
        .map_err(|error| format!("Failed to prepare model report query: {error}"))?;

    let rows = statement
        .query_map(
            params![
                range.from_date.as_deref(),
                range.to_date.as_deref(),
                report_limit(range.top_n)
            ],
            report_model_usage_total_from_row,
        )
        .map_err(|error| format!("Failed to query model report rows: {error}"))?;

    collect_rows(rows, "model report rows")
}

fn query_report_daily_client_totals(
    connection: &Connection,
    range: &UsageReportRange,
) -> Result<Vec<ReportDailyClientUsageTotal>, String> {
    let mut statement = connection
        .prepare(
            r#"
            WITH ranked_clients AS (
              SELECT
                c.*,
                s.collected_at_ms AS source_collected_at_ms,
                ROW_NUMBER() OVER (
                  PARTITION BY c.usage_date, c.client_id
                  ORDER BY s.collected_at_ms DESC, c.snapshot_id DESC
                ) AS row_rank
              FROM daily_client_rows c
              JOIN snapshots s ON s.id = c.snapshot_id
              WHERE (?1 IS NULL OR c.usage_date >= ?1)
                AND (?2 IS NULL OR c.usage_date <= ?2)
            )
            SELECT
              usage_date,
              client_id,
              users,
              threads,
              turns,
              credits,
              uncached_text_input_tokens,
              cached_text_input_tokens,
              text_output_tokens,
              text_total_tokens
            FROM ranked_clients
            WHERE row_rank = 1
            ORDER BY usage_date ASC, text_total_tokens DESC, turns DESC, client_id ASC
            "#,
        )
        .map_err(|error| format!("Failed to prepare daily client report query: {error}"))?;

    let rows = statement
        .query_map(
            params![range.from_date.as_deref(), range.to_date.as_deref()],
            report_daily_client_usage_total_from_row,
        )
        .map_err(|error| format!("Failed to query daily client report rows: {error}"))?;

    collect_rows(rows, "daily client report rows")
}

fn query_report_daily_model_totals(
    connection: &Connection,
    range: &UsageReportRange,
) -> Result<Vec<ReportDailyModelUsageTotal>, String> {
    let mut statement = connection
        .prepare(
            r#"
            WITH ranked_models AS (
              SELECT
                m.*,
                s.collected_at_ms AS source_collected_at_ms,
                ROW_NUMBER() OVER (
                  PARTITION BY m.usage_date, m.model
                  ORDER BY s.collected_at_ms DESC, m.snapshot_id DESC
                ) AS row_rank
              FROM daily_model_rows m
              JOIN snapshots s ON s.id = m.snapshot_id
              WHERE (?1 IS NULL OR m.usage_date >= ?1)
                AND (?2 IS NULL OR m.usage_date <= ?2)
            )
            SELECT
              usage_date,
              model,
              users,
              threads,
              turns,
              credits
            FROM ranked_models
            WHERE row_rank = 1
            ORDER BY usage_date ASC, turns DESC, credits DESC, model ASC
            "#,
        )
        .map_err(|error| format!("Failed to prepare daily model report query: {error}"))?;

    let rows = statement
        .query_map(
            params![range.from_date.as_deref(), range.to_date.as_deref()],
            report_daily_model_usage_total_from_row,
        )
        .map_err(|error| format!("Failed to query daily model report rows: {error}"))?;

    collect_rows(rows, "daily model report rows")
}

fn report_limit(top_n: Option<u32>) -> i64 {
    top_n.map(i64::from).unwrap_or(-1)
}

fn query_endpoint_samples(
    connection: &Connection,
    snapshot_id: &str,
) -> Result<Vec<EndpointSampleRecord>, String> {
    let mut statement = connection
        .prepare(
            r#"
            SELECT
              id,
              snapshot_id,
              endpoint_key,
              method,
              url,
              status_code,
              duration_ms,
              ok,
              raw_json,
              error,
              parser_name,
              parser_version,
              schema_hash,
              collected_at_ms
            FROM endpoint_samples
            WHERE snapshot_id = ?1
            ORDER BY endpoint_key ASC
            "#,
        )
        .map_err(|error| format!("Failed to prepare endpoint sample query: {error}"))?;

    let rows = statement
        .query_map(params![snapshot_id], endpoint_sample_from_row)
        .map_err(|error| format!("Failed to query endpoint samples: {error}"))?;

    collect_rows(rows, "endpoint samples")
}

fn query_capability_provenance(
    connection: &Connection,
    snapshot_id: &str,
) -> Result<Vec<CapabilityProvenanceRecord>, String> {
    let mut statement = connection
        .prepare(
            r#"
            SELECT
              p.snapshot_id,
              s.collected_at_ms,
              p.capability_key,
              p.provider,
              p.supplemental_providers_json,
              p.transport_source,
              p.fallback_used,
              p.route_status,
              p.adapter_version,
              p.detail,
              p.shadow_summary_json
            FROM snapshot_capability_provenance p
            JOIN snapshots s ON s.id = p.snapshot_id
            WHERE p.snapshot_id = ?1
            ORDER BY p.capability_key ASC
            "#,
        )
        .map_err(|error| format!("Failed to prepare capability provenance query: {error}"))?;
    let rows = statement
        .query_map(params![snapshot_id], capability_provenance_from_row)
        .map_err(|error| format!("Failed to query capability provenance: {error}"))?;

    collect_rows(rows, "capability provenance")
}

fn query_usage_windows(
    connection: &Connection,
    snapshot_id: &str,
) -> Result<Vec<UsageWindowRecord>, String> {
    let mut statement = connection
        .prepare(
            r#"
            SELECT
              w.snapshot_id,
              w.endpoint_sample_id,
              e.endpoint_key,
              w.window_key,
              w.used_percent,
              w.limit_window_seconds,
              w.reset_at,
              w.reset_at_ms,
              w.reset_after_seconds,
              w.parser_version
            FROM usage_windows w
            JOIN endpoint_samples e ON e.id = w.endpoint_sample_id
            WHERE w.snapshot_id = ?1
            ORDER BY w.window_key ASC
            "#,
        )
        .map_err(|error| format!("Failed to prepare usage window query: {error}"))?;

    let rows = statement
        .query_map(params![snapshot_id], usage_window_from_row)
        .map_err(|error| format!("Failed to query usage windows: {error}"))?;

    collect_rows(rows, "usage windows")
}

fn query_daily_usage_rows(
    connection: &Connection,
    snapshot_id: &str,
) -> Result<Vec<DailyUsageRowRecord>, String> {
    let mut statement = connection
        .prepare(
            r#"
            SELECT
              d.snapshot_id,
              d.endpoint_sample_id,
              e.endpoint_key,
              d.usage_date,
              d.users,
              d.threads,
              d.turns,
              d.credits,
              d.uncached_text_input_tokens,
              d.cached_text_input_tokens,
              d.text_output_tokens,
              d.text_total_tokens,
              d.parser_version
            FROM daily_usage_rows d
            JOIN endpoint_samples e ON e.id = d.endpoint_sample_id
            WHERE d.snapshot_id = ?1
            ORDER BY d.usage_date ASC
            "#,
        )
        .map_err(|error| format!("Failed to prepare daily usage row query: {error}"))?;

    let rows = statement
        .query_map(params![snapshot_id], daily_usage_row_from_row)
        .map_err(|error| format!("Failed to query daily usage rows: {error}"))?;

    collect_rows(rows, "daily usage rows")
}

fn query_daily_client_rows(
    connection: &Connection,
    snapshot_id: &str,
) -> Result<Vec<DailyClientRowRecord>, String> {
    let mut statement = connection
        .prepare(
            r#"
            SELECT
              d.snapshot_id,
              d.endpoint_sample_id,
              e.endpoint_key,
              d.usage_date,
              d.client_id,
              d.users,
              d.threads,
              d.turns,
              d.credits,
              d.uncached_text_input_tokens,
              d.cached_text_input_tokens,
              d.text_output_tokens,
              d.text_total_tokens,
              d.parser_version
            FROM daily_client_rows d
            JOIN endpoint_samples e ON e.id = d.endpoint_sample_id
            WHERE d.snapshot_id = ?1
            ORDER BY d.usage_date ASC, d.client_id ASC
            "#,
        )
        .map_err(|error| format!("Failed to prepare daily client row query: {error}"))?;

    let rows = statement
        .query_map(params![snapshot_id], daily_client_row_from_row)
        .map_err(|error| format!("Failed to query daily client rows: {error}"))?;

    collect_rows(rows, "daily client rows")
}

fn query_daily_model_rows(
    connection: &Connection,
    snapshot_id: &str,
) -> Result<Vec<DailyModelRowRecord>, String> {
    let mut statement = connection
        .prepare(
            r#"
            SELECT
              d.snapshot_id,
              d.endpoint_sample_id,
              e.endpoint_key,
              d.usage_date,
              d.model,
              d.users,
              d.threads,
              d.turns,
              d.credits,
              d.parser_version
            FROM daily_model_rows d
            JOIN endpoint_samples e ON e.id = d.endpoint_sample_id
            WHERE d.snapshot_id = ?1
            ORDER BY d.usage_date ASC, d.turns DESC, d.model ASC
            "#,
        )
        .map_err(|error| format!("Failed to prepare daily model row query: {error}"))?;

    let rows = statement
        .query_map(params![snapshot_id], daily_model_row_from_row)
        .map_err(|error| format!("Failed to query daily model rows: {error}"))?;

    collect_rows(rows, "daily model rows")
}

fn query_parser_warnings(
    connection: &Connection,
    snapshot_id: &str,
) -> Result<Vec<ParserWarningRecord>, String> {
    let mut statement = connection
        .prepare(
            r#"
            SELECT
              w.id,
              w.endpoint_sample_id,
              e.endpoint_key,
              w.parser_name,
              w.parser_version,
              w.warning_key,
              w.message,
              w.json_path,
              w.created_at_ms
            FROM parser_warnings w
            JOIN endpoint_samples e ON e.id = w.endpoint_sample_id
            WHERE e.snapshot_id = ?1
            ORDER BY e.endpoint_key ASC, w.id ASC
            "#,
        )
        .map_err(|error| format!("Failed to prepare parser warning query: {error}"))?;

    let rows = statement
        .query_map(params![snapshot_id], parser_warning_from_row)
        .map_err(|error| format!("Failed to query parser warnings: {error}"))?;

    collect_rows(rows, "parser warnings")
}

fn query_derived_metric_snapshots(
    connection: &Connection,
    snapshot_id: &str,
) -> Result<Vec<DerivedMetricSnapshotRecord>, String> {
    let mut statement = connection
        .prepare(
            r#"
            SELECT
              snapshot_id,
              metric_key,
              metric_value_json,
              formula_name,
              formula_version,
              created_at_ms
            FROM derived_metric_snapshots
            WHERE snapshot_id = ?1
            ORDER BY metric_key ASC, formula_name ASC, formula_version ASC
            "#,
        )
        .map_err(|error| format!("Failed to prepare derived metric snapshot query: {error}"))?;

    let rows = statement
        .query_map(params![snapshot_id], derived_metric_snapshot_from_row)
        .map_err(|error| format!("Failed to query derived metric snapshots: {error}"))?;

    collect_rows(rows, "derived metric snapshots")
}

pub(crate) fn open_database(db_path: &Path) -> Result<Connection, String> {
    if let Some(parent) = db_path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            format!(
                "Failed to create database directory '{}': {error}",
                parent.display()
            )
        })?;
    }

    let connection = Connection::open(db_path)
        .map_err(|error| format!("Failed to open database '{}': {error}", db_path.display()))?;
    connection
        .busy_timeout(Duration::from_millis(SQLITE_BUSY_TIMEOUT_MS))
        .map_err(|error| {
            format!(
                "Failed to configure SQLite busy timeout for '{}': {error}",
                db_path.display()
            )
        })?;
    Ok(connection)
}

fn initialize_schema(connection: &Connection) -> Result<(), String> {
    migrations::migrate(connection)
}

fn count_table_rows(connection: &Connection, table_name: &str) -> Result<i64, String> {
    connection
        .query_row(&format!("SELECT COUNT(*) FROM {table_name}"), [], |row| {
            row.get::<_, i64>(0)
        })
        .map_err(|error| format!("Failed to count rows in '{table_name}': {error}"))
}

fn subscription_period_from_row(row: &Row<'_>) -> rusqlite::Result<SubscriptionPeriodRecord> {
    Ok(SubscriptionPeriodRecord {
        id: row.get(0)?,
        chatgpt_plan: row.get(1)?,
        billing_period: row.get(2)?,
        renewal_status: row.get(3)?,
        source: row.get(4)?,
        api_period_start_at_ms: row.get(5)?,
        api_period_end_at_ms: row.get(6)?,
        effective_period_start_at_ms: row.get(7)?,
        effective_period_end_at_ms: row.get(8)?,
        first_observed_at_ms: row.get(9)?,
        last_observed_at_ms: row.get(10)?,
        last_available_at_ms: row.get(11)?,
        calibration_status: row.get(12)?,
        created_at_ms: row.get(13)?,
        updated_at_ms: row.get(14)?,
    })
}

fn snapshot_summary_from_row(row: &Row<'_>) -> rusqlite::Result<SnapshotSummary> {
    Ok(SnapshotSummary {
        id: row.get(0)?,
        collected_at_ms: row.get(1)?,
        account_id: row.get(2)?,
        credential_status: row.get(3)?,
        overall_status: row.get(4)?,
        created_at_ms: row.get(5)?,
        endpoint_sample_count: row.get(6)?,
    })
}

fn collection_run_from_row(row: &Row<'_>) -> rusqlite::Result<CollectionRunRecord> {
    Ok(CollectionRunRecord {
        id: row.get(0)?,
        trigger: row.get(1)?,
        started_at_ms: row.get(2)?,
        finished_at_ms: row.get(3)?,
        success: row.get(4)?,
        snapshot_id: row.get(5)?,
        error: row.get(6)?,
        created_at_ms: row.get(7)?,
    })
}

fn endpoint_sample_from_row(row: &Row<'_>) -> rusqlite::Result<EndpointSampleRecord> {
    let status_code: Option<i64> = row.get(5)?;

    Ok(EndpointSampleRecord {
        id: row.get(0)?,
        snapshot_id: row.get(1)?,
        endpoint_key: row.get(2)?,
        method: row.get(3)?,
        url: row.get(4)?,
        status_code: status_code.map(|value| value as u16),
        duration_ms: row.get(6)?,
        ok: row.get(7)?,
        raw_json: row.get(8)?,
        error: row.get(9)?,
        parser_name: row.get(10)?,
        parser_version: parser_version_from_row(row, 11)?,
        schema_hash: row.get(12)?,
        collected_at_ms: row.get(13)?,
    })
}

fn capability_provenance_from_row(row: &Row<'_>) -> rusqlite::Result<CapabilityProvenanceRecord> {
    Ok(CapabilityProvenanceRecord {
        snapshot_id: row.get(0)?,
        collected_at_ms: row.get(1)?,
        capability_key: row.get(2)?,
        provider: row.get(3)?,
        supplemental_providers_json: row.get(4)?,
        transport_source: row.get(5)?,
        fallback_used: row.get(6)?,
        route_status: row.get(7)?,
        adapter_version: row.get(8)?,
        detail: row.get(9)?,
        shadow_summary_json: row.get(10)?,
    })
}

fn usage_window_from_row(row: &Row<'_>) -> rusqlite::Result<UsageWindowRecord> {
    Ok(UsageWindowRecord {
        snapshot_id: row.get(0)?,
        endpoint_sample_id: row.get(1)?,
        endpoint_key: row.get(2)?,
        window_key: row.get(3)?,
        used_percent: row.get(4)?,
        limit_window_seconds: row.get(5)?,
        reset_at: row.get(6)?,
        reset_at_ms: row.get(7)?,
        reset_after_seconds: row.get(8)?,
        parser_version: parser_version_from_row(row, 9)?,
    })
}

fn daily_usage_row_from_row(row: &Row<'_>) -> rusqlite::Result<DailyUsageRowRecord> {
    Ok(DailyUsageRowRecord {
        snapshot_id: row.get(0)?,
        endpoint_sample_id: row.get(1)?,
        endpoint_key: row.get(2)?,
        usage_date: row.get(3)?,
        users: row.get(4)?,
        threads: row.get(5)?,
        turns: row.get(6)?,
        credits: row.get(7)?,
        uncached_text_input_tokens: row.get(8)?,
        cached_text_input_tokens: row.get(9)?,
        text_output_tokens: row.get(10)?,
        text_total_tokens: row.get(11)?,
        parser_version: parser_version_from_row(row, 12)?,
    })
}

fn daily_client_row_from_row(row: &Row<'_>) -> rusqlite::Result<DailyClientRowRecord> {
    Ok(DailyClientRowRecord {
        snapshot_id: row.get(0)?,
        endpoint_sample_id: row.get(1)?,
        endpoint_key: row.get(2)?,
        usage_date: row.get(3)?,
        client_id: row.get(4)?,
        users: row.get(5)?,
        threads: row.get(6)?,
        turns: row.get(7)?,
        credits: row.get(8)?,
        uncached_text_input_tokens: row.get(9)?,
        cached_text_input_tokens: row.get(10)?,
        text_output_tokens: row.get(11)?,
        text_total_tokens: row.get(12)?,
        parser_version: parser_version_from_row(row, 13)?,
    })
}

fn daily_model_row_from_row(row: &Row<'_>) -> rusqlite::Result<DailyModelRowRecord> {
    Ok(DailyModelRowRecord {
        snapshot_id: row.get(0)?,
        endpoint_sample_id: row.get(1)?,
        endpoint_key: row.get(2)?,
        usage_date: row.get(3)?,
        model: row.get(4)?,
        users: row.get(5)?,
        threads: row.get(6)?,
        turns: row.get(7)?,
        credits: row.get(8)?,
        parser_version: parser_version_from_row(row, 9)?,
    })
}

fn parser_warning_from_row(row: &Row<'_>) -> rusqlite::Result<ParserWarningRecord> {
    Ok(ParserWarningRecord {
        id: row.get(0)?,
        endpoint_sample_id: row.get(1)?,
        endpoint_key: row.get(2)?,
        parser_name: row.get(3)?,
        parser_version: parser_version_from_row(row, 4)?,
        warning_key: row.get(5)?,
        message: row.get(6)?,
        json_path: row.get(7)?,
        created_at_ms: row.get(8)?,
    })
}

fn derived_metric_snapshot_from_row(
    row: &Row<'_>,
) -> rusqlite::Result<DerivedMetricSnapshotRecord> {
    Ok(DerivedMetricSnapshotRecord {
        snapshot_id: row.get(0)?,
        metric_key: row.get(1)?,
        metric_value_json: row.get(2)?,
        formula_name: row.get(3)?,
        formula_version: parser_version_from_row(row, 4)?,
        created_at_ms: row.get(5)?,
    })
}

fn codex_thread_rollup_cache_from_row(
    row: &Row<'_>,
) -> rusqlite::Result<CodexThreadRollupCacheEntry> {
    Ok(CodexThreadRollupCacheEntry {
        thread_id: row.get(0)?,
        rollout_path: row.get(1)?,
        file_size_bytes: row.get(2)?,
        modified_at_ms: row.get(3)?,
        input_tokens: row.get(4)?,
        cached_input_tokens: row.get(5)?,
        output_tokens: row.get(6)?,
        reasoning_output_tokens: row.get(7)?,
        total_tokens: row.get(8)?,
        token_event_count: row.get(9)?,
        parsed_at_ms: row.get(10)?,
        cache_write_input_tokens: row.get(11)?,
    })
}

fn report_usage_window_from_row(row: &Row<'_>) -> rusqlite::Result<ReportUsageWindow> {
    Ok(ReportUsageWindow {
        source_snapshot_id: row.get(0)?,
        source_collected_at_ms: row.get(1)?,
        window_key: row.get(2)?,
        used_percent: row.get(3)?,
        limit_window_seconds: row.get(4)?,
        reset_at: row.get(5)?,
        reset_at_ms: row.get(6)?,
        reset_after_seconds: row.get(7)?,
        parser_version: parser_version_from_row(row, 8)?,
    })
}

fn report_daily_usage_total_from_row(row: &Row<'_>) -> rusqlite::Result<ReportDailyUsageTotal> {
    Ok(ReportDailyUsageTotal {
        usage_date: row.get(0)?,
        source_snapshot_id: row.get(1)?,
        source_collected_at_ms: row.get(2)?,
        users: row.get(3)?,
        threads: row.get(4)?,
        turns: row.get(5)?,
        credits: row.get(6)?,
        uncached_text_input_tokens: row.get(7)?,
        cached_text_input_tokens: row.get(8)?,
        text_output_tokens: row.get(9)?,
        text_total_tokens: row.get(10)?,
    })
}

fn report_client_usage_total_from_row(row: &Row<'_>) -> rusqlite::Result<ReportClientUsageTotal> {
    Ok(ReportClientUsageTotal {
        client_id: row.get(0)?,
        days: row.get(1)?,
        first_date: row.get(2)?,
        last_date: row.get(3)?,
        users: row.get(4)?,
        threads: row.get(5)?,
        turns: row.get(6)?,
        credits: row.get(7)?,
        uncached_text_input_tokens: row.get(8)?,
        cached_text_input_tokens: row.get(9)?,
        text_output_tokens: row.get(10)?,
        text_total_tokens: row.get(11)?,
    })
}

fn report_model_usage_total_from_row(row: &Row<'_>) -> rusqlite::Result<ReportModelUsageTotal> {
    Ok(ReportModelUsageTotal {
        model: row.get(0)?,
        days: row.get(1)?,
        first_date: row.get(2)?,
        last_date: row.get(3)?,
        users: row.get(4)?,
        threads: row.get(5)?,
        turns: row.get(6)?,
        credits: row.get(7)?,
    })
}

fn report_daily_client_usage_total_from_row(
    row: &Row<'_>,
) -> rusqlite::Result<ReportDailyClientUsageTotal> {
    Ok(ReportDailyClientUsageTotal {
        usage_date: row.get(0)?,
        client_id: row.get(1)?,
        users: row.get(2)?,
        threads: row.get(3)?,
        turns: row.get(4)?,
        credits: row.get(5)?,
        uncached_text_input_tokens: row.get(6)?,
        cached_text_input_tokens: row.get(7)?,
        text_output_tokens: row.get(8)?,
        text_total_tokens: row.get(9)?,
    })
}

fn report_daily_model_usage_total_from_row(
    row: &Row<'_>,
) -> rusqlite::Result<ReportDailyModelUsageTotal> {
    Ok(ReportDailyModelUsageTotal {
        usage_date: row.get(0)?,
        model: row.get(1)?,
        users: row.get(2)?,
        threads: row.get(3)?,
        turns: row.get(4)?,
        credits: row.get(5)?,
    })
}

fn parser_version_from_row(row: &Row<'_>, index: usize) -> rusqlite::Result<u16> {
    let value: i64 = row.get(index)?;
    Ok(value as u16)
}

fn collect_rows<T>(
    rows: rusqlite::MappedRows<'_, impl FnMut(&Row<'_>) -> rusqlite::Result<T>>,
    context: &str,
) -> Result<Vec<T>, String> {
    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| format!("Failed to collect {context}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        env,
        path::{Path, PathBuf},
    };

    #[test]
    fn foundation_status_tracks_raw_response_storage_tables() {
        let status = foundation_status();

        assert_eq!(status.schema_version, 8);
        assert_eq!(status.raw_response_format_version, 1);
        assert!(status.planned_tables.contains(&"snapshots"));
        assert!(status.planned_tables.contains(&"endpoint_samples"));
        assert!(status.planned_tables.contains(&"collection_runs"));
        assert!(status.planned_tables.contains(&"parser_warnings"));
        assert!(status.planned_tables.contains(&"codex_thread_rollup_cache"));
        assert!(status.planned_tables.contains(&"codex_usage_ledger_cache"));
        assert!(status.planned_tables.contains(&"codex_thread_rollup_cache_v2"));
        assert!(status.planned_tables.contains(&"subscription_periods"));
        assert!(status
            .planned_tables
            .contains(&"snapshot_capability_provenance"));
    }

    #[test]
    fn subscription_periods_extend_then_recalibrate_continuous_renewal() {
        let db_path = temp_database_path("subscription-period-continuous-test.sqlite3");
        let _ = fs::remove_file(&db_path);

        upsert_subscription_period(&db_path, &subscription_period_fixture(1_000, 2_000, 1_500))
            .expect("first subscription period");
        let extended = record_subscription_availability(&db_path, 2_500)
            .expect("record grace availability")
            .expect("current period");
        assert_eq!(extended.effective_period_end_at_ms, 2_501);
        assert_eq!(extended.calibration_status, "pending");

        let renewed =
            upsert_subscription_period(&db_path, &subscription_period_fixture(2_000, 3_000, 2_600))
                .expect("renewed subscription period");
        assert_eq!(renewed.effective_period_start_at_ms, 2_000);
        assert_eq!(renewed.effective_period_end_at_ms, 3_000);

        let connection = open_database(&db_path).expect("open subscription database");
        let previous = query_subscription_period_by_end(&connection, 2_000)
            .expect("read previous period")
            .expect("previous period");
        assert_eq!(previous.effective_period_end_at_ms, 2_000);
        assert_eq!(previous.calibration_status, "confirmed");
        assert_eq!(count_table_rows(&connection, "subscription_periods"), Ok(2));

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn subscription_periods_assign_gap_to_previous_period() {
        let db_path = temp_database_path("subscription-period-gap-test.sqlite3");
        let _ = fs::remove_file(&db_path);

        upsert_subscription_period(&db_path, &subscription_period_fixture(1_000, 2_000, 1_500))
            .expect("first subscription period");
        record_subscription_availability(&db_path, 2_300).expect("record grace availability");
        let next =
            upsert_subscription_period(&db_path, &subscription_period_fixture(2_800, 3_800, 3_000))
                .expect("next subscription period");

        let connection = open_database(&db_path).expect("open subscription database");
        let previous = query_subscription_period_by_end(&connection, 2_000)
            .expect("read previous period")
            .expect("previous period");
        assert_eq!(previous.effective_period_end_at_ms, 2_800);
        assert_eq!(next.effective_period_start_at_ms, 2_800);

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn opens_database_with_busy_timeout() {
        let db_path = temp_database_path("busy-timeout-test.sqlite3");
        let _ = fs::remove_file(&db_path);

        let connection = open_database(&db_path).expect("open database");
        let timeout_ms = connection
            .query_row("PRAGMA busy_timeout", [], |row| row.get::<_, i64>(0))
            .expect("busy timeout");

        assert_eq!(timeout_ms, SQLITE_BUSY_TIMEOUT_MS as i64);

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn maintenance_status_reports_counts_sizes_and_latest_times() {
        let db_path = temp_database_path("maintenance-status-test.sqlite3");
        let _ = fs::remove_file(&db_path);
        let now_ms = 1_800_000_000_000;
        let raw_json = r#"{"ok":true}"#;
        let snapshot = NewSnapshot {
            id: "snapshot-maintenance".to_string(),
            collected_at_ms: now_ms,
            account_id: Some("acct_maintenance".to_string()),
            credential_status: "valid".to_string(),
            overall_status: "success".to_string(),
            created_at_ms: now_ms,
        };
        let samples = vec![NewEndpointSample {
            id: "sample-maintenance".to_string(),
            snapshot_id: snapshot.id.clone(),
            endpoint_key: "wham_usage".to_string(),
            method: "GET".to_string(),
            url: "https://example.test/usage".to_string(),
            status_code: Some(200),
            duration_ms: 12,
            ok: true,
            raw_json: Some(raw_json.to_string()),
            error: None,
            parser_name: "wham_usage".to_string(),
            parser_version: 1,
            schema_hash: None,
            collected_at_ms: now_ms,
        }];
        write_snapshot(
            &db_path,
            &snapshot,
            &samples,
            &NewSnapshotProjection::default(),
        )
        .expect("write snapshot");
        start_collection_run(
            &db_path,
            &NewCollectionRun {
                id: "run-maintenance".to_string(),
                trigger: "manual".to_string(),
                started_at_ms: now_ms,
                created_at_ms: now_ms,
            },
        )
        .expect("start run");
        finish_collection_run(
            &db_path,
            "run-maintenance",
            &CollectionRunFinish {
                finished_at_ms: now_ms + 250,
                success: true,
                snapshot_id: Some(snapshot.id.clone()),
                error: None,
            },
        )
        .expect("finish run");

        let status = maintenance_status(&db_path).expect("maintenance status");

        assert!(status.existed_before_open);
        assert!(status.file_size_bytes > 0);
        assert_eq!(status.schema_version, STORAGE_SCHEMA_VERSION);
        assert_eq!(status.latest_schema_version, STORAGE_SCHEMA_VERSION);
        assert_eq!(status.raw_response_count, 1);
        assert_eq!(status.raw_response_chars, raw_json.len() as i64);
        assert_eq!(status.latest_snapshot_collected_at_ms, Some(now_ms));
        assert_eq!(status.latest_collection_run_started_at_ms, Some(now_ms));
        assert_eq!(status.table_counts.len(), PLANNED_TABLES.len());
        assert_eq!(row_count_for(&status, "snapshots"), 1);
        assert_eq!(row_count_for(&status, "endpoint_samples"), 1);
        assert_eq!(row_count_for(&status, "collection_runs"), 1);

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn upserts_and_lists_codex_thread_rollup_cache() {
        let db_path = temp_database_path("codex-thread-rollup-cache-test.sqlite3");
        let _ = fs::remove_file(&db_path);
        let first = CodexThreadRollupCacheEntry {
            thread_id: "thread-cache".to_string(),
            rollout_path: "C:/codex/rollout.jsonl".to_string(),
            file_size_bytes: 100,
            modified_at_ms: 1_800_000_000_000,
            input_tokens: 10,
            cached_input_tokens: 4,
            cache_write_input_tokens: 2,
            output_tokens: 3,
            reasoning_output_tokens: 1,
            total_tokens: 13,
            token_event_count: 2,
            parsed_at_ms: 1_800_000_000_100,
        };
        let second = CodexThreadRollupCacheEntry {
            total_tokens: 21,
            output_tokens: 11,
            token_event_count: 3,
            parsed_at_ms: 1_800_000_000_200,
            ..first.clone()
        };

        upsert_codex_thread_rollup_cache(&db_path, &first).expect("insert cache");
        upsert_codex_thread_rollup_cache(&db_path, &second).expect("update cache");

        let entries = list_codex_thread_rollup_cache(&db_path).expect("list cache");
        assert_eq!(entries, vec![second]);

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn writes_finishes_and_lists_collection_runs() {
        let db_path = temp_database_path("collection-runs-test.sqlite3");
        let _ = fs::remove_file(&db_path);
        let run = NewCollectionRun {
            id: "run-test".to_string(),
            trigger: "manual".to_string(),
            started_at_ms: 1_800_000_000_000,
            created_at_ms: 1_800_000_000_001,
        };

        start_collection_run(&db_path, &run).expect("start run");
        finish_collection_run(
            &db_path,
            "run-test",
            &CollectionRunFinish {
                finished_at_ms: 1_800_000_000_500,
                success: false,
                snapshot_id: None,
                error: Some("network unavailable".to_string()),
            },
        )
        .expect("finish run");

        let runs = list_collection_runs(&db_path, 10).expect("list runs");

        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].id, "run-test");
        assert_eq!(runs[0].trigger, "manual");
        assert_eq!(runs[0].finished_at_ms, Some(1_800_000_000_500));
        assert_eq!(runs[0].success, Some(false));
        assert_eq!(runs[0].error.as_deref(), Some("network unavailable"));

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn marks_unfinished_collection_runs_abandoned() {
        let db_path = temp_database_path("collection-runs-abandoned-test.sqlite3");
        let _ = fs::remove_file(&db_path);
        start_collection_run(
            &db_path,
            &NewCollectionRun {
                id: "run-unfinished".to_string(),
                trigger: "scheduled".to_string(),
                started_at_ms: 1_800_000_000_000,
                created_at_ms: 1_800_000_000_001,
            },
        )
        .expect("start unfinished run");
        start_collection_run(
            &db_path,
            &NewCollectionRun {
                id: "run-finished".to_string(),
                trigger: "manual".to_string(),
                started_at_ms: 1_800_000_000_100,
                created_at_ms: 1_800_000_000_101,
            },
        )
        .expect("start finished run");
        finish_collection_run(
            &db_path,
            "run-finished",
            &CollectionRunFinish {
                finished_at_ms: 1_800_000_000_500,
                success: true,
                snapshot_id: None,
                error: None,
            },
        )
        .expect("finish run");

        let recovered = mark_unfinished_collection_runs_abandoned(
            &db_path,
            1_800_000_000_900,
            "previous app session ended before this collection finished",
        )
        .expect("mark abandoned");
        let runs = list_collection_runs(&db_path, 10).expect("list runs");
        let unfinished = runs
            .iter()
            .find(|run| run.id == "run-unfinished")
            .expect("unfinished run");
        let finished = runs
            .iter()
            .find(|run| run.id == "run-finished")
            .expect("finished run");

        assert_eq!(recovered, 1);
        assert_eq!(unfinished.finished_at_ms, Some(1_800_000_000_900));
        assert_eq!(unfinished.success, Some(false));
        assert_eq!(
            unfinished.error.as_deref(),
            Some("previous app session ended before this collection finished")
        );
        assert_eq!(finished.finished_at_ms, Some(1_800_000_000_500));
        assert_eq!(finished.success, Some(true));
        assert!(finished.error.is_none());

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn writes_and_reads_raw_snapshot_samples() {
        let connection = Connection::open_in_memory().expect("in-memory database");
        initialize_schema(&connection).expect("schema");
        let db_path = temp_database_path("snapshot-store-test.sqlite3");
        let _ = fs::remove_file(&db_path);

        let snapshot = NewSnapshot {
            id: "snapshot-test".to_string(),
            collected_at_ms: 1_800_000_000_000,
            account_id: Some("acct_123".to_string()),
            credential_status: "valid".to_string(),
            overall_status: "success".to_string(),
            created_at_ms: 1_800_000_000_001,
        };
        let samples = vec![NewEndpointSample {
            id: "sample-test".to_string(),
            snapshot_id: snapshot.id.clone(),
            endpoint_key: "wham_usage".to_string(),
            method: "GET".to_string(),
            url: "https://example.test/usage".to_string(),
            status_code: Some(200),
            duration_ms: 123,
            ok: true,
            raw_json: Some(r#"{"ok":true}"#.to_string()),
            error: None,
            parser_name: "wham_usage".to_string(),
            parser_version: 1,
            schema_hash: None,
            collected_at_ms: snapshot.collected_at_ms,
        }];

        let projection = NewSnapshotProjection {
            usage_windows: vec![NewUsageWindow {
                snapshot_id: snapshot.id.clone(),
                endpoint_sample_id: "sample-test".to_string(),
                window_key: "primary".to_string(),
                used_percent: Some(25.0),
                limit_window_seconds: Some(18_000),
                reset_at: Some(1_800_000_000),
                reset_at_ms: Some(1_800_000_000_000),
                reset_after_seconds: Some(60),
                parser_version: 1,
            }],
            daily_usage_rows: vec![NewDailyUsageRow {
                snapshot_id: snapshot.id.clone(),
                endpoint_sample_id: "sample-test".to_string(),
                usage_date: "2026-06-17".to_string(),
                users: 1,
                threads: 2,
                turns: 3,
                credits: 4.0,
                uncached_text_input_tokens: 100,
                cached_text_input_tokens: 50,
                text_output_tokens: 25,
                text_total_tokens: 175,
                parser_version: 1,
            }],
            daily_client_rows: vec![NewDailyClientRow {
                snapshot_id: snapshot.id.clone(),
                endpoint_sample_id: "sample-test".to_string(),
                usage_date: "2026-06-17".to_string(),
                client_id: "codex".to_string(),
                users: 1,
                threads: 2,
                turns: 3,
                credits: 4.0,
                uncached_text_input_tokens: 100,
                cached_text_input_tokens: 50,
                text_output_tokens: 25,
                text_total_tokens: 175,
                parser_version: 1,
            }],
            daily_model_rows: vec![NewDailyModelRow {
                snapshot_id: snapshot.id.clone(),
                endpoint_sample_id: "sample-test".to_string(),
                usage_date: "2026-06-17".to_string(),
                model: "gpt-5.5".to_string(),
                users: 1,
                threads: 2,
                turns: 3,
                credits: 4.0,
                parser_version: 1,
            }],
            parser_warnings: vec![NewParserWarning {
                id: "warning-test".to_string(),
                endpoint_sample_id: "sample-test".to_string(),
                parser_name: "wham_usage".to_string(),
                parser_version: 1,
                warning_key: "shape_drift".to_string(),
                message: "test warning".to_string(),
                json_path: Some("$.rate_limit".to_string()),
                created_at_ms: snapshot.collected_at_ms,
            }],
            derived_metric_snapshots: vec![NewDerivedMetricSnapshot {
                snapshot_id: snapshot.id.clone(),
                metric_key: "recent_totals".to_string(),
                metric_value_json: r#"{"totalTokens":175}"#.to_string(),
                formula_name: "token_totals".to_string(),
                formula_version: 1,
                created_at_ms: snapshot.collected_at_ms,
            }],
        };

        let provenance = vec![NewCapabilityProvenance {
            snapshot_id: snapshot.id.clone(),
            capability_key: "quota_and_reset_credits".to_string(),
            provider: Some("app_server".to_string()),
            supplemental_providers_json: r#"["backend_api"]"#.to_string(),
            transport_source: "live".to_string(),
            fallback_used: false,
            route_status: "success".to_string(),
            adapter_version: Some("app_server_rate_limits_v1".to_string()),
            detail: Some("app-server supplied the canonical quota view".to_string()),
            shadow_summary_json: Some(
                r#"{"status":"match","primaryProvider":"app_server","shadowProvider":"backend_api","differingFields":[],"summary":"matched"}"#
                    .to_string(),
            ),
        }];

        let stored =
            write_snapshot_with_provenance(&db_path, &snapshot, &samples, &projection, &provenance)
                .expect("write snapshot");
        assert_eq!(stored.endpoint_sample_count, 1);

        let summaries = list_snapshots(&db_path, 20).expect("list snapshots");
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].id, "snapshot-test");
        assert_eq!(summaries[0].endpoint_sample_count, 1);

        let detail = get_snapshot_detail(&db_path, "snapshot-test")
            .expect("snapshot detail")
            .expect("snapshot exists");
        assert_eq!(detail.endpoint_samples.len(), 1);
        assert_eq!(
            detail.endpoint_samples[0].raw_json.as_deref(),
            Some(r#"{"ok":true}"#)
        );
        assert_eq!(detail.usage_windows.len(), 1);
        assert_eq!(detail.usage_windows[0].window_key, "primary");
        assert_eq!(detail.daily_usage_rows.len(), 1);
        assert_eq!(detail.daily_usage_rows[0].text_total_tokens, 175);
        assert_eq!(detail.daily_client_rows.len(), 1);
        assert_eq!(detail.daily_client_rows[0].client_id, "codex");
        assert_eq!(detail.daily_model_rows.len(), 1);
        assert_eq!(detail.daily_model_rows[0].model, "gpt-5.5");
        assert_eq!(detail.parser_warnings.len(), 1);
        assert_eq!(detail.parser_warnings[0].warning_key, "shape_drift");
        assert_eq!(detail.derived_metric_snapshots.len(), 1);
        assert_eq!(
            detail.derived_metric_snapshots[0].metric_key,
            "recent_totals"
        );
        assert_eq!(detail.capability_provenance.len(), 1);
        assert_eq!(
            detail.capability_provenance[0].provider.as_deref(),
            Some("app_server")
        );
        assert_eq!(detail.capability_provenance[0].transport_source, "live");

        let latest = latest_capability_provenance(&db_path).expect("latest provenance");
        assert_eq!(latest.len(), 1);
        assert_eq!(latest[0].snapshot_id, "snapshot-test");

        let connection = Connection::open(&db_path).expect("open written database");
        assert_eq!(table_count(&connection, "usage_windows"), 1);
        assert_eq!(table_count(&connection, "daily_usage_rows"), 1);
        assert_eq!(table_count(&connection, "daily_client_rows"), 1);
        assert_eq!(table_count(&connection, "daily_model_rows"), 1);
        assert_eq!(table_count(&connection, "parser_warnings"), 1);
        assert_eq!(table_count(&connection, "derived_metric_snapshots"), 1);
        assert_eq!(
            table_count(&connection, "snapshot_capability_provenance"),
            1
        );
        drop(connection);

        replace_snapshot_projection(
            &db_path,
            "snapshot-test",
            &NewSnapshotProjection {
                usage_windows: vec![NewUsageWindow {
                    snapshot_id: snapshot.id.clone(),
                    endpoint_sample_id: "sample-test".to_string(),
                    window_key: "secondary".to_string(),
                    used_percent: Some(50.0),
                    limit_window_seconds: Some(604_800),
                    reset_at: None,
                    reset_at_ms: None,
                    reset_after_seconds: None,
                    parser_version: 2,
                }],
                ..NewSnapshotProjection::default()
            },
        )
        .expect("replace projection");
        let detail = get_snapshot_detail(&db_path, "snapshot-test")
            .expect("snapshot detail")
            .expect("snapshot exists");
        assert_eq!(detail.usage_windows.len(), 1);
        assert_eq!(detail.usage_windows[0].window_key, "secondary");
        assert!(detail.daily_usage_rows.is_empty());
        assert!(detail.parser_warnings.is_empty());
        assert_eq!(detail.capability_provenance.len(), 1);

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn endpoint_cache_lookup_is_scoped_to_the_requested_account() {
        let db_path = temp_database_path("account-scoped-endpoint-cache-test.sqlite3");
        let _ = fs::remove_file(&db_path);
        let url = "https://example.test/daily?start_date=2026-06-01";

        for (snapshot_id, sample_id, account_id, collected_at_ms) in [
            (
                "snapshot-account-a",
                "sample-account-a",
                "account-a",
                1_800_000_000_000,
            ),
            (
                "snapshot-account-b",
                "sample-account-b",
                "account-b",
                1_800_000_100_000,
            ),
        ] {
            let snapshot = NewSnapshot {
                id: snapshot_id.to_string(),
                collected_at_ms,
                account_id: Some(account_id.to_string()),
                credential_status: "valid".to_string(),
                overall_status: "success".to_string(),
                created_at_ms: collected_at_ms,
            };
            let sample = NewEndpointSample {
                id: sample_id.to_string(),
                snapshot_id: snapshot.id.clone(),
                endpoint_key: "daily_workspace_usage".to_string(),
                method: "GET".to_string(),
                url: url.to_string(),
                status_code: Some(200),
                duration_ms: 10,
                ok: true,
                raw_json: Some(r#"{"data":[]}"#.to_string()),
                error: None,
                parser_name: "daily_workspace_usage".to_string(),
                parser_version: 1,
                schema_hash: None,
                collected_at_ms,
            };
            write_snapshot(
                &db_path,
                &snapshot,
                &[sample],
                &NewSnapshotProjection::default(),
            )
            .expect("write account-scoped cache fixture");
        }

        let account_a = latest_endpoint_sample_for_url_and_account(
            &db_path,
            "daily_workspace_usage",
            url,
            "account-a",
        )
        .expect("query account A")
        .expect("account A sample");
        let account_b = latest_endpoint_sample_for_url_and_account(
            &db_path,
            "daily_workspace_usage",
            url,
            "account-b",
        )
        .expect("query account B")
        .expect("account B sample");
        let missing = latest_endpoint_sample_for_url_and_account(
            &db_path,
            "daily_workspace_usage",
            url,
            "account-c",
        )
        .expect("query missing account");

        assert_eq!(account_a.id, "sample-account-a");
        assert_eq!(account_b.id, "sample-account-b");
        assert!(missing.is_none());

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn latest_capability_provenance_returns_newest_record_per_capability() {
        let db_path = temp_database_path("latest-provenance-test.sqlite3");
        let _ = fs::remove_file(&db_path);

        for (snapshot_id, collected_at_ms, provider) in [
            ("snapshot-provenance-old", 1_800_000_000_000, "backend_api"),
            ("snapshot-provenance-new", 1_800_000_100_000, "app_server"),
        ] {
            let snapshot = NewSnapshot {
                id: snapshot_id.to_string(),
                collected_at_ms,
                account_id: None,
                credential_status: "valid".to_string(),
                overall_status: "success".to_string(),
                created_at_ms: collected_at_ms,
            };
            let provenance = vec![NewCapabilityProvenance {
                snapshot_id: snapshot.id.clone(),
                capability_key: "quota_and_reset_credits".to_string(),
                provider: Some(provider.to_string()),
                supplemental_providers_json: "[]".to_string(),
                transport_source: "live".to_string(),
                fallback_used: provider == "backend_api",
                route_status: "success".to_string(),
                adapter_version: None,
                detail: None,
                shadow_summary_json: None,
            }];
            write_snapshot_with_provenance(
                &db_path,
                &snapshot,
                &[],
                &NewSnapshotProjection::default(),
                &provenance,
            )
            .expect("write provenance snapshot");
        }

        let latest = latest_capability_provenance(&db_path).expect("latest provenance");

        assert_eq!(latest.len(), 1);
        assert_eq!(latest[0].snapshot_id, "snapshot-provenance-new");
        assert_eq!(latest[0].provider.as_deref(), Some("app_server"));

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn reports_daily_usage_history_bounds() {
        let db_path = temp_database_path("daily-history-bounds-test.sqlite3");
        let _ = fs::remove_file(&db_path);

        let empty_bounds = daily_usage_history_bounds(&db_path).expect("empty bounds");
        assert_eq!(empty_bounds.row_count, 0);
        assert!(empty_bounds.first_usage_date.is_none());
        assert!(empty_bounds.latest_usage_date.is_none());

        let snapshot = NewSnapshot {
            id: "snapshot-bounds".to_string(),
            collected_at_ms: 1_800_000_000_000,
            account_id: None,
            credential_status: "valid".to_string(),
            overall_status: "success".to_string(),
            created_at_ms: 1_800_000_001,
        };
        let samples = vec![NewEndpointSample {
            id: "sample-bounds".to_string(),
            snapshot_id: snapshot.id.clone(),
            endpoint_key: "daily_workspace_usage".to_string(),
            method: "GET".to_string(),
            url: "https://example.test/daily".to_string(),
            status_code: Some(200),
            duration_ms: 123,
            ok: true,
            raw_json: None,
            error: None,
            parser_name: "daily_workspace_usage".to_string(),
            parser_version: 1,
            schema_hash: None,
            collected_at_ms: snapshot.collected_at_ms,
        }];
        let projection = NewSnapshotProjection {
            daily_usage_rows: vec![
                report_daily_row(&snapshot.id, "sample-bounds", "2026-06-16", 100, 1),
                report_daily_row(&snapshot.id, "sample-bounds", "2026-06-17", 200, 2),
            ],
            ..NewSnapshotProjection::default()
        };

        write_snapshot(&db_path, &snapshot, &samples, &projection).expect("write snapshot");

        let bounds = daily_usage_history_bounds(&db_path).expect("stored bounds");
        assert_eq!(bounds.row_count, 2);
        assert_eq!(bounds.first_usage_date.as_deref(), Some("2026-06-16"));
        assert_eq!(bounds.latest_usage_date.as_deref(), Some("2026-06-17"));
        let dates = list_daily_usage_dates(&db_path).expect("usage dates");
        assert_eq!(dates, vec!["2026-06-16", "2026-06-17"]);

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn usage_report_uses_latest_rows_without_double_counting_snapshots() {
        let db_path = temp_database_path("usage-report-test.sqlite3");
        let _ = fs::remove_file(&db_path);

        write_report_fixture_snapshot(
            &db_path,
            "snapshot-report-1",
            1_800_000_000_000,
            vec![("2026-06-16", 100, 1, "codex", "gpt-a")],
            vec![("primary", 20.0)],
        );
        write_report_fixture_snapshot(
            &db_path,
            "snapshot-report-2",
            1_800_000_100_000,
            vec![
                ("2026-06-16", 250, 2, "codex", "gpt-a"),
                ("2026-06-17", 300, 3, "cli", "gpt-b"),
            ],
            vec![("primary", 40.0), ("secondary", 70.0)],
        );

        let report = get_usage_report(
            &db_path,
            UsageReportQuery {
                from_date: Some("2026-06-16".to_string()),
                to_date: Some("2026-06-17".to_string()),
                top_n: Some(10),
            },
        )
        .expect("usage report");

        assert_eq!(report.snapshot_stats.total_snapshots, 2);
        assert_eq!(report.snapshot_stats.success_snapshots, 2);
        assert_eq!(
            report
                .latest_snapshot
                .as_ref()
                .map(|snapshot| snapshot.id.as_str()),
            Some("snapshot-report-2")
        );
        assert_eq!(report.daily_totals.len(), 2);
        assert_eq!(report.daily_totals[0].usage_date, "2026-06-16");
        assert_eq!(
            report.daily_totals[0].source_snapshot_id,
            "snapshot-report-2"
        );
        assert_eq!(report.daily_totals[0].text_total_tokens, 250);
        assert_eq!(report.daily_totals[1].text_total_tokens, 300);
        assert_eq!(report.client_totals.len(), 2);
        assert_eq!(report.client_totals[0].client_id, "cli");
        assert_eq!(report.client_totals[0].text_total_tokens, 300);
        assert_eq!(report.client_totals[1].client_id, "codex");
        assert_eq!(report.client_totals[1].text_total_tokens, 250);
        assert_eq!(report.model_totals[0].model, "gpt-b");
        assert_eq!(report.model_totals[0].turns, 3);
        assert_eq!(report.daily_client_totals.len(), 2);
        assert_eq!(report.daily_client_totals[0].usage_date, "2026-06-16");
        assert_eq!(report.daily_client_totals[0].client_id, "codex");
        assert_eq!(report.daily_client_totals[0].text_total_tokens, 250);
        assert_eq!(report.daily_model_totals.len(), 2);
        assert_eq!(report.daily_model_totals[1].usage_date, "2026-06-17");
        assert_eq!(report.daily_model_totals[1].model, "gpt-b");
        assert_eq!(report.latest_usage_windows.len(), 2);
        assert_eq!(
            report.latest_usage_windows[0].source_snapshot_id,
            "snapshot-report-2"
        );
        assert_eq!(report.latest_usage_windows[0].used_percent, Some(40.0));

        let limited_report = get_usage_report(
            &db_path,
            UsageReportQuery {
                from_date: Some("2026-06-16".to_string()),
                to_date: Some("2026-06-17".to_string()),
                top_n: Some(1),
            },
        )
        .expect("limited usage report");
        assert_eq!(limited_report.client_totals.len(), 1);
        assert_eq!(limited_report.model_totals.len(), 1);

        let unbounded_report = get_usage_report(
            &db_path,
            UsageReportQuery {
                from_date: Some("2026-06-16".to_string()),
                to_date: Some("2026-06-17".to_string()),
                top_n: None,
            },
        )
        .expect("unbounded usage report");
        assert_eq!(unbounded_report.client_totals.len(), 2);
        assert_eq!(unbounded_report.model_totals.len(), 2);

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn usage_report_rejects_invalid_date_filters() {
        let db_path = temp_database_path("usage-report-invalid-date-test.sqlite3");
        let _ = fs::remove_file(&db_path);

        let error = get_usage_report(
            &db_path,
            UsageReportQuery {
                from_date: Some("..\\escape".to_string()),
                to_date: None,
                top_n: Some(10),
            },
        )
        .expect_err("invalid report date should fail");

        assert!(error.contains("Invalid report date"));

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn usage_window_history_returns_cached_window_samples_in_time_order() {
        let db_path = temp_database_path("usage-window-history-test.sqlite3");
        let _ = fs::remove_file(&db_path);

        write_report_fixture_snapshot(
            &db_path,
            "snapshot-window-1",
            1_800_000_000_000,
            vec![("2026-06-16", 100, 1, "codex", "gpt-a")],
            vec![("primary", 10.0), ("secondary", 20.0)],
        );
        write_report_fixture_snapshot(
            &db_path,
            "snapshot-window-2",
            1_800_000_060_000,
            vec![("2026-06-16", 150, 1, "codex", "gpt-a")],
            vec![("primary", 15.0), ("secondary", 25.0)],
        );

        let history =
            list_usage_window_history(&db_path, 10, None, None).expect("usage window history");

        assert_eq!(history.len(), 4);
        assert_eq!(history[0].source_snapshot_id, "snapshot-window-1");
        assert_eq!(history[0].window_key, "primary");
        assert_eq!(history[1].window_key, "secondary");
        assert_eq!(history[2].source_snapshot_id, "snapshot-window-2");
        assert_eq!(history[2].used_percent, Some(15.0));

        let scoped_history = list_usage_window_history(
            &db_path,
            10,
            Some(1_800_000_060_000),
            Some(1_800_000_060_000),
        )
        .expect("scoped usage window history");
        assert_eq!(scoped_history.len(), 2);
        assert!(scoped_history
            .iter()
            .all(|row| row.source_snapshot_id == "snapshot-window-2"));

        let reversed_history = list_usage_window_history(
            &db_path,
            10,
            Some(1_800_000_060_000),
            Some(1_800_000_000_000),
        )
        .expect("reversed usage window history range");
        assert_eq!(reversed_history.len(), 4);
        assert_eq!(reversed_history[0].source_snapshot_id, "snapshot-window-1");
        assert_eq!(reversed_history[2].source_snapshot_id, "snapshot-window-2");

        let connection = open_database(&db_path).unwrap();
        connection.execute("UPDATE snapshots SET account_id='other' WHERE id='snapshot-window-2'", []).unwrap();
        let account_history = list_usage_window_history_scoped(&db_path, 10, None, None, Some("acct_report")).unwrap();
        assert_eq!(account_history.len(), 2);
        assert!(account_history.iter().all(|row| row.source_snapshot_id == "snapshot-window-1"));
        assert!(list_usage_window_history_scoped(&db_path, 10, None, None, Some("missing")).unwrap().is_empty());
        drop(connection);

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn retention_prune_deletes_old_snapshots_and_cascades_rows() {
        let db_path = temp_database_path("retention-prune-test.sqlite3");
        let _ = fs::remove_file(&db_path);
        let day_ms = 86_400_000;
        let now_ms = 1_800_000_000_000;

        write_report_fixture_snapshot(
            &db_path,
            "snapshot-old",
            now_ms - 3 * day_ms,
            vec![("2026-06-14", 100, 1, "codex", "gpt-a")],
            vec![("primary", 20.0)],
        );
        write_report_fixture_snapshot(
            &db_path,
            "snapshot-new",
            now_ms - day_ms,
            vec![("2026-06-16", 200, 2, "codex", "gpt-a")],
            vec![("primary", 40.0)],
        );
        {
            let connection = open_database(&db_path).expect("open provenance fixture database");
            initialize_schema(&connection).expect("schema");
            for snapshot_id in ["snapshot-old", "snapshot-new"] {
                connection
                    .execute(
                        r#"
                        INSERT INTO snapshot_capability_provenance (
                          snapshot_id,
                          capability_key,
                          provider,
                          supplemental_providers_json,
                          transport_source,
                          fallback_used,
                          route_status
                        ) VALUES (?1, 'quota_and_reset_credits', 'backend_api', '[]', 'live', 1, 'success')
                        "#,
                        params![snapshot_id],
                    )
                    .expect("insert provenance fixture");
            }
        }
        start_collection_run(
            &db_path,
            &NewCollectionRun {
                id: "run-old".to_string(),
                trigger: "scheduled".to_string(),
                started_at_ms: now_ms - 3 * day_ms,
                created_at_ms: now_ms - 3 * day_ms,
            },
        )
        .expect("start old run");
        finish_collection_run(
            &db_path,
            "run-old",
            &CollectionRunFinish {
                finished_at_ms: now_ms - 3 * day_ms + 500,
                success: true,
                snapshot_id: Some("snapshot-old".to_string()),
                error: None,
            },
        )
        .expect("finish old run");
        start_collection_run(
            &db_path,
            &NewCollectionRun {
                id: "run-new".to_string(),
                trigger: "scheduled".to_string(),
                started_at_ms: now_ms - day_ms,
                created_at_ms: now_ms - day_ms,
            },
        )
        .expect("start new run");
        finish_collection_run(
            &db_path,
            "run-new",
            &CollectionRunFinish {
                finished_at_ms: now_ms - day_ms + 500,
                success: true,
                snapshot_id: Some("snapshot-new".to_string()),
                error: None,
            },
        )
        .expect("finish new run");

        let result = prune_old_snapshots(&db_path, 2, now_ms).expect("prune old snapshots");

        assert_eq!(result.deleted_snapshots, 1);
        assert_eq!(result.deleted_collection_runs, 1);
        let summaries = list_snapshots(&db_path, 20).expect("list snapshots");
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].id, "snapshot-new");
        let runs = list_collection_runs(&db_path, 20).expect("list collection runs");
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].id, "run-new");
        assert_eq!(runs[0].snapshot_id.as_deref(), Some("snapshot-new"));

        let connection = Connection::open(&db_path).expect("open database");
        initialize_schema(&connection).expect("schema");
        assert_eq!(table_count(&connection, "snapshots"), 1);
        assert_eq!(table_count(&connection, "endpoint_samples"), 1);
        assert_eq!(table_count(&connection, "daily_usage_rows"), 1);
        assert_eq!(table_count(&connection, "usage_windows"), 1);
        assert_eq!(table_count(&connection, "collection_runs"), 1);
        assert_eq!(
            table_count(&connection, "snapshot_capability_provenance"),
            1
        );
        let remaining_provenance_snapshot = connection
            .query_row(
                "SELECT snapshot_id FROM snapshot_capability_provenance",
                [],
                |row| row.get::<_, String>(0),
            )
            .expect("remaining provenance snapshot");
        assert_eq!(remaining_provenance_snapshot, "snapshot-new");

        let _ = fs::remove_file(db_path);
    }

    fn write_report_fixture_snapshot(
        db_path: &Path,
        snapshot_id: &str,
        collected_at_ms: i64,
        rows: Vec<(&str, i64, i64, &str, &str)>,
        windows: Vec<(&str, f64)>,
    ) {
        let sample_id = format!("sample-{snapshot_id}");
        let snapshot = NewSnapshot {
            id: snapshot_id.to_string(),
            collected_at_ms,
            account_id: Some("acct_report".to_string()),
            credential_status: "valid".to_string(),
            overall_status: "success".to_string(),
            created_at_ms: collected_at_ms,
        };
        let samples = vec![NewEndpointSample {
            id: sample_id.clone(),
            snapshot_id: snapshot_id.to_string(),
            endpoint_key: "daily_workspace_usage".to_string(),
            method: "GET".to_string(),
            url: "https://example.test/daily".to_string(),
            status_code: Some(200),
            duration_ms: 10,
            ok: true,
            raw_json: None,
            error: None,
            parser_name: "daily_workspace_usage".to_string(),
            parser_version: 1,
            schema_hash: None,
            collected_at_ms,
        }];
        let mut projection = NewSnapshotProjection::default();

        for (usage_date, total_tokens, turns, client_id, model) in rows {
            projection.daily_usage_rows.push(report_daily_row(
                snapshot_id,
                &sample_id,
                usage_date,
                total_tokens,
                turns,
            ));
            projection.daily_client_rows.push(report_client_row(
                snapshot_id,
                &sample_id,
                usage_date,
                client_id,
                total_tokens,
                turns,
            ));
            projection.daily_model_rows.push(NewDailyModelRow {
                snapshot_id: snapshot_id.to_string(),
                endpoint_sample_id: sample_id.clone(),
                usage_date: usage_date.to_string(),
                model: model.to_string(),
                users: 1,
                threads: 1,
                turns,
                credits: turns as f64,
                parser_version: 1,
            });
        }

        for (window_key, used_percent) in windows {
            projection.usage_windows.push(NewUsageWindow {
                snapshot_id: snapshot_id.to_string(),
                endpoint_sample_id: sample_id.clone(),
                window_key: window_key.to_string(),
                used_percent: Some(used_percent),
                limit_window_seconds: Some(18_000),
                reset_at: None,
                reset_at_ms: None,
                reset_after_seconds: None,
                parser_version: 1,
            });
        }

        write_snapshot(db_path, &snapshot, &samples, &projection).expect("write report fixture");
    }

    fn report_daily_row(
        snapshot_id: &str,
        sample_id: &str,
        usage_date: &str,
        total_tokens: i64,
        turns: i64,
    ) -> NewDailyUsageRow {
        NewDailyUsageRow {
            snapshot_id: snapshot_id.to_string(),
            endpoint_sample_id: sample_id.to_string(),
            usage_date: usage_date.to_string(),
            users: 1,
            threads: 1,
            turns,
            credits: turns as f64,
            uncached_text_input_tokens: total_tokens / 2,
            cached_text_input_tokens: 0,
            text_output_tokens: total_tokens - total_tokens / 2,
            text_total_tokens: total_tokens,
            parser_version: 1,
        }
    }

    fn report_client_row(
        snapshot_id: &str,
        sample_id: &str,
        usage_date: &str,
        client_id: &str,
        total_tokens: i64,
        turns: i64,
    ) -> NewDailyClientRow {
        NewDailyClientRow {
            snapshot_id: snapshot_id.to_string(),
            endpoint_sample_id: sample_id.to_string(),
            usage_date: usage_date.to_string(),
            client_id: client_id.to_string(),
            users: 1,
            threads: 1,
            turns,
            credits: turns as f64,
            uncached_text_input_tokens: total_tokens / 2,
            cached_text_input_tokens: 0,
            text_output_tokens: total_tokens - total_tokens / 2,
            text_total_tokens: total_tokens,
            parser_version: 1,
        }
    }

    fn subscription_period_fixture(
        api_period_start_at_ms: i64,
        api_period_end_at_ms: i64,
        observed_at_ms: i64,
    ) -> NewSubscriptionPeriod {
        NewSubscriptionPeriod {
            chatgpt_plan: "ChatGPT Pro".to_string(),
            billing_period: "monthly".to_string(),
            renewal_status: "auto_renews".to_string(),
            source: "chatgpt_web".to_string(),
            api_period_start_at_ms,
            api_period_end_at_ms,
            observed_at_ms,
        }
    }

    fn temp_database_path(file_name: &str) -> PathBuf {
        env::temp_dir().join(file_name)
    }

    fn table_count(connection: &Connection, table_name: &str) -> i64 {
        connection
            .query_row(&format!("SELECT COUNT(*) FROM {table_name}"), [], |row| {
                row.get(0)
            })
            .expect("table count")
    }

    fn row_count_for(status: &StorageMaintenanceStatus, table_name: &str) -> i64 {
        status
            .table_counts
            .iter()
            .find(|count| count.table_name == table_name)
            .map(|count| count.row_count)
            .expect("table count")
    }
}
