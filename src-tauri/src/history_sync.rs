use chrono::{Duration, Local, NaiveDate};
use serde::Serialize;

use crate::{
    api_client,
    collection_plan::{DAILY_WORKSPACE_INCREMENTAL_REFRESH_DAYS, DAILY_WORKSPACE_MAX_RANGE_DAYS},
    credentials::{self, CredentialStatus},
    data_sources,
    endpoints::DAILY_WORKSPACE_USAGE,
    metrics, projector, settings, storage,
};

const DEFAULT_BACKFILL_WINDOWS: u32 = 4;
const MAX_BACKFILL_WINDOWS: u32 = 20;
const HISTORY_BACKFILL_TRIGGER: &str = "history_backfill";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryDateRange {
    pub start_date: String,
    pub end_date: String,
    pub day_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistorySyncStatus {
    pub database_path: String,
    pub row_count: i64,
    pub observed_day_count: usize,
    pub first_usage_date: Option<String>,
    pub latest_usage_date: Option<String>,
    pub latest_completed_usage_date: String,
    pub calendar_span_days: Option<i64>,
    pub calendar_gap_count: i64,
    pub calendar_gap_ranges: Vec<HistoryDateRange>,
    pub next_backfill_range: Option<HistoryDateRange>,
    pub incremental_refresh_days: i64,
    pub max_request_range_days: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryBackfillWindowResult {
    pub start_date: String,
    pub end_date: String,
    pub ok: bool,
    pub status: Option<u16>,
    pub duration_ms: i64,
    pub row_count: usize,
    pub first_usage_date: Option<String>,
    pub latest_usage_date: Option<String>,
    pub snapshot_id: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryBackfillResult {
    pub started_at_ms: i64,
    pub finished_at_ms: i64,
    pub success: bool,
    pub requested_window_count: usize,
    pub stored_snapshot_count: usize,
    pub empty_window_count: usize,
    pub run_id: Option<String>,
    pub latest_snapshot_id: Option<String>,
    pub error: Option<String>,
    pub windows: Vec<HistoryBackfillWindowResult>,
    pub status: HistorySyncStatus,
}

pub fn sync_status(app: &tauri::AppHandle) -> Result<HistorySyncStatus, String> {
    let app_settings = settings::load_settings(app)?;
    let db_path = settings::resolve_database_path(app, &app_settings)?;
    sync_status_for_db(&db_path)
}

pub async fn run_backfill(
    app: tauri::AppHandle,
    max_windows: Option<u32>,
) -> Result<HistoryBackfillResult, String> {
    let app_settings = settings::load_settings(&app)?;
    let db_path = settings::resolve_database_path(&app, &app_settings)?;
    let credentials = credentials::read_codex_credentials(&app_settings);

    if !matches!(
        credentials.status,
        CredentialStatus::Valid | CredentialStatus::Expired
    ) {
        return Err(credentials
            .message
            .clone()
            .unwrap_or_else(|| "Codex OAuth credentials are not usable.".to_string()));
    }

    let token = credentials
        .access_token
        .as_deref()
        .filter(|token| !token.is_empty())
        .ok_or_else(|| "Codex OAuth access_token is empty.".to_string())?;
    let max_windows = max_windows
        .unwrap_or(DEFAULT_BACKFILL_WINDOWS)
        .clamp(1, MAX_BACKFILL_WINDOWS);
    let mut end_date = initial_backfill_end_date(&db_path)?;
    let started_at_ms = crate::now_ms();
    let run_id = storage::next_id("run-history-backfill", started_at_ms);
    storage::start_collection_run(
        &db_path,
        &storage::NewCollectionRun {
            id: run_id.clone(),
            trigger: HISTORY_BACKFILL_TRIGGER.to_string(),
            started_at_ms,
            created_at_ms: started_at_ms,
        },
    )?;

    let mut windows = Vec::new();
    let mut stored_snapshot_count = 0usize;
    let mut empty_window_count = 0usize;
    let mut latest_snapshot_id = None;
    let mut success = true;
    let mut error = None;

    let client = reqwest::Client::new();
    let metric_config = crate::metric_config(&app_settings);

    for _ in 0..max_windows {
        let start_date = end_date - Duration::days(DAILY_WORKSPACE_MAX_RANGE_DAYS);
        if start_date >= end_date {
            break;
        }

        let start_text = format_date(start_date);
        let end_text = format_date(end_date);
        let request_url = api_client::endpoint_url_with_query(
            &DAILY_WORKSPACE_USAGE,
            &[("start_date", &start_text), ("end_date", &end_text)],
        );
        let endpoint_result = api_client::query_json_endpoint_with_url(
            &client,
            &DAILY_WORKSPACE_USAGE,
            &request_url,
            token,
            credentials.account_id.as_deref(),
        )
        .await;
        let (row_count, first_usage_date, latest_usage_date) =
            daily_response_bounds(&endpoint_result);

        let persist_result = persist_backfill_snapshot(
            &db_path,
            &credentials,
            &app_settings,
            &metric_config,
            &endpoint_result,
        );
        let (snapshot_id, persist_error) = match persist_result {
            Ok(info) => {
                stored_snapshot_count += 1;
                latest_snapshot_id = Some(info.id.clone());
                (Some(info.id), None)
            }
            Err(error) => {
                success = false;
                (None, Some(error))
            }
        };

        if row_count == 0 && endpoint_result.ok {
            empty_window_count += 1;
        }

        let window_error = persist_error.or_else(|| endpoint_result.error.clone());
        if window_error.is_some() || !endpoint_result.ok {
            success = false;
        }
        windows.push(HistoryBackfillWindowResult {
            start_date: start_text,
            end_date: end_text,
            ok: endpoint_result.ok && window_error.is_none(),
            status: endpoint_result.status,
            duration_ms: endpoint_result.duration_ms,
            row_count,
            first_usage_date: first_usage_date.clone(),
            latest_usage_date,
            snapshot_id,
            error: window_error.clone(),
        });

        if let Some(window_error) = window_error {
            error = Some(window_error);
            break;
        }
        if row_count == 0 {
            break;
        }

        let Some(next_end_date) = first_usage_date
            .as_deref()
            .and_then(parse_date)
            .filter(|date| *date < end_date)
        else {
            break;
        };
        end_date = next_end_date;
    }

    apply_retention_prune(
        &db_path,
        app_settings.history_retention_days,
        crate::now_ms(),
        &mut success,
        &mut error,
    );

    let finished_at_ms = crate::now_ms();
    let finish = storage::CollectionRunFinish {
        finished_at_ms,
        success,
        snapshot_id: latest_snapshot_id.clone(),
        error: error.clone(),
    };
    storage::finish_collection_run(&db_path, &run_id, &finish)?;

    let status = sync_status_for_db(&db_path)?;
    Ok(HistoryBackfillResult {
        started_at_ms,
        finished_at_ms,
        success,
        requested_window_count: windows.len(),
        stored_snapshot_count,
        empty_window_count,
        run_id: Some(run_id),
        latest_snapshot_id,
        error,
        windows,
        status,
    })
}

fn sync_status_for_db(db_path: &std::path::Path) -> Result<HistorySyncStatus, String> {
    let bounds = storage::daily_usage_history_bounds(db_path)?;
    let dates = storage::list_daily_usage_dates(db_path)?;
    let parsed_dates = dates
        .iter()
        .filter_map(|date| parse_date(date))
        .collect::<Vec<_>>();
    let today = Local::now().date_naive();
    let latest_completed = today - Duration::days(1);
    let calendar_span_days = match (
        bounds.first_usage_date.as_deref().and_then(parse_date),
        bounds.latest_usage_date.as_deref().and_then(parse_date),
    ) {
        (Some(first), Some(latest)) => Some((latest - first).num_days() + 1),
        _ => None,
    };
    let calendar_gap_ranges = calendar_gap_ranges(&parsed_dates);
    let calendar_gap_count = calendar_gap_ranges
        .iter()
        .map(|range| range.day_count)
        .sum::<i64>();

    Ok(HistorySyncStatus {
        database_path: db_path.display().to_string(),
        row_count: bounds.row_count,
        observed_day_count: dates.len(),
        first_usage_date: bounds.first_usage_date.clone(),
        latest_usage_date: bounds.latest_usage_date.clone(),
        latest_completed_usage_date: format_date(latest_completed),
        calendar_span_days,
        calendar_gap_count,
        calendar_gap_ranges,
        next_backfill_range: next_backfill_range(bounds.first_usage_date.as_deref(), today),
        incremental_refresh_days: DAILY_WORKSPACE_INCREMENTAL_REFRESH_DAYS,
        max_request_range_days: DAILY_WORKSPACE_MAX_RANGE_DAYS,
    })
}

fn initial_backfill_end_date(db_path: &std::path::Path) -> Result<NaiveDate, String> {
    let bounds = storage::daily_usage_history_bounds(db_path)?;
    Ok(bounds
        .first_usage_date
        .as_deref()
        .and_then(parse_date)
        .unwrap_or_else(|| Local::now().date_naive()))
}

fn persist_backfill_snapshot(
    db_path: &std::path::Path,
    credentials: &credentials::CodexCredentials,
    app_settings: &settings::AppSettings,
    metric_config: &metrics::MetricConfig,
    endpoint_result: &api_client::EndpointResult,
) -> Result<storage::StoredSnapshotInfo, String> {
    let collected_at_ms = crate::now_ms();
    let snapshot_id = storage::next_id("snapshot-history-backfill", collected_at_ms);
    let snapshot = storage::NewSnapshot {
        id: snapshot_id.clone(),
        collected_at_ms,
        account_id: credentials.account_id.clone(),
        credential_status: credentials::credential_status_key(credentials.status).to_string(),
        overall_status: if endpoint_result.ok {
            "success".to_string()
        } else {
            "failure".to_string()
        },
        created_at_ms: collected_at_ms,
    };
    let sample = crate::endpoint_sample_for_result(
        &snapshot_id,
        collected_at_ms,
        endpoint_result,
        app_settings.save_raw_responses,
    )?;
    let derived_metrics = metrics::derive_dashboard_metrics_with_config(
        None,
        endpoint_result.parsed_response.as_ref(),
        metric_config,
    );
    let projection = projector::project_snapshot(
        &snapshot_id,
        collected_at_ms,
        &[projector::EndpointProjectionSource {
            endpoint_sample_id: &sample.id,
            parser_version: endpoint_result.parser_version,
            parsed_response: endpoint_result.parsed_response.as_ref(),
            parser_warnings: &endpoint_result.parser_warnings,
        }],
        &derived_metrics,
    )?;

    let resolution = data_sources::RuntimeResolution {
        capability_key: data_sources::WORKSPACE_DAILY_CAPABILITY_KEY.to_string(),
        provider: (endpoint_result.source != api_client::EndpointResultSource::Empty)
            .then_some(data_sources::ProviderKind::BackendApi),
        supplemental_providers: Vec::new(),
        fallback_used: false,
        transport_source: match endpoint_result.source {
            api_client::EndpointResultSource::Live => data_sources::TransportSource::Live,
            api_client::EndpointResultSource::Cache => data_sources::TransportSource::Cache,
            api_client::EndpointResultSource::Empty => data_sources::TransportSource::Empty,
        },
        status: if endpoint_result.ok {
            data_sources::RouteStatus::Success
        } else {
            data_sources::RouteStatus::Unavailable
        },
        adapter_version: (endpoint_result.source != api_client::EndpointResultSource::Empty)
            .then(|| "daily_workspace_usage_v1".to_string()),
        collected_at_ms,
        detail: endpoint_result.error.clone(),
        shadow: None,
    };
    let provenance = resolution.to_storage(&snapshot_id)?;

    storage::write_snapshot_with_provenance(
        db_path,
        &snapshot,
        &[sample],
        &projection,
        &[provenance],
    )
}

fn apply_retention_prune(
    db_path: &std::path::Path,
    retention_days: Option<u32>,
    now_ms: i64,
    success: &mut bool,
    error: &mut Option<String>,
) {
    let Some(retention_days) = retention_days else {
        return;
    };

    if let Err(prune_error) = storage::prune_old_snapshots(db_path, retention_days, now_ms) {
        *success = false;
        *error = Some(prune_error);
    }
}

fn daily_response_bounds(
    endpoint_result: &api_client::EndpointResult,
) -> (usize, Option<String>, Option<String>) {
    let Some(crate::parsers::ParsedEndpointData::DailyWorkspaceUsage { rows }) =
        endpoint_result.parsed_response.as_ref()
    else {
        return (0, None, None);
    };
    let mut dates = rows.iter().map(|row| row.date.clone()).collect::<Vec<_>>();
    dates.sort();
    (rows.len(), dates.first().cloned(), dates.last().cloned())
}

fn next_backfill_range(
    first_usage_date: Option<&str>,
    today: NaiveDate,
) -> Option<HistoryDateRange> {
    let end_date = first_usage_date.and_then(parse_date).unwrap_or(today);
    let start_date = end_date - Duration::days(DAILY_WORKSPACE_MAX_RANGE_DAYS);
    (start_date < end_date).then(|| HistoryDateRange {
        start_date: format_date(start_date),
        end_date: format_date(end_date),
        day_count: (end_date - start_date).num_days(),
    })
}

fn calendar_gap_ranges(dates: &[NaiveDate]) -> Vec<HistoryDateRange> {
    let mut ranges = Vec::new();
    for pair in dates.windows(2) {
        let [previous, next] = pair else {
            continue;
        };
        let gap_days = (*next - *previous).num_days() - 1;
        if gap_days <= 0 {
            continue;
        }
        let start = *previous + Duration::days(1);
        let end = *next - Duration::days(1);
        ranges.push(HistoryDateRange {
            start_date: format_date(start),
            end_date: format_date(end),
            day_count: gap_days,
        });
    }
    ranges
}

fn parse_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()
}

fn format_date(value: NaiveDate) -> String {
    value.format("%Y-%m-%d").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, fs};

    fn date(value: &str) -> NaiveDate {
        NaiveDate::parse_from_str(value, "%Y-%m-%d").expect("valid date")
    }

    #[test]
    fn builds_next_backfill_range_before_first_observed_day() {
        let range = next_backfill_range(Some("2026-03-19"), date("2026-06-18")).expect("range");

        assert_eq!(range.start_date, "2025-03-20");
        assert_eq!(range.end_date, "2026-03-19");
        assert_eq!(range.day_count, 364);
    }

    #[test]
    fn builds_initial_backfill_range_when_cache_is_empty() {
        let range = next_backfill_range(None, date("2026-06-18")).expect("range");

        assert_eq!(range.start_date, "2025-06-19");
        assert_eq!(range.end_date, "2026-06-18");
        assert_eq!(range.day_count, 364);
    }

    #[test]
    fn reports_calendar_gap_ranges_between_observed_days() {
        let ranges =
            calendar_gap_ranges(&[date("2026-06-10"), date("2026-06-12"), date("2026-06-15")]);

        assert_eq!(
            ranges,
            vec![
                HistoryDateRange {
                    start_date: "2026-06-11".to_string(),
                    end_date: "2026-06-11".to_string(),
                    day_count: 1,
                },
                HistoryDateRange {
                    start_date: "2026-06-13".to_string(),
                    end_date: "2026-06-14".to_string(),
                    day_count: 2,
                },
            ]
        );
    }

    #[test]
    fn retention_prune_error_marks_backfill_failed() {
        let db_path = env::temp_dir().join("history-retention-prune-dir");
        let _ = fs::remove_dir_all(&db_path);
        fs::create_dir_all(&db_path).expect("create directory at database path");
        let mut success = true;
        let mut error = None;

        apply_retention_prune(
            &db_path,
            Some(180),
            1_800_000_000_000,
            &mut success,
            &mut error,
        );

        assert!(!success);
        assert!(error
            .as_deref()
            .is_some_and(|message| message.contains("Failed to open database")));

        let _ = fs::remove_dir_all(db_path);
    }
}
