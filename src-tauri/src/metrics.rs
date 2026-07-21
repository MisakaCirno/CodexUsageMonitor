use crate::parsers::{DailyUsageRow, ParsedEndpointData, ParsedUsageWindow};
use serde::Serialize;
use std::collections::BTreeMap;

pub const DERIVED_METRIC_FORMULA_SET_VERSION: u16 = 3;
const RECENT_WINDOW_DAYS: usize = 30;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DerivedDashboardMetrics {
    pub formula_set_version: u16,
    pub recent_window_days: usize,
    pub formula_versions: Vec<FormulaVersion>,
    pub recent_totals: UsageTotalsMetric,
    pub all_totals: UsageTotalsMetric,
    pub output_share_percent: Option<f64>,
    pub cached_input_share_percent: Option<f64>,
    pub clients: Vec<ClientUsageMetric>,
    pub models: Vec<ModelUsageMetric>,
    pub remaining: RemainingMetrics,
    pub costs: Vec<ApiEquivalentCostEstimate>,
    pub usage_estimate: UsageEstimate,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormulaVersion {
    pub name: &'static str,
    pub version: u16,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageTotalsMetric {
    pub users: i64,
    pub threads: i64,
    pub turns: i64,
    pub credits: f64,
    pub uncached_input_tokens: i64,
    pub cached_input_tokens: i64,
    pub output_tokens: i64,
    pub total_tokens: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientUsageMetric {
    pub client_id: String,
    pub users: i64,
    pub threads: i64,
    pub turns: i64,
    pub credits: f64,
    pub uncached_input_tokens: i64,
    pub cached_input_tokens: i64,
    pub output_tokens: i64,
    pub total_tokens: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelUsageMetric {
    pub model: String,
    pub credits: f64,
    pub users: i64,
    pub threads: i64,
    pub turns: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemainingMetrics {
    pub primary_remaining_percent: Option<f64>,
    pub secondary_remaining_percent: Option<f64>,
    pub weekly_estimate: Option<WeeklyRemainingEstimate>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeeklyRemainingEstimate {
    pub used_tokens: i64,
    pub used_percent: f64,
    pub total_quota_tokens: f64,
    pub remaining_tokens: f64,
    pub source: String,
    pub confidence: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiEquivalentCostEstimate {
    pub profile_id: String,
    pub label: String,
    pub input_per_million: f64,
    pub cached_input_per_million: f64,
    pub output_per_million: f64,
    pub total: f64,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageEstimate {
    pub confidence: String,
    pub active_price_profile_id: Option<String>,
    pub window_estimates: Vec<QuotaWindowEstimate>,
    pub weekly_token_quota: Option<WeeklyRemainingEstimate>,
    pub active_api_equivalent_cost: Option<ApiEquivalentCostEstimate>,
    pub alerts: Vec<UsageAlert>,
    pub warnings: Vec<UsageEstimateWarning>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaWindowEstimate {
    pub window_key: String,
    pub used_percent: Option<f64>,
    pub remaining_percent: Option<f64>,
    pub reset_at_ms: Option<i64>,
    pub reset_after_seconds: Option<i64>,
    pub limit_window_seconds: Option<i64>,
    pub confidence: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageEstimateWarning {
    pub warning_key: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageAlert {
    pub alert_key: String,
    pub severity: String,
    pub message: String,
    pub source: String,
    pub value: Option<f64>,
    pub threshold: Option<f64>,
}

#[derive(Debug, Clone, Copy)]
struct PriceProfile {
    id: &'static str,
    label: &'static str,
    input_per_million: f64,
    cached_input_per_million: f64,
    output_per_million: f64,
}

#[derive(Debug, Clone)]
pub struct PriceProfileConfig {
    pub id: String,
    pub label: String,
    pub input_per_million: f64,
    pub cached_input_per_million: f64,
    pub output_per_million: f64,
}

#[derive(Debug, Clone)]
pub struct WeeklyQuotaConfig {
    pub enabled: bool,
    pub min_observed_tokens: i64,
    pub fallback_total_tokens: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct UsageAlertConfig {
    pub enabled: bool,
    pub primary_remaining_percent_warning: f64,
    pub secondary_remaining_percent_warning: f64,
    pub estimate_unavailable_warning: bool,
}

#[derive(Debug, Clone)]
pub struct MetricConfig {
    pub price_profiles: Vec<PriceProfileConfig>,
    pub active_price_profile_id: Option<String>,
    pub weekly_quota: WeeklyQuotaConfig,
    pub usage_alerts: UsageAlertConfig,
}

const PRICE_PROFILES: [PriceProfile; 3] = [
    PriceProfile {
        id: "gpt-5.5",
        label: "GPT-5.5",
        input_per_million: 5.0,
        cached_input_per_million: 0.5,
        output_per_million: 30.0,
    },
    PriceProfile {
        id: "gpt-5.4",
        label: "GPT-5.4",
        input_per_million: 2.5,
        cached_input_per_million: 0.25,
        output_per_million: 15.0,
    },
    PriceProfile {
        id: "gpt-5.4-mini",
        label: "GPT-5.4 mini",
        input_per_million: 0.75,
        cached_input_per_million: 0.075,
        output_per_million: 4.5,
    },
];

impl Default for WeeklyQuotaConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            min_observed_tokens: 1,
            fallback_total_tokens: None,
        }
    }
}

impl Default for UsageAlertConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            primary_remaining_percent_warning: 20.0,
            secondary_remaining_percent_warning: 20.0,
            estimate_unavailable_warning: true,
        }
    }
}

impl Default for MetricConfig {
    fn default() -> Self {
        let price_profiles = default_price_profiles();
        let active_price_profile_id = price_profiles.first().map(|profile| profile.id.clone());

        Self {
            price_profiles,
            active_price_profile_id,
            weekly_quota: WeeklyQuotaConfig::default(),
            usage_alerts: UsageAlertConfig::default(),
        }
    }
}

#[allow(dead_code)]
pub fn derive_dashboard_metrics(
    usage: Option<&ParsedEndpointData>,
    daily_workspace: Option<&ParsedEndpointData>,
) -> DerivedDashboardMetrics {
    derive_dashboard_metrics_with_config(usage, daily_workspace, &MetricConfig::default())
}

#[allow(dead_code)]
pub fn derive_dashboard_metrics_with_price_profiles(
    usage: Option<&ParsedEndpointData>,
    daily_workspace: Option<&ParsedEndpointData>,
    price_profiles: &[PriceProfileConfig],
) -> DerivedDashboardMetrics {
    let config = MetricConfig {
        price_profiles: price_profiles.to_vec(),
        ..MetricConfig::default()
    };
    derive_dashboard_metrics_with_config(usage, daily_workspace, &config)
}

pub fn derive_dashboard_metrics_with_config(
    usage: Option<&ParsedEndpointData>,
    daily_workspace: Option<&ParsedEndpointData>,
    config: &MetricConfig,
) -> DerivedDashboardMetrics {
    let windows = usage_windows(usage);
    let rows = daily_rows(daily_workspace);
    let recent_rows = recent_rows(rows);
    let recent_totals = sum_daily_rows(recent_rows);
    let all_totals = sum_daily_rows(rows);
    let remaining = derive_remaining_metrics(windows, rows, &config.weekly_quota);
    let costs = estimate_costs(
        &recent_totals,
        &config.price_profiles,
        config.active_price_profile_id.as_deref(),
    );
    let usage_estimate = build_usage_estimate(windows, rows, &remaining, &costs, config);

    DerivedDashboardMetrics {
        formula_set_version: DERIVED_METRIC_FORMULA_SET_VERSION,
        recent_window_days: RECENT_WINDOW_DAYS,
        formula_versions: formula_versions(),
        output_share_percent: share_percent(
            recent_totals.output_tokens,
            recent_totals.total_tokens,
        ),
        cached_input_share_percent: share_percent(
            recent_totals.cached_input_tokens,
            recent_totals.total_tokens,
        ),
        clients: aggregate_clients(recent_rows),
        models: aggregate_models(recent_rows),
        remaining,
        costs,
        usage_estimate,
        recent_totals,
        all_totals,
    }
}

fn usage_windows(parsed: Option<&ParsedEndpointData>) -> &[ParsedUsageWindow] {
    match parsed {
        Some(ParsedEndpointData::WhamUsage { windows, .. }) => windows,
        _ => &[],
    }
}

fn daily_rows(parsed: Option<&ParsedEndpointData>) -> &[DailyUsageRow] {
    match parsed {
        Some(ParsedEndpointData::DailyWorkspaceUsage { rows }) => rows,
        _ => &[],
    }
}

fn recent_rows(rows: &[DailyUsageRow]) -> &[DailyUsageRow] {
    let start = rows.len().saturating_sub(RECENT_WINDOW_DAYS);
    &rows[start..]
}

fn formula_versions() -> Vec<FormulaVersion> {
    vec![
        FormulaVersion {
            name: "token_totals",
            version: 1,
        },
        FormulaVersion {
            name: "share_percent",
            version: 1,
        },
        FormulaVersion {
            name: "remaining_percent",
            version: 1,
        },
        FormulaVersion {
            name: "weekly_remaining_tokens",
            version: 2,
        },
        FormulaVersion {
            name: "api_equivalent_cost",
            version: 2,
        },
        FormulaVersion {
            name: "usage_estimate",
            version: 2,
        },
    ]
}

fn sum_daily_rows(rows: &[DailyUsageRow]) -> UsageTotalsMetric {
    rows.iter()
        .fold(UsageTotalsMetric::default(), |mut sum, row| {
            add_daily_totals(&mut sum, row);
            sum
        })
}

fn add_daily_totals(sum: &mut UsageTotalsMetric, row: &DailyUsageRow) {
    sum.users += row.totals.users;
    sum.threads += row.totals.threads;
    sum.turns += row.totals.turns;
    sum.credits += row.totals.credits;
    sum.uncached_input_tokens += row.totals.uncached_text_input_tokens;
    sum.cached_input_tokens += row.totals.cached_text_input_tokens;
    sum.output_tokens += row.totals.text_output_tokens;
    sum.total_tokens += row.totals.text_total_tokens;
}

fn share_percent(value: i64, total: i64) -> Option<f64> {
    if total <= 0 {
        None
    } else {
        Some(value as f64 / total as f64 * 100.0)
    }
}

fn aggregate_clients(rows: &[DailyUsageRow]) -> Vec<ClientUsageMetric> {
    let mut map = BTreeMap::<String, UsageTotalsMetric>::new();
    for row in rows {
        for client in &row.clients {
            let current = map.entry(client.client_id.clone()).or_default();
            current.users += client.totals.users;
            current.threads += client.totals.threads;
            current.turns += client.totals.turns;
            current.credits += client.totals.credits;
            current.uncached_input_tokens += client.totals.uncached_text_input_tokens;
            current.cached_input_tokens += client.totals.cached_text_input_tokens;
            current.output_tokens += client.totals.text_output_tokens;
            current.total_tokens += client.totals.text_total_tokens;
        }
    }

    let mut clients = map
        .into_iter()
        .map(|(client_id, totals)| ClientUsageMetric {
            client_id,
            users: totals.users,
            threads: totals.threads,
            turns: totals.turns,
            credits: totals.credits,
            uncached_input_tokens: totals.uncached_input_tokens,
            cached_input_tokens: totals.cached_input_tokens,
            output_tokens: totals.output_tokens,
            total_tokens: totals.total_tokens,
        })
        .collect::<Vec<_>>();
    clients.sort_by(|a, b| b.total_tokens.cmp(&a.total_tokens));
    clients
}

fn aggregate_models(rows: &[DailyUsageRow]) -> Vec<ModelUsageMetric> {
    let mut map = BTreeMap::<String, ModelUsageMetric>::new();
    for row in rows {
        for model in &row.models {
            let current = map
                .entry(model.model.clone())
                .or_insert_with(|| ModelUsageMetric {
                    model: model.model.clone(),
                    credits: 0.0,
                    users: 0,
                    threads: 0,
                    turns: 0,
                });
            current.credits += model.totals.credits;
            current.users += model.totals.users;
            current.threads += model.totals.threads;
            current.turns += model.totals.turns;
        }
    }

    let mut models = map.into_values().collect::<Vec<_>>();
    models.sort_by(|a, b| b.turns.cmp(&a.turns));
    models
}

fn derive_remaining_metrics(
    windows: &[ParsedUsageWindow],
    rows: &[DailyUsageRow],
    weekly_quota: &WeeklyQuotaConfig,
) -> RemainingMetrics {
    let primary = find_quota_window(windows, 18_000, "primary");
    let secondary = find_quota_window(windows, 604_800, "secondary");

    RemainingMetrics {
        primary_remaining_percent: remaining_percent(
            primary.and_then(|window| window.used_percent),
        ),
        secondary_remaining_percent: remaining_percent(
            secondary.and_then(|window| window.used_percent),
        ),
        weekly_estimate: estimate_weekly_remaining(secondary, rows, weekly_quota),
    }
}

fn remaining_percent(used_percent: Option<f64>) -> Option<f64> {
    used_percent.map(|value| (100.0 - value).clamp(0.0, 100.0))
}

fn find_quota_window<'a>(
    windows: &'a [ParsedUsageWindow],
    window_seconds: i64,
    fallback_key: &str,
) -> Option<&'a ParsedUsageWindow> {
    windows
        .iter()
        .find(|window| window.limit_window_seconds == Some(window_seconds))
        .or_else(|| {
            windows.iter().find(|window| {
                window.limit_window_seconds.is_none() && window.window_key == fallback_key
            })
        })
}

fn estimate_weekly_remaining(
    weekly: Option<&ParsedUsageWindow>,
    rows: &[DailyUsageRow],
    weekly_quota: &WeeklyQuotaConfig,
) -> Option<WeeklyRemainingEstimate> {
    if !weekly_quota.enabled {
        return None;
    }

    let weekly = weekly?;
    let used_tokens = weekly_window_used_tokens(weekly, rows)?;

    if used_tokens <= 0 {
        return None;
    }

    if let Some(used_percent) = weekly.used_percent.filter(|value| *value > 0.0) {
        if used_tokens >= weekly_quota.min_observed_tokens.max(1) {
            let total_quota_tokens = used_tokens as f64 / (used_percent / 100.0);
            return Some(WeeklyRemainingEstimate {
                used_tokens,
                used_percent,
                total_quota_tokens,
                remaining_tokens: (total_quota_tokens - used_tokens as f64).max(0.0),
                source: "api_used_percent".to_string(),
                confidence: "medium".to_string(),
            });
        }
    }

    let total_quota_tokens = weekly_quota.fallback_total_tokens?;
    let used_percent = (used_tokens as f64 / total_quota_tokens * 100.0).clamp(0.0, 100.0);
    Some(WeeklyRemainingEstimate {
        used_tokens,
        used_percent,
        total_quota_tokens,
        remaining_tokens: (total_quota_tokens - used_tokens as f64).max(0.0),
        source: "settings_fallback_total_tokens".to_string(),
        confidence: "low".to_string(),
    })
}

fn weekly_window_used_tokens(weekly: &ParsedUsageWindow, rows: &[DailyUsageRow]) -> Option<i64> {
    let reset_at_ms = weekly.reset_at_ms?;
    let window_seconds = weekly.limit_window_seconds?;
    let start_ms = reset_at_ms - window_seconds * 1000;
    Some(
        rows.iter()
            .filter(|row| {
                date_to_epoch_ms(&row.date)
                    .map(|day_ms| day_ms >= start_ms && day_ms < reset_at_ms)
                    .unwrap_or(false)
            })
            .map(|row| row.totals.text_total_tokens)
            .sum::<i64>(),
    )
}

fn estimate_costs(
    totals: &UsageTotalsMetric,
    price_profiles: &[PriceProfileConfig],
    active_price_profile_id: Option<&str>,
) -> Vec<ApiEquivalentCostEstimate> {
    if totals.total_tokens <= 0 {
        return Vec::new();
    }

    let fallback_profiles;
    let price_profiles = if price_profiles.is_empty() {
        fallback_profiles = default_price_profiles();
        fallback_profiles.as_slice()
    } else {
        price_profiles
    };
    let active_price_profile_id = active_price_profile_id
        .filter(|id| price_profiles.iter().any(|profile| profile.id == *id))
        .or_else(|| price_profiles.first().map(|profile| profile.id.as_str()));

    let mut costs = price_profiles
        .iter()
        .map(|profile| {
            let total = (totals.uncached_input_tokens as f64 * profile.input_per_million
                + totals.cached_input_tokens as f64 * profile.cached_input_per_million
                + totals.output_tokens as f64 * profile.output_per_million)
                / 1_000_000.0;
            let active = active_price_profile_id
                .map(|active_id| active_id == profile.id)
                .unwrap_or(false);
            ApiEquivalentCostEstimate {
                profile_id: profile.id.clone(),
                label: profile.label.clone(),
                input_per_million: profile.input_per_million,
                cached_input_per_million: profile.cached_input_per_million,
                output_per_million: profile.output_per_million,
                total,
                active,
            }
        })
        .collect::<Vec<_>>();
    costs.sort_by_key(|cost| !cost.active);
    costs
}

fn build_usage_estimate(
    windows: &[ParsedUsageWindow],
    rows: &[DailyUsageRow],
    remaining: &RemainingMetrics,
    costs: &[ApiEquivalentCostEstimate],
    config: &MetricConfig,
) -> UsageEstimate {
    let mut warnings = Vec::new();
    if windows.is_empty() {
        warnings.push(usage_warning(
            "missing_usage_windows",
            "Quota window data is not available from the usage endpoint.",
        ));
    }
    if rows.is_empty() {
        warnings.push(usage_warning(
            "missing_daily_usage_rows",
            "Daily token rows are not available from the workspace usage endpoint.",
        ));
    }
    if !config.weekly_quota.enabled {
        warnings.push(usage_warning(
            "weekly_quota_disabled",
            "Weekly token quota estimation is disabled in settings.",
        ));
    } else if remaining.weekly_estimate.is_none() {
        warnings.push(usage_warning(
            "weekly_quota_unavailable",
            "Weekly token quota estimation needs a weekly window, matching daily rows, and enough observed tokens or a fallback total.",
        ));
    }

    let active_api_equivalent_cost = costs
        .iter()
        .find(|cost| cost.active)
        .or_else(|| costs.first())
        .cloned();
    let active_price_profile_id = active_api_equivalent_cost
        .as_ref()
        .map(|cost| cost.profile_id.clone());
    let window_estimates = windows
        .iter()
        .map(quota_window_estimate)
        .collect::<Vec<_>>();
    let confidence = estimate_confidence(
        !window_estimates.is_empty(),
        remaining.weekly_estimate.as_ref(),
        active_api_equivalent_cost.as_ref(),
        &warnings,
    );
    let alerts = build_usage_alerts(&window_estimates, &warnings, &config.usage_alerts);

    UsageEstimate {
        confidence,
        active_price_profile_id,
        window_estimates,
        weekly_token_quota: remaining.weekly_estimate.clone(),
        active_api_equivalent_cost,
        alerts,
        warnings,
    }
}

fn build_usage_alerts(
    window_estimates: &[QuotaWindowEstimate],
    warnings: &[UsageEstimateWarning],
    config: &UsageAlertConfig,
) -> Vec<UsageAlert> {
    if !config.enabled {
        return Vec::new();
    }

    let mut alerts = Vec::new();
    push_low_remaining_alert(
        &mut alerts,
        window_estimates,
        "primary",
        config.primary_remaining_percent_warning,
    );
    push_low_remaining_alert(
        &mut alerts,
        window_estimates,
        "secondary",
        config.secondary_remaining_percent_warning,
    );

    if config.estimate_unavailable_warning
        && warnings
            .iter()
            .any(|warning| warning.warning_key == "weekly_quota_unavailable")
    {
        alerts.push(UsageAlert {
            alert_key: "weekly_quota_estimate_unavailable".to_string(),
            severity: "warning".to_string(),
            message: "Weekly token quota estimate is unavailable.".to_string(),
            source: "estimate".to_string(),
            value: None,
            threshold: None,
        });
    }

    alerts
}

fn push_low_remaining_alert(
    alerts: &mut Vec<UsageAlert>,
    window_estimates: &[QuotaWindowEstimate],
    window_key: &str,
    threshold: f64,
) {
    let expected_seconds = if window_key == "primary" {
        18_000
    } else {
        604_800
    };
    let Some(window) = window_estimates
        .iter()
        .find(|window| window.limit_window_seconds == Some(expected_seconds))
        .or_else(|| {
            window_estimates.iter().find(|window| {
                window.limit_window_seconds.is_none() && window.window_key == window_key
            })
        })
    else {
        return;
    };
    let Some(remaining_percent) = window.remaining_percent else {
        return;
    };
    if remaining_percent > threshold {
        return;
    }

    alerts.push(UsageAlert {
        alert_key: format!("{window_key}_remaining_low"),
        severity: "warning".to_string(),
        message: format!("{window_key} quota remaining is at or below the configured threshold."),
        source: "api_usage_window".to_string(),
        value: Some(remaining_percent),
        threshold: Some(threshold),
    });
}

fn quota_window_estimate(window: &ParsedUsageWindow) -> QuotaWindowEstimate {
    let remaining_percent = remaining_percent(window.used_percent);
    let confidence = if window.used_percent.is_some() {
        "medium"
    } else {
        "low"
    };

    QuotaWindowEstimate {
        window_key: window.window_key.clone(),
        used_percent: window.used_percent,
        remaining_percent,
        reset_at_ms: window.reset_at_ms,
        reset_after_seconds: window.reset_after_seconds,
        limit_window_seconds: window.limit_window_seconds,
        confidence: confidence.to_string(),
    }
}

fn estimate_confidence(
    has_windows: bool,
    weekly_estimate: Option<&WeeklyRemainingEstimate>,
    active_cost: Option<&ApiEquivalentCostEstimate>,
    warnings: &[UsageEstimateWarning],
) -> String {
    if !has_windows
        || warnings
            .iter()
            .any(|warning| warning.warning_key == "missing_daily_usage_rows")
    {
        return "low".to_string();
    }
    if weekly_estimate.is_some() && active_cost.is_some() {
        return "medium".to_string();
    }
    "low".to_string()
}

fn usage_warning(warning_key: &str, message: &str) -> UsageEstimateWarning {
    UsageEstimateWarning {
        warning_key: warning_key.to_string(),
        message: message.to_string(),
    }
}

fn default_price_profiles() -> Vec<PriceProfileConfig> {
    PRICE_PROFILES
        .iter()
        .map(|profile| PriceProfileConfig {
            id: profile.id.to_string(),
            label: profile.label.to_string(),
            input_per_million: profile.input_per_million,
            cached_input_per_million: profile.cached_input_per_million,
            output_per_million: profile.output_per_million,
        })
        .collect()
}

pub(crate) fn date_to_epoch_ms(date: &str) -> Option<i64> {
    let mut parts = date.split('-');
    let year = parts.next()?.parse::<i32>().ok()?;
    let month = parts.next()?.parse::<i32>().ok()?;
    let day = parts.next()?.parse::<i32>().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    Some(days_from_civil(year, month, day) * 86_400_000)
}

fn days_from_civil(year: i32, month: i32, day: i32) -> i64 {
    let year = year - i32::from(month <= 2);
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let month_prime = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * month_prime + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    i64::from(era * 146_097 + doe - 719_468)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parsers::{
        DailyClientUsage, DailyModelTotals, DailyModelUsage, DailyUsageTotals, ParsedUsageWindow,
    };

    #[test]
    fn derives_recent_totals_shares_clients_models_and_costs() {
        let rows = vec![
            daily_row("2026-06-16", 100, 20, 30, 150, "codex", "gpt-5.5"),
            daily_row("2026-06-17", 200, 50, 50, 300, "codex", "gpt-5.5"),
        ];
        let daily = ParsedEndpointData::DailyWorkspaceUsage { rows };
        let metrics = derive_dashboard_metrics(None, Some(&daily));

        assert_eq!(metrics.recent_totals.total_tokens, 450);
        assert_eq!(metrics.recent_totals.uncached_input_tokens, 300);
        assert_eq!(metrics.output_share_percent, Some(80.0 / 450.0 * 100.0));
        assert_eq!(metrics.clients.len(), 1);
        assert_eq!(metrics.clients[0].client_id, "codex");
        assert_eq!(metrics.clients[0].total_tokens, 450);
        assert_eq!(metrics.models[0].model, "gpt-5.5");
        assert_eq!(metrics.models[0].turns, 2);
        assert_eq!(metrics.costs.len(), 3);
        assert!(metrics.costs[0].active);
        assert_eq!(metrics.costs[0].profile_id, "gpt-5.5");
        assert_eq!(
            metrics.usage_estimate.active_price_profile_id.as_deref(),
            Some("gpt-5.5")
        );
    }

    #[test]
    fn derives_remaining_percent_and_weekly_token_estimate() {
        let reset_at_ms = date_to_epoch_ms("2026-06-18").expect("valid test date");
        let usage = ParsedEndpointData::WhamUsage {
            access: Default::default(),
            windows: vec![
                ParsedUsageWindow {
                    window_key: "primary".to_string(),
                    used_percent: Some(25.0),
                    limit_window_seconds: Some(18_000),
                    reset_at: None,
                    reset_at_ms: Some(reset_at_ms),
                    reset_after_seconds: None,
                },
                ParsedUsageWindow {
                    window_key: "secondary".to_string(),
                    used_percent: Some(50.0),
                    limit_window_seconds: Some(604_800),
                    reset_at: None,
                    reset_at_ms: Some(reset_at_ms),
                    reset_after_seconds: None,
                },
            ],
        };
        let daily = ParsedEndpointData::DailyWorkspaceUsage {
            rows: vec![
                daily_row("2026-06-17", 0, 0, 100, 100, "codex", "gpt-5.5"),
                daily_row("2026-06-18", 0, 0, 999, 999, "codex", "gpt-5.5"),
            ],
        };
        let metrics = derive_dashboard_metrics(Some(&usage), Some(&daily));
        let weekly = metrics.remaining.weekly_estimate.expect("weekly estimate");

        assert_eq!(metrics.remaining.primary_remaining_percent, Some(75.0));
        assert_eq!(metrics.remaining.secondary_remaining_percent, Some(50.0));
        assert_eq!(weekly.used_tokens, 100);
        assert_eq!(weekly.total_quota_tokens, 200.0);
        assert_eq!(weekly.remaining_tokens, 100.0);
        assert_eq!(weekly.source, "api_used_percent");
        assert_eq!(weekly.confidence, "medium");
        assert_eq!(
            metrics
                .usage_estimate
                .weekly_token_quota
                .as_ref()
                .map(|estimate| estimate.remaining_tokens),
            Some(100.0)
        );
        assert_eq!(metrics.usage_estimate.window_estimates.len(), 2);
    }

    #[test]
    fn treats_weekly_primary_window_as_seven_day_quota() {
        let usage = ParsedEndpointData::WhamUsage {
            access: Default::default(),
            windows: vec![ParsedUsageWindow {
                window_key: "primary".to_string(),
                used_percent: Some(58.0),
                limit_window_seconds: Some(604_800),
                reset_at: None,
                reset_at_ms: Some(date_to_epoch_ms("2026-07-18").expect("valid date")),
                reset_after_seconds: None,
            }],
        };

        let metrics = derive_dashboard_metrics(Some(&usage), None);

        assert_eq!(metrics.remaining.primary_remaining_percent, None);
        assert_eq!(metrics.remaining.secondary_remaining_percent, Some(42.0));
        assert_eq!(metrics.usage_estimate.window_estimates.len(), 1);
    }

    #[test]
    fn uses_active_price_profile_and_weekly_fallback_config() {
        let reset_at_ms = date_to_epoch_ms("2026-06-18").expect("valid test date");
        let usage = ParsedEndpointData::WhamUsage {
            access: Default::default(),
            windows: vec![ParsedUsageWindow {
                window_key: "secondary".to_string(),
                used_percent: Some(5.0),
                limit_window_seconds: Some(604_800),
                reset_at: None,
                reset_at_ms: Some(reset_at_ms),
                reset_after_seconds: None,
            }],
        };
        let daily = ParsedEndpointData::DailyWorkspaceUsage {
            rows: vec![daily_row(
                "2026-06-17",
                60,
                10,
                30,
                100,
                "codex",
                "gpt-custom",
            )],
        };
        let config = MetricConfig {
            price_profiles: vec![
                PriceProfileConfig {
                    id: "standard".to_string(),
                    label: "Standard".to_string(),
                    input_per_million: 10.0,
                    cached_input_per_million: 1.0,
                    output_per_million: 20.0,
                },
                PriceProfileConfig {
                    id: "active".to_string(),
                    label: "Active".to_string(),
                    input_per_million: 1.0,
                    cached_input_per_million: 0.1,
                    output_per_million: 2.0,
                },
            ],
            active_price_profile_id: Some("active".to_string()),
            weekly_quota: WeeklyQuotaConfig {
                enabled: true,
                min_observed_tokens: 500,
                fallback_total_tokens: Some(1_000.0),
            },
            usage_alerts: UsageAlertConfig::default(),
        };

        let metrics = derive_dashboard_metrics_with_config(Some(&usage), Some(&daily), &config);
        let weekly = metrics.remaining.weekly_estimate.expect("weekly estimate");

        assert_eq!(metrics.costs[0].profile_id, "active");
        assert!(metrics.costs[0].active);
        assert_eq!(weekly.source, "settings_fallback_total_tokens");
        assert_eq!(weekly.used_percent, 10.0);
        assert_eq!(weekly.remaining_tokens, 900.0);
        assert_eq!(
            metrics
                .usage_estimate
                .active_api_equivalent_cost
                .as_ref()
                .map(|cost| cost.profile_id.as_str()),
            Some("active")
        );
    }

    #[test]
    fn emits_usage_alerts_for_low_remaining_windows() {
        let reset_at_ms = date_to_epoch_ms("2026-06-18").expect("valid test date");
        let usage = ParsedEndpointData::WhamUsage {
            access: Default::default(),
            windows: vec![
                ParsedUsageWindow {
                    window_key: "primary".to_string(),
                    used_percent: Some(85.0),
                    limit_window_seconds: Some(18_000),
                    reset_at: None,
                    reset_at_ms: Some(reset_at_ms),
                    reset_after_seconds: None,
                },
                ParsedUsageWindow {
                    window_key: "secondary".to_string(),
                    used_percent: Some(95.0),
                    limit_window_seconds: Some(604_800),
                    reset_at: None,
                    reset_at_ms: Some(reset_at_ms),
                    reset_after_seconds: None,
                },
            ],
        };
        let daily = ParsedEndpointData::DailyWorkspaceUsage {
            rows: vec![daily_row(
                "2026-06-17",
                100,
                0,
                100,
                200,
                "codex",
                "gpt-5.5",
            )],
        };
        let metrics = derive_dashboard_metrics(Some(&usage), Some(&daily));

        assert!(metrics
            .usage_estimate
            .alerts
            .iter()
            .any(|alert| alert.alert_key == "primary_remaining_low"));
        assert!(metrics
            .usage_estimate
            .alerts
            .iter()
            .any(|alert| alert.alert_key == "secondary_remaining_low"));

        let config = MetricConfig {
            usage_alerts: UsageAlertConfig {
                enabled: false,
                ..UsageAlertConfig::default()
            },
            ..MetricConfig::default()
        };
        let metrics = derive_dashboard_metrics_with_config(Some(&usage), Some(&daily), &config);

        assert!(metrics.usage_estimate.alerts.is_empty());
    }

    #[test]
    fn converts_civil_dates_to_epoch_days() {
        assert_eq!(date_to_epoch_ms("1970-01-01"), Some(0));
        assert_eq!(date_to_epoch_ms("1970-01-02"), Some(86_400_000));
        assert_eq!(date_to_epoch_ms("bad-date"), None);
    }

    fn daily_row(
        date: &str,
        uncached: i64,
        cached: i64,
        output: i64,
        total: i64,
        client_id: &str,
        model: &str,
    ) -> DailyUsageRow {
        DailyUsageRow {
            date: date.to_string(),
            totals: DailyUsageTotals {
                users: 1,
                threads: 1,
                turns: 1,
                credits: 1.0,
                uncached_text_input_tokens: uncached,
                cached_text_input_tokens: cached,
                text_output_tokens: output,
                text_total_tokens: total,
            },
            clients: vec![DailyClientUsage {
                client_id: client_id.to_string(),
                totals: DailyUsageTotals {
                    users: 1,
                    threads: 1,
                    turns: 1,
                    credits: 1.0,
                    uncached_text_input_tokens: uncached,
                    cached_text_input_tokens: cached,
                    text_output_tokens: output,
                    text_total_tokens: total,
                },
            }],
            models: vec![DailyModelUsage {
                model: model.to_string(),
                totals: DailyModelTotals {
                    users: 1,
                    threads: 1,
                    turns: 1,
                    credits: 1.0,
                },
            }],
        }
    }
}
