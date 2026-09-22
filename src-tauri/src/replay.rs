use serde::Serialize;
use serde_json::Value;
use std::{collections::BTreeSet, path::Path};

use crate::{
    data_sources, endpoints,
    metrics::{self, MetricConfig},
    parsers::{self, ParsedEndpointData, ParserWarning},
    projector::{self, EndpointProjectionSource},
    storage,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReprojectSnapshotResult {
    pub snapshot_id: String,
    pub projection_replaced: bool,
    pub replacement_reason: Option<String>,
    pub endpoint_sample_count: usize,
    pub parsed_endpoint_count: usize,
    pub skipped_samples: Vec<SkippedSample>,
    pub parser_warning_count: usize,
    pub usage_window_count: usize,
    pub daily_usage_row_count: usize,
    pub daily_client_row_count: usize,
    pub daily_model_row_count: usize,
    pub derived_metric_snapshot_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReprojectBatchResult {
    pub requested_limit: u32,
    pub found_snapshot_count: usize,
    pub reprojected_snapshot_count: usize,
    pub preserved_snapshot_count: usize,
    pub missing_snapshot_count: usize,
    pub skipped_sample_count: usize,
    pub results: Vec<ReprojectSnapshotResult>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedSample {
    pub endpoint_sample_id: String,
    pub endpoint_key: String,
    pub reason: String,
}

struct ParsedEndpointReplay {
    endpoint_sample_id: String,
    endpoint_key: String,
    parser_version: u16,
    parsed_response: Option<ParsedEndpointData>,
    parser_warnings: Vec<ParserWarning>,
}

pub fn reproject_snapshot(
    db_path: &Path,
    snapshot_id: &str,
    metric_config: &MetricConfig,
) -> Result<Option<ReprojectSnapshotResult>, String> {
    let Some(detail) = storage::get_snapshot_detail(db_path, snapshot_id)? else {
        return Ok(None);
    };

    let mut parsed_endpoints = Vec::new();
    let mut skipped_samples = Vec::new();
    let mut blocking_reasons = BTreeSet::new();
    for sample in &detail.endpoint_samples {
        if !sample.ok {
            record_skipped_sample(
                sample,
                "The original endpoint request was not successful.",
                &mut skipped_samples,
                &mut blocking_reasons,
            );
            continue;
        }
        let Some(endpoint) = endpoints::endpoint_by_key(&sample.endpoint_key) else {
            record_skipped_sample(
                sample,
                "No endpoint definition is registered.",
                &mut skipped_samples,
                &mut blocking_reasons,
            );
            continue;
        };
        let Some(raw_json) = sample.raw_json.as_deref() else {
            record_skipped_sample(
                sample,
                "Raw JSON is not available for this sample.",
                &mut skipped_samples,
                &mut blocking_reasons,
            );
            continue;
        };
        let raw_value = match serde_json::from_str::<Value>(raw_json) {
            Ok(value) => value,
            Err(error) => {
                record_skipped_sample(
                    sample,
                    format!("Failed to parse stored raw JSON: {error}"),
                    &mut skipped_samples,
                    &mut blocking_reasons,
                );
                continue;
            }
        };

        let (parsed_response, parser_warnings) = parsers::parse_endpoint(endpoint, &raw_value);
        if let Err(error) =
            parsers::validate_endpoint_semantics(endpoint, &raw_value, parsed_response.as_ref())
        {
            record_skipped_sample(
                sample,
                format!("Stored response is semantically unusable: {error}"),
                &mut skipped_samples,
                &mut blocking_reasons,
            );
            continue;
        }
        parsed_endpoints.push(ParsedEndpointReplay {
            endpoint_sample_id: sample.id.clone(),
            endpoint_key: sample.endpoint_key.clone(),
            parser_version: endpoint.parser.version,
            parsed_response,
            parser_warnings,
        });
    }

    for provenance in &detail.capability_provenance {
        if provenance.capability_key == data_sources::QUOTA_CAPABILITY_KEY
            && provenance.provider.as_deref() == Some("app_server")
        {
            blocking_reasons.insert(
                "The canonical App Server quota payload was intentionally not stored and cannot be replayed."
                    .to_string(),
            );
        }
        if provenance.capability_key == data_sources::WORKSPACE_DAILY_CAPABILITY_KEY
            && provenance.transport_source == "cache"
        {
            blocking_reasons.insert(
                "The workspace daily projection used cached data that is not part of this snapshot's replay inputs."
                    .to_string(),
            );
        }
    }

    let has_usage_replay = parsed_endpoints.iter().any(|endpoint| {
        endpoint.endpoint_key == endpoints::WHAM_USAGE.key
            && matches!(
                endpoint.parsed_response,
                Some(ParsedEndpointData::WhamUsage { .. })
            )
    });
    if !detail.usage_windows.is_empty() && !has_usage_replay {
        blocking_reasons.insert(
            "Existing quota windows have no complete replayable Backend quota sample.".to_string(),
        );
    }
    let has_daily_replay = parsed_endpoints.iter().any(|endpoint| {
        endpoint.endpoint_key == endpoints::DAILY_WORKSPACE_USAGE.key
            && matches!(
                endpoint.parsed_response,
                Some(ParsedEndpointData::DailyWorkspaceUsage { .. })
            )
    });
    if (!detail.daily_usage_rows.is_empty()
        || !detail.daily_client_rows.is_empty()
        || !detail.daily_model_rows.is_empty())
        && !has_daily_replay
    {
        blocking_reasons.insert(
            "Existing daily usage rows have no complete replayable daily workspace sample."
                .to_string(),
        );
    }

    if !blocking_reasons.is_empty() {
        return Ok(Some(preserved_projection_result(
            &detail,
            parsed_endpoints.len(),
            skipped_samples,
            blocking_reasons,
        )));
    }

    let usage = parsed_endpoints
        .iter()
        .find(|endpoint| endpoint.endpoint_key == endpoints::WHAM_USAGE.key)
        .and_then(|endpoint| endpoint.parsed_response.as_ref());
    let daily_workspace = parsed_endpoints
        .iter()
        .find(|endpoint| endpoint.endpoint_key == endpoints::DAILY_WORKSPACE_USAGE.key)
        .and_then(|endpoint| endpoint.parsed_response.as_ref());
    let derived_metrics =
        metrics::derive_dashboard_metrics_with_config(usage, daily_workspace, metric_config);
    let projection_sources = parsed_endpoints
        .iter()
        .map(|endpoint| EndpointProjectionSource {
            endpoint_sample_id: &endpoint.endpoint_sample_id,
            parser_version: endpoint.parser_version,
            parsed_response: endpoint.parsed_response.as_ref(),
            parser_warnings: &endpoint.parser_warnings,
        })
        .collect::<Vec<_>>();
    let projection = projector::project_snapshot(
        snapshot_id,
        detail.snapshot.collected_at_ms,
        &projection_sources,
        &derived_metrics,
    )?;

    storage::replace_snapshot_projection(db_path, snapshot_id, &projection)?;

    Ok(Some(ReprojectSnapshotResult {
        snapshot_id: snapshot_id.to_string(),
        projection_replaced: true,
        replacement_reason: None,
        endpoint_sample_count: detail.endpoint_samples.len(),
        parsed_endpoint_count: parsed_endpoints.len(),
        skipped_samples,
        parser_warning_count: projection.parser_warnings.len(),
        usage_window_count: projection.usage_windows.len(),
        daily_usage_row_count: projection.daily_usage_rows.len(),
        daily_client_row_count: projection.daily_client_rows.len(),
        daily_model_row_count: projection.daily_model_rows.len(),
        derived_metric_snapshot_count: projection.derived_metric_snapshots.len(),
    }))
}

pub fn reproject_all_snapshots(
    db_path: &Path,
    limit: u32,
    metric_config: &MetricConfig,
) -> Result<ReprojectBatchResult, String> {
    let limit = limit.clamp(1, 1000);
    let snapshots = storage::list_snapshots(db_path, limit)?;
    let mut results = Vec::new();
    let mut missing_snapshot_count = 0;

    for snapshot in &snapshots {
        match reproject_snapshot(db_path, &snapshot.id, metric_config)? {
            Some(result) => results.push(result),
            None => missing_snapshot_count += 1,
        }
    }

    let skipped_sample_count = results
        .iter()
        .map(|result| result.skipped_samples.len())
        .sum();

    Ok(ReprojectBatchResult {
        requested_limit: limit,
        found_snapshot_count: snapshots.len(),
        reprojected_snapshot_count: results
            .iter()
            .filter(|result| result.projection_replaced)
            .count(),
        preserved_snapshot_count: results
            .iter()
            .filter(|result| !result.projection_replaced)
            .count(),
        missing_snapshot_count,
        skipped_sample_count,
        results,
    })
}

fn skipped_sample(
    sample: &storage::EndpointSampleRecord,
    reason: impl Into<String>,
) -> SkippedSample {
    SkippedSample {
        endpoint_sample_id: sample.id.clone(),
        endpoint_key: sample.endpoint_key.clone(),
        reason: reason.into(),
    }
}

fn record_skipped_sample(
    sample: &storage::EndpointSampleRecord,
    reason: impl Into<String>,
    skipped_samples: &mut Vec<SkippedSample>,
    blocking_reasons: &mut BTreeSet<String>,
) {
    let reason = reason.into();
    if projection_relevant_endpoint(&sample.endpoint_key) {
        blocking_reasons.insert(format!("{}: {reason}", sample.endpoint_key));
    }
    skipped_samples.push(skipped_sample(sample, reason));
}

fn projection_relevant_endpoint(endpoint_key: &str) -> bool {
    endpoint_key == endpoints::WHAM_USAGE.key
        || endpoint_key == endpoints::DAILY_WORKSPACE_USAGE.key
        || endpoint_key == endpoints::APP_SERVER_RATE_LIMITS.key
}

fn preserved_projection_result(
    detail: &storage::SnapshotDetail,
    parsed_endpoint_count: usize,
    skipped_samples: Vec<SkippedSample>,
    blocking_reasons: BTreeSet<String>,
) -> ReprojectSnapshotResult {
    ReprojectSnapshotResult {
        snapshot_id: detail.snapshot.id.clone(),
        projection_replaced: false,
        replacement_reason: Some(blocking_reasons.into_iter().collect::<Vec<_>>().join("; ")),
        endpoint_sample_count: detail.endpoint_samples.len(),
        parsed_endpoint_count,
        skipped_samples,
        parser_warning_count: detail.parser_warnings.len(),
        usage_window_count: detail.usage_windows.len(),
        daily_usage_row_count: detail.daily_usage_rows.len(),
        daily_client_row_count: detail.daily_client_rows.len(),
        daily_model_row_count: detail.daily_model_rows.len(),
        derived_metric_snapshot_count: detail.derived_metric_snapshots.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{
        NewCapabilityProvenance, NewEndpointSample, NewSnapshot, NewSnapshotProjection,
        NewUsageWindow,
    };
    use std::{env, fs, path::PathBuf};

    #[test]
    fn reprojects_snapshot_from_stored_raw_json() {
        let db_path = temp_database_path("replay-reproject-test.sqlite3");
        let _ = fs::remove_file(&db_path);
        let snapshot = NewSnapshot {
            id: "snapshot-replay".to_string(),
            collected_at_ms: 1_800_000_000_000,
            account_id: None,
            credential_status: "valid".to_string(),
            overall_status: "success".to_string(),
            created_at_ms: 1_800_000_000_000,
        };
        let samples = vec![
            NewEndpointSample {
                id: "sample-usage".to_string(),
                snapshot_id: snapshot.id.clone(),
                endpoint_key: endpoints::WHAM_USAGE.key.to_string(),
                method: "GET".to_string(),
                url: endpoints::WHAM_USAGE.url.to_string(),
                status_code: Some(200),
                duration_ms: 10,
                ok: true,
                raw_json: Some(
                    r#"{"rate_limit":{"primary_window":{"used_percent":25,"limit_window_seconds":18000,"reset_at":1800000000},"secondary_window":{"used_percent":50,"limit_window_seconds":604800,"reset_at":1800000000}}}"#
                        .to_string(),
                ),
                error: None,
                parser_name: endpoints::WHAM_USAGE.parser.name.to_string(),
                parser_version: 1,
                schema_hash: None,
                collected_at_ms: snapshot.collected_at_ms,
            },
            NewEndpointSample {
                id: "sample-daily".to_string(),
                snapshot_id: snapshot.id.clone(),
                endpoint_key: endpoints::DAILY_WORKSPACE_USAGE.key.to_string(),
                method: "GET".to_string(),
                url: endpoints::DAILY_WORKSPACE_USAGE.url.to_string(),
                status_code: Some(200),
                duration_ms: 10,
                ok: true,
                raw_json: Some(
                    r#"{"data":[{"date":"2026-06-17","totals":{"users":1,"threads":2,"turns":3,"credits":4,"uncached_text_input_tokens":100,"cached_text_input_tokens":50,"text_output_tokens":25,"text_total_tokens":175},"clients":[{"client_id":"codex","users":1,"threads":2,"turns":3,"credits":4,"uncached_text_input_tokens":100,"cached_text_input_tokens":50,"text_output_tokens":25,"text_total_tokens":175}],"models":[{"model":"gpt-5.5","users":1,"threads":2,"turns":3,"credits":4}]}]}"#
                        .to_string(),
                ),
                error: None,
                parser_name: endpoints::DAILY_WORKSPACE_USAGE.parser.name.to_string(),
                parser_version: 1,
                schema_hash: None,
                collected_at_ms: snapshot.collected_at_ms,
            },
        ];
        let stale_projection = NewSnapshotProjection {
            usage_windows: vec![NewUsageWindow {
                snapshot_id: snapshot.id.clone(),
                endpoint_sample_id: "sample-usage".to_string(),
                window_key: "stale".to_string(),
                used_percent: Some(1.0),
                limit_window_seconds: None,
                reset_at: None,
                reset_at_ms: None,
                reset_after_seconds: None,
                parser_version: 1,
            }],
            ..NewSnapshotProjection::default()
        };
        storage::write_snapshot(&db_path, &snapshot, &samples, &stale_projection)
            .expect("write snapshot");

        let result = reproject_snapshot(&db_path, &snapshot.id, &MetricConfig::default())
            .expect("reproject")
            .expect("snapshot exists");

        assert!(result.projection_replaced);
        assert!(result.replacement_reason.is_none());
        assert_eq!(result.parsed_endpoint_count, 2);
        assert_eq!(result.usage_window_count, 2);
        assert_eq!(result.daily_usage_row_count, 1);
        assert_eq!(result.skipped_samples.len(), 0);

        let detail = storage::get_snapshot_detail(&db_path, &snapshot.id)
            .expect("detail")
            .expect("snapshot");
        assert!(detail
            .usage_windows
            .iter()
            .any(|window| window.window_key == "primary"));
        assert!(!detail
            .usage_windows
            .iter()
            .any(|window| window.window_key == "stale"));

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn preserves_projection_when_original_sample_failed_even_with_valid_json() {
        let db_path = temp_database_path("replay-failed-sample-preserve-test.sqlite3");
        let _ = fs::remove_file(&db_path);
        let snapshot = NewSnapshot {
            id: "snapshot-failed-sample".to_string(),
            collected_at_ms: 1_800_000_000_000,
            account_id: None,
            credential_status: "valid".to_string(),
            overall_status: "partial_failure".to_string(),
            created_at_ms: 1_800_000_000_000,
        };
        let sample = NewEndpointSample {
            id: "sample-failed-usage".to_string(),
            snapshot_id: snapshot.id.clone(),
            endpoint_key: endpoints::WHAM_USAGE.key.to_string(),
            method: "GET".to_string(),
            url: endpoints::WHAM_USAGE.url.to_string(),
            status_code: Some(500),
            duration_ms: 10,
            ok: false,
            raw_json: Some(r#"{"rate_limit":{"primary_window":{"used_percent":25}}}"#.to_string()),
            error: Some("HTTP 500".to_string()),
            parser_name: endpoints::WHAM_USAGE.parser.name.to_string(),
            parser_version: endpoints::WHAM_USAGE.parser.version,
            schema_hash: None,
            collected_at_ms: snapshot.collected_at_ms,
        };
        let projection = NewSnapshotProjection {
            usage_windows: vec![NewUsageWindow {
                snapshot_id: snapshot.id.clone(),
                endpoint_sample_id: sample.id.clone(),
                window_key: "primary".to_string(),
                used_percent: Some(37.0),
                limit_window_seconds: Some(18_000),
                reset_at: None,
                reset_at_ms: None,
                reset_after_seconds: None,
                parser_version: endpoints::WHAM_USAGE.parser.version,
            }],
            ..NewSnapshotProjection::default()
        };
        storage::write_snapshot(&db_path, &snapshot, &[sample], &projection)
            .expect("write failed sample snapshot");

        let result = reproject_snapshot(&db_path, &snapshot.id, &MetricConfig::default())
            .expect("reproject")
            .expect("snapshot exists");

        assert!(!result.projection_replaced);
        assert!(result
            .replacement_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("not successful")));
        let detail = storage::get_snapshot_detail(&db_path, &snapshot.id)
            .expect("detail")
            .expect("snapshot");
        assert_eq!(detail.usage_windows[0].used_percent, Some(37.0));

        let _ = fs::remove_file(db_path);
    }

    #[test]
    fn preserves_app_server_projection_when_canonical_payload_is_not_replayable() {
        let db_path = temp_database_path("replay-app-server-preserve-test.sqlite3");
        let _ = fs::remove_file(&db_path);
        let snapshot = NewSnapshot {
            id: "snapshot-app-server-only".to_string(),
            collected_at_ms: 1_800_000_000_000,
            account_id: None,
            credential_status: "valid".to_string(),
            overall_status: "partial_failure".to_string(),
            created_at_ms: 1_800_000_000_000,
        };
        let samples = vec![
            NewEndpointSample {
                id: "sample-app-server-quota".to_string(),
                snapshot_id: snapshot.id.clone(),
                endpoint_key: endpoints::APP_SERVER_RATE_LIMITS.key.to_string(),
                method: "JSON-RPC".to_string(),
                url: endpoints::APP_SERVER_RATE_LIMITS.url.to_string(),
                status_code: None,
                duration_ms: 10,
                ok: true,
                raw_json: None,
                error: None,
                parser_name: endpoints::APP_SERVER_RATE_LIMITS.parser.name.to_string(),
                parser_version: endpoints::APP_SERVER_RATE_LIMITS.parser.version,
                schema_hash: None,
                collected_at_ms: snapshot.collected_at_ms,
            },
            NewEndpointSample {
                id: "sample-backend-shadow".to_string(),
                snapshot_id: snapshot.id.clone(),
                endpoint_key: endpoints::WHAM_USAGE.key.to_string(),
                method: "GET".to_string(),
                url: endpoints::WHAM_USAGE.url.to_string(),
                status_code: Some(200),
                duration_ms: 10,
                ok: true,
                raw_json: Some(
                    r#"{"rate_limit":{"primary_window":{"used_percent":12,"limit_window_seconds":18000}}}"#
                        .to_string(),
                ),
                error: None,
                parser_name: endpoints::WHAM_USAGE.parser.name.to_string(),
                parser_version: endpoints::WHAM_USAGE.parser.version,
                schema_hash: None,
                collected_at_ms: snapshot.collected_at_ms,
            },
        ];
        let projection = NewSnapshotProjection {
            usage_windows: vec![NewUsageWindow {
                snapshot_id: snapshot.id.clone(),
                endpoint_sample_id: samples[0].id.clone(),
                window_key: "primary".to_string(),
                used_percent: Some(37.0),
                limit_window_seconds: Some(18_000),
                reset_at: Some(1_800_000_000),
                reset_at_ms: Some(1_800_000_000_000),
                reset_after_seconds: Some(60),
                parser_version: endpoints::APP_SERVER_RATE_LIMITS.parser.version,
            }],
            ..NewSnapshotProjection::default()
        };
        let provenance = vec![NewCapabilityProvenance {
            snapshot_id: snapshot.id.clone(),
            capability_key: data_sources::QUOTA_CAPABILITY_KEY.to_string(),
            provider: Some("app_server".to_string()),
            supplemental_providers_json: r#"["backend_api"]"#.to_string(),
            transport_source: "live".to_string(),
            fallback_used: false,
            route_status: "success".to_string(),
            adapter_version: Some("app_server_rate_limits_v1".to_string()),
            detail: None,
            shadow_summary_json: None,
        }];
        storage::write_snapshot_with_provenance(
            &db_path,
            &snapshot,
            &samples,
            &projection,
            &provenance,
        )
        .expect("write app-server snapshot");

        let result = reproject_snapshot(&db_path, &snapshot.id, &MetricConfig::default())
            .expect("reproject")
            .expect("snapshot exists");

        assert!(!result.projection_replaced);
        assert_eq!(result.parsed_endpoint_count, 1);
        assert!(result
            .replacement_reason
            .as_deref()
            .is_some_and(|reason| reason.contains("App Server")));
        assert_eq!(result.usage_window_count, 1);
        let detail = storage::get_snapshot_detail(&db_path, &snapshot.id)
            .expect("detail")
            .expect("snapshot");
        assert_eq!(detail.usage_windows.len(), 1);
        assert_eq!(detail.usage_windows[0].used_percent, Some(37.0));

        let _ = fs::remove_file(db_path);
    }

    fn temp_database_path(file_name: &str) -> PathBuf {
        env::temp_dir().join(file_name)
    }
}
