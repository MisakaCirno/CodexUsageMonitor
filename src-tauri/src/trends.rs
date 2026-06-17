use crate::{
    metrics,
    storage::{ReportDailyUsageTotal, ReportUsageWindow},
};
use serde::Serialize;

const DAY_MS: f64 = 86_400_000.0;
const DAY_SECONDS: i64 = 86_400;
const RECENT_FAST_DAYS: usize = 7;
const RECENT_STABLE_DAYS: usize = 30;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageTrends {
    pub generated_at_ms: i64,
    pub sample_day_count: usize,
    pub first_date: Option<String>,
    pub last_date: Option<String>,
    pub total_tokens: i64,
    pub total_turns: i64,
    pub active_daily_burn_tokens: Option<f64>,
    pub active_daily_burn_sample_days: usize,
    pub recent_windows: Vec<TrendWindowSummary>,
    pub quota_projections: Vec<QuotaDepletionProjection>,
    pub warnings: Vec<UsageTrendWarning>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrendWindowSummary {
    pub window_key: String,
    pub label: String,
    pub days: usize,
    pub first_date: Option<String>,
    pub last_date: Option<String>,
    pub total_tokens: i64,
    pub total_turns: i64,
    pub avg_tokens_per_day: Option<f64>,
    pub avg_turns_per_day: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaDepletionProjection {
    pub window_key: String,
    pub used_percent: Option<f64>,
    pub remaining_percent: Option<f64>,
    pub reset_at_ms: Option<i64>,
    pub limit_window_seconds: Option<i64>,
    pub used_tokens: Option<i64>,
    pub total_quota_tokens: Option<f64>,
    pub remaining_tokens: Option<f64>,
    pub daily_burn_tokens: Option<f64>,
    pub days_until_empty: Option<f64>,
    pub projected_empty_at_ms: Option<i64>,
    pub days_until_reset: Option<f64>,
    pub projected_tokens_until_reset: Option<f64>,
    pub status: String,
    pub confidence: String,
    pub source: String,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageTrendWarning {
    pub warning_key: String,
    pub message: String,
}

pub fn build_usage_trends(
    daily_totals: &[ReportDailyUsageTotal],
    latest_usage_windows: &[ReportUsageWindow],
    now_ms: i64,
) -> UsageTrends {
    let recent_windows = vec![
        summarize_recent_window(daily_totals, RECENT_FAST_DAYS, "recent_7_days", "最近 7 天"),
        summarize_recent_window(
            daily_totals,
            RECENT_STABLE_DAYS,
            "recent_30_days",
            "最近 30 天",
        ),
    ];
    let active_window = recent_windows
        .iter()
        .find(|window| window.avg_tokens_per_day.unwrap_or(0.0) > 0.0)
        .cloned();
    let active_daily_burn_tokens = active_window
        .as_ref()
        .and_then(|window| window.avg_tokens_per_day);
    let active_daily_burn_sample_days = active_window
        .as_ref()
        .map(|window| window.days)
        .unwrap_or(0);

    let quota_projections = latest_usage_windows
        .iter()
        .map(|window| {
            project_quota_window(
                window,
                daily_totals,
                active_daily_burn_tokens,
                active_daily_burn_sample_days,
                now_ms,
            )
        })
        .collect::<Vec<_>>();

    let mut warnings = Vec::new();
    if daily_totals.is_empty() {
        warnings.push(warning(
            "missing_daily_totals",
            "No deduplicated daily usage rows are available for trend projection.",
        ));
    }
    if latest_usage_windows.is_empty() {
        warnings.push(warning(
            "missing_usage_windows",
            "No cached quota windows are available for depletion projection.",
        ));
    }
    if active_daily_burn_tokens.is_none() && !daily_totals.is_empty() {
        warnings.push(warning(
            "zero_daily_burn",
            "Daily rows are present, but token usage is zero across the selected range.",
        ));
    }

    UsageTrends {
        generated_at_ms: now_ms,
        sample_day_count: daily_totals.len(),
        first_date: daily_totals.first().map(|row| row.usage_date.clone()),
        last_date: daily_totals.last().map(|row| row.usage_date.clone()),
        total_tokens: daily_totals.iter().map(|row| row.text_total_tokens).sum(),
        total_turns: daily_totals.iter().map(|row| row.turns).sum(),
        active_daily_burn_tokens,
        active_daily_burn_sample_days,
        recent_windows,
        quota_projections,
        warnings,
    }
}

fn summarize_recent_window(
    daily_totals: &[ReportDailyUsageTotal],
    take_days: usize,
    window_key: &str,
    label: &str,
) -> TrendWindowSummary {
    let start = daily_totals.len().saturating_sub(take_days);
    let rows = &daily_totals[start..];
    let total_tokens = rows.iter().map(|row| row.text_total_tokens).sum::<i64>();
    let total_turns = rows.iter().map(|row| row.turns).sum::<i64>();
    let days = rows.len();

    TrendWindowSummary {
        window_key: window_key.to_string(),
        label: label.to_string(),
        days,
        first_date: rows.first().map(|row| row.usage_date.clone()),
        last_date: rows.last().map(|row| row.usage_date.clone()),
        total_tokens,
        total_turns,
        avg_tokens_per_day: average(total_tokens, days),
        avg_turns_per_day: average(total_turns, days),
    }
}

fn project_quota_window(
    window: &ReportUsageWindow,
    daily_totals: &[ReportDailyUsageTotal],
    active_daily_burn_tokens: Option<f64>,
    active_daily_burn_sample_days: usize,
    now_ms: i64,
) -> QuotaDepletionProjection {
    let used_percent = window.used_percent.map(clamp_percent);
    let remaining_percent = used_percent.map(|value| (100.0 - value).clamp(0.0, 100.0));
    let days_until_reset = window
        .reset_at_ms
        .map(|reset_at_ms| ((reset_at_ms - now_ms).max(0) as f64) / DAY_MS);

    let used_tokens = estimate_window_used_tokens(window, daily_totals);
    let mut projection = QuotaDepletionProjection {
        window_key: window.window_key.clone(),
        used_percent,
        remaining_percent,
        reset_at_ms: window.reset_at_ms,
        limit_window_seconds: window.limit_window_seconds,
        used_tokens,
        total_quota_tokens: None,
        remaining_tokens: None,
        daily_burn_tokens: active_daily_burn_tokens,
        days_until_empty: None,
        projected_empty_at_ms: None,
        days_until_reset,
        projected_tokens_until_reset: days_until_reset
            .zip(active_daily_burn_tokens)
            .map(|(days, burn)| days * burn),
        status: "insufficient_data".to_string(),
        confidence: "low".to_string(),
        source: "api_percent_and_daily_rows".to_string(),
        warning: None,
    };

    if window
        .limit_window_seconds
        .map(|seconds| seconds < DAY_SECONDS)
        .unwrap_or(false)
    {
        projection.source = "daily_rows_too_coarse".to_string();
        projection.warning = Some(
            "This quota window is shorter than one day, so daily rows cannot estimate token depletion."
                .to_string(),
        );
        return projection;
    }

    let Some(used_percent) = used_percent.filter(|value| *value > 0.0) else {
        projection.warning = Some(
            "Quota used_percent is missing or zero, so total token quota cannot be inferred."
                .to_string(),
        );
        return projection;
    };
    let Some(used_tokens) = used_tokens.filter(|value| *value > 0) else {
        projection.warning =
            Some("No daily token rows matched this quota window interval.".to_string());
        return projection;
    };
    let Some(daily_burn_tokens) = active_daily_burn_tokens.filter(|value| *value > 0.0) else {
        projection.warning = Some(
            "Daily burn rate is unavailable, so depletion time cannot be projected.".to_string(),
        );
        return projection;
    };

    let total_quota_tokens = used_tokens as f64 / (used_percent / 100.0);
    let remaining_tokens = (total_quota_tokens - used_tokens as f64).max(0.0);
    let days_until_empty = remaining_tokens / daily_burn_tokens;
    projection.total_quota_tokens = Some(total_quota_tokens);
    projection.remaining_tokens = Some(remaining_tokens);
    projection.days_until_empty = Some(days_until_empty);
    projection.projected_empty_at_ms = Some(now_ms + (days_until_empty * DAY_MS).round() as i64);
    projection.status = depletion_status(remaining_tokens, days_until_empty, days_until_reset);
    projection.confidence = if active_daily_burn_sample_days >= RECENT_FAST_DAYS {
        "medium".to_string()
    } else {
        "low".to_string()
    };
    projection
}

fn estimate_window_used_tokens(
    window: &ReportUsageWindow,
    daily_totals: &[ReportDailyUsageTotal],
) -> Option<i64> {
    let reset_at_ms = window.reset_at_ms?;
    let limit_window_seconds = window.limit_window_seconds?;
    if limit_window_seconds < DAY_SECONDS {
        return None;
    }

    let start_ms = reset_at_ms - limit_window_seconds * 1000;
    Some(
        daily_totals
            .iter()
            .filter(|row| {
                metrics::date_to_epoch_ms(&row.usage_date)
                    .map(|day_ms| day_ms >= start_ms && day_ms < reset_at_ms)
                    .unwrap_or(false)
            })
            .map(|row| row.text_total_tokens)
            .sum::<i64>(),
    )
}

fn depletion_status(
    remaining_tokens: f64,
    days_until_empty: f64,
    days_until_reset: Option<f64>,
) -> String {
    if remaining_tokens <= 0.0 {
        return "depleted".to_string();
    }
    if let Some(days_until_reset) = days_until_reset {
        if days_until_empty <= days_until_reset {
            return "may_deplete_before_reset".to_string();
        }
        return "likely_safe_until_reset".to_string();
    }
    "projected".to_string()
}

fn average(total: i64, days: usize) -> Option<f64> {
    if days == 0 {
        None
    } else {
        Some(total as f64 / days as f64)
    }
}

fn clamp_percent(value: f64) -> f64 {
    value.clamp(0.0, 100.0)
}

fn warning(warning_key: &str, message: &str) -> UsageTrendWarning {
    UsageTrendWarning {
        warning_key: warning_key.to_string(),
        message: message.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_weekly_depletion_projection_from_daily_rows() {
        let now_ms = metrics::date_to_epoch_ms("2026-06-18").expect("test date");
        let reset_at_ms = metrics::date_to_epoch_ms("2026-06-22").expect("test date");
        let daily_totals = vec![
            daily_total("2026-06-16", 1_000, 10),
            daily_total("2026-06-17", 1_000, 10),
        ];
        let windows = vec![usage_window(
            "secondary",
            Some(50.0),
            Some(604_800),
            Some(reset_at_ms),
        )];

        let trends = build_usage_trends(&daily_totals, &windows, now_ms);
        let projection = &trends.quota_projections[0];

        assert_eq!(trends.active_daily_burn_tokens, Some(1_000.0));
        assert_eq!(projection.used_tokens, Some(2_000));
        assert_eq!(projection.total_quota_tokens, Some(4_000.0));
        assert_eq!(projection.remaining_tokens, Some(2_000.0));
        assert_eq!(projection.days_until_empty, Some(2.0));
        assert_eq!(projection.status, "may_deplete_before_reset");
    }

    #[test]
    fn marks_subday_windows_as_too_coarse_for_daily_projection() {
        let now_ms = metrics::date_to_epoch_ms("2026-06-18").expect("test date");
        let windows = vec![usage_window(
            "primary",
            Some(25.0),
            Some(18_000),
            Some(now_ms + 18_000_000),
        )];

        let trends = build_usage_trends(&[daily_total("2026-06-18", 500, 5)], &windows, now_ms);
        let projection = &trends.quota_projections[0];

        assert_eq!(projection.source, "daily_rows_too_coarse");
        assert_eq!(projection.remaining_tokens, None);
        assert!(projection.warning.is_some());
    }

    fn daily_total(date: &str, total_tokens: i64, turns: i64) -> ReportDailyUsageTotal {
        ReportDailyUsageTotal {
            usage_date: date.to_string(),
            source_snapshot_id: format!("snapshot-{date}"),
            source_collected_at_ms: metrics::date_to_epoch_ms(date).unwrap_or_default(),
            users: 1,
            threads: 1,
            turns,
            credits: 1.0,
            uncached_text_input_tokens: total_tokens,
            cached_text_input_tokens: 0,
            text_output_tokens: 0,
            text_total_tokens: total_tokens,
        }
    }

    fn usage_window(
        window_key: &str,
        used_percent: Option<f64>,
        limit_window_seconds: Option<i64>,
        reset_at_ms: Option<i64>,
    ) -> ReportUsageWindow {
        ReportUsageWindow {
            source_snapshot_id: "snapshot-window".to_string(),
            source_collected_at_ms: reset_at_ms.unwrap_or_default(),
            window_key: window_key.to_string(),
            used_percent,
            limit_window_seconds,
            reset_at: None,
            reset_at_ms,
            reset_after_seconds: None,
            parser_version: 1,
        }
    }
}
