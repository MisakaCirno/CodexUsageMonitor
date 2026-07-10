use crate::{
    metrics::DerivedDashboardMetrics,
    parsers::{DailyModelTotals, DailyUsageTotals, ParsedEndpointData, ParserWarning},
    storage,
};
use serde::Serialize;
use serde_json::json;

pub struct EndpointProjectionSource<'a> {
    pub endpoint_sample_id: &'a str,
    pub parser_version: u16,
    pub parsed_response: Option<&'a ParsedEndpointData>,
    pub parser_warnings: &'a [ParserWarning],
}

pub fn project_snapshot(
    snapshot_id: &str,
    collected_at_ms: i64,
    endpoints: &[EndpointProjectionSource<'_>],
    metrics: &DerivedDashboardMetrics,
) -> Result<storage::NewSnapshotProjection, String> {
    let mut projection = storage::NewSnapshotProjection::default();

    for endpoint in endpoints {
        project_endpoint(snapshot_id, collected_at_ms, endpoint, &mut projection);
    }

    project_derived_metrics(snapshot_id, collected_at_ms, metrics, &mut projection)?;

    Ok(projection)
}

fn project_endpoint(
    snapshot_id: &str,
    collected_at_ms: i64,
    endpoint: &EndpointProjectionSource<'_>,
    projection: &mut storage::NewSnapshotProjection,
) {
    for warning in endpoint.parser_warnings {
        projection.parser_warnings.push(storage::NewParserWarning {
            id: storage::next_id("parser-warning", collected_at_ms),
            endpoint_sample_id: endpoint.endpoint_sample_id.to_string(),
            parser_name: warning.parser_name.clone(),
            parser_version: warning.parser_version,
            warning_key: warning.warning_key.clone(),
            message: warning.message.clone(),
            json_path: warning.json_path.clone(),
            created_at_ms: collected_at_ms,
        });
    }

    match endpoint.parsed_response {
        Some(ParsedEndpointData::WhamUsage { windows, .. }) => {
            for window in windows {
                projection.usage_windows.push(storage::NewUsageWindow {
                    snapshot_id: snapshot_id.to_string(),
                    endpoint_sample_id: endpoint.endpoint_sample_id.to_string(),
                    window_key: window.window_key.clone(),
                    used_percent: window.used_percent,
                    limit_window_seconds: window.limit_window_seconds,
                    reset_at: window.reset_at,
                    reset_at_ms: window.reset_at_ms,
                    reset_after_seconds: window.reset_after_seconds,
                    parser_version: endpoint.parser_version,
                });
            }
        }
        Some(ParsedEndpointData::DailyWorkspaceUsage { rows }) => {
            for row in rows {
                let totals = &row.totals;
                projection.daily_usage_rows.push(storage::NewDailyUsageRow {
                    snapshot_id: snapshot_id.to_string(),
                    endpoint_sample_id: endpoint.endpoint_sample_id.to_string(),
                    usage_date: row.date.clone(),
                    users: totals.users,
                    threads: totals.threads,
                    turns: totals.turns,
                    credits: totals.credits,
                    uncached_text_input_tokens: totals.uncached_text_input_tokens,
                    cached_text_input_tokens: totals.cached_text_input_tokens,
                    text_output_tokens: totals.text_output_tokens,
                    text_total_tokens: totals.text_total_tokens,
                    parser_version: endpoint.parser_version,
                });

                for client in &row.clients {
                    projection.daily_client_rows.push(daily_client_projection(
                        snapshot_id,
                        endpoint.endpoint_sample_id,
                        &row.date,
                        &client.client_id,
                        &client.totals,
                        endpoint.parser_version,
                    ));
                }

                for model in &row.models {
                    projection.daily_model_rows.push(daily_model_projection(
                        snapshot_id,
                        endpoint.endpoint_sample_id,
                        &row.date,
                        &model.model,
                        &model.totals,
                        endpoint.parser_version,
                    ));
                }
            }
        }
        Some(ParsedEndpointData::RateLimitResetCredits { .. }) => {}
        None => {}
    }
}

fn daily_client_projection(
    snapshot_id: &str,
    endpoint_sample_id: &str,
    usage_date: &str,
    client_id: &str,
    totals: &DailyUsageTotals,
    parser_version: u16,
) -> storage::NewDailyClientRow {
    storage::NewDailyClientRow {
        snapshot_id: snapshot_id.to_string(),
        endpoint_sample_id: endpoint_sample_id.to_string(),
        usage_date: usage_date.to_string(),
        client_id: client_id.to_string(),
        users: totals.users,
        threads: totals.threads,
        turns: totals.turns,
        credits: totals.credits,
        uncached_text_input_tokens: totals.uncached_text_input_tokens,
        cached_text_input_tokens: totals.cached_text_input_tokens,
        text_output_tokens: totals.text_output_tokens,
        text_total_tokens: totals.text_total_tokens,
        parser_version,
    }
}

fn daily_model_projection(
    snapshot_id: &str,
    endpoint_sample_id: &str,
    usage_date: &str,
    model: &str,
    totals: &DailyModelTotals,
    parser_version: u16,
) -> storage::NewDailyModelRow {
    storage::NewDailyModelRow {
        snapshot_id: snapshot_id.to_string(),
        endpoint_sample_id: endpoint_sample_id.to_string(),
        usage_date: usage_date.to_string(),
        model: model.to_string(),
        users: totals.users,
        threads: totals.threads,
        turns: totals.turns,
        credits: totals.credits,
        parser_version,
    }
}

fn project_derived_metrics(
    snapshot_id: &str,
    collected_at_ms: i64,
    metrics: &DerivedDashboardMetrics,
    projection: &mut storage::NewSnapshotProjection,
) -> Result<(), String> {
    push_metric(
        projection,
        snapshot_id,
        collected_at_ms,
        "recent_totals",
        "token_totals",
        formula_version(metrics, "token_totals"),
        &metrics.recent_totals,
    )?;
    push_metric(
        projection,
        snapshot_id,
        collected_at_ms,
        "all_totals",
        "token_totals",
        formula_version(metrics, "token_totals"),
        &metrics.all_totals,
    )?;
    push_metric(
        projection,
        snapshot_id,
        collected_at_ms,
        "output_share_percent",
        "share_percent",
        formula_version(metrics, "share_percent"),
        &metrics.output_share_percent,
    )?;
    push_metric(
        projection,
        snapshot_id,
        collected_at_ms,
        "cached_input_share_percent",
        "share_percent",
        formula_version(metrics, "share_percent"),
        &metrics.cached_input_share_percent,
    )?;
    push_metric(
        projection,
        snapshot_id,
        collected_at_ms,
        "remaining",
        "remaining_percent",
        formula_version(metrics, "remaining_percent"),
        &metrics.remaining,
    )?;
    push_metric(
        projection,
        snapshot_id,
        collected_at_ms,
        "weekly_remaining_tokens",
        "weekly_remaining_tokens",
        formula_version(metrics, "weekly_remaining_tokens"),
        &metrics.remaining.weekly_estimate,
    )?;
    push_metric(
        projection,
        snapshot_id,
        collected_at_ms,
        "api_equivalent_costs",
        "api_equivalent_cost",
        formula_version(metrics, "api_equivalent_cost"),
        &metrics.costs,
    )?;
    push_metric(
        projection,
        snapshot_id,
        collected_at_ms,
        "usage_estimate",
        "usage_estimate",
        formula_version(metrics, "usage_estimate"),
        &metrics.usage_estimate,
    )?;
    push_metric(
        projection,
        snapshot_id,
        collected_at_ms,
        "formula_set",
        "formula_set",
        metrics.formula_set_version,
        &json!({
            "formulaSetVersion": metrics.formula_set_version,
            "formulaVersions": metrics.formula_versions,
        }),
    )?;

    Ok(())
}

fn push_metric<T: Serialize>(
    projection: &mut storage::NewSnapshotProjection,
    snapshot_id: &str,
    collected_at_ms: i64,
    metric_key: &str,
    formula_name: &str,
    formula_version: u16,
    value: &T,
) -> Result<(), String> {
    let metric_value_json = serde_json::to_string(value).map_err(|error| {
        format!("Failed to serialize derived metric '{metric_key}' projection: {error}")
    })?;

    projection
        .derived_metric_snapshots
        .push(storage::NewDerivedMetricSnapshot {
            snapshot_id: snapshot_id.to_string(),
            metric_key: metric_key.to_string(),
            metric_value_json,
            formula_name: formula_name.to_string(),
            formula_version,
            created_at_ms: collected_at_ms,
        });

    Ok(())
}

fn formula_version(metrics: &DerivedDashboardMetrics, name: &str) -> u16 {
    metrics
        .formula_versions
        .iter()
        .find(|formula| formula.name == name)
        .map(|formula| formula.version)
        .unwrap_or(metrics.formula_set_version)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        metrics,
        parsers::{
            DailyClientUsage, DailyModelTotals, DailyModelUsage, DailyUsageRow, DailyUsageTotals,
            ParsedUsageWindow,
        },
    };

    #[test]
    fn projects_parser_output_and_metric_snapshots() {
        let usage = ParsedEndpointData::WhamUsage {
            access: Default::default(),
            windows: vec![ParsedUsageWindow {
                window_key: "primary".to_string(),
                used_percent: Some(25.0),
                limit_window_seconds: Some(18_000),
                reset_at: Some(1_800_000_000),
                reset_at_ms: Some(1_800_000_000_000),
                reset_after_seconds: Some(60),
            }],
        };
        let daily = ParsedEndpointData::DailyWorkspaceUsage {
            rows: vec![DailyUsageRow {
                date: "2026-06-17".to_string(),
                totals: totals(100, 50, 25, 175),
                clients: vec![DailyClientUsage {
                    client_id: "codex".to_string(),
                    totals: totals(100, 50, 25, 175),
                }],
                models: vec![DailyModelUsage {
                    model: "gpt-5.5".to_string(),
                    totals: DailyModelTotals {
                        users: 1,
                        threads: 2,
                        turns: 3,
                        credits: 4.0,
                    },
                }],
            }],
        };
        let warning = ParserWarning {
            parser_name: "daily_workspace_usage".to_string(),
            parser_version: 1,
            warning_key: "shape_drift".to_string(),
            message: "test warning".to_string(),
            json_path: Some("$.data".to_string()),
        };
        let metrics = metrics::derive_dashboard_metrics(Some(&usage), Some(&daily));
        let projection = project_snapshot(
            "snapshot-test",
            1_800_000_000_000,
            &[
                EndpointProjectionSource {
                    endpoint_sample_id: "sample-usage",
                    parser_version: 1,
                    parsed_response: Some(&usage),
                    parser_warnings: &[],
                },
                EndpointProjectionSource {
                    endpoint_sample_id: "sample-daily",
                    parser_version: 1,
                    parsed_response: Some(&daily),
                    parser_warnings: &[warning],
                },
            ],
            &metrics,
        )
        .expect("projection");

        assert_eq!(projection.usage_windows.len(), 1);
        assert_eq!(projection.daily_usage_rows.len(), 1);
        assert_eq!(projection.daily_client_rows.len(), 1);
        assert_eq!(projection.daily_model_rows.len(), 1);
        assert_eq!(projection.parser_warnings.len(), 1);
        assert!(projection
            .derived_metric_snapshots
            .iter()
            .any(|metric| metric.metric_key == "recent_totals"));
    }

    fn totals(
        uncached_text_input_tokens: i64,
        cached_text_input_tokens: i64,
        text_output_tokens: i64,
        text_total_tokens: i64,
    ) -> DailyUsageTotals {
        DailyUsageTotals {
            users: 1,
            threads: 2,
            turns: 3,
            credits: 4.0,
            uncached_text_input_tokens,
            cached_text_input_tokens,
            text_output_tokens,
            text_total_tokens,
        }
    }
}
