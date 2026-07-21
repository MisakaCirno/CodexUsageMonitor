use std::collections::BTreeMap;

use serde::Serialize;

use crate::{metrics::QuotaWindowEstimate, storage::ReportUsageWindow, tray::UsageSummary};

const FIVE_HOURS_SECONDS: i64 = 18_000;
const SEVEN_DAYS_SECONDS: i64 = 604_800;
const RESET_TIME_JITTER_MS: i64 = 2 * 60 * 1000;
const SCHEDULE_TOLERANCE_MS: i64 = 15 * 60 * 1000;
const RECENT_DATA_MS: i64 = 30 * 60 * 1000;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QuotaResetEvent {
    pub window_key: String,
    pub kind: String,
    pub confidence: String,
    pub detected_at_ms: i64,
    pub effective_at_ms: Option<i64>,
    pub occurred_after_ms: i64,
    pub occurred_before_ms: i64,
    pub previous_reset_at_ms: i64,
    pub next_reset_at_ms: i64,
    pub previous_used_percent: Option<f64>,
    pub current_used_percent: Option<f64>,
    pub explanation: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MiniQuotaWindow {
    pub window_key: String,
    pub label: String,
    pub used_percent: Option<f64>,
    pub remaining_percent: Option<f64>,
    pub reset_at_ms: Option<i64>,
    pub collected_at_ms: Option<i64>,
    pub availability: String,
    pub last_reset: Option<QuotaResetEvent>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MiniUsageSummary {
    pub queried_at_ms: Option<i64>,
    pub success: bool,
    pub stale: bool,
    pub quota_mode: String,
    pub windows: Vec<MiniQuotaWindow>,
    pub error: Option<String>,
}

pub fn detect_reset_events(rows: &[ReportUsageWindow]) -> Vec<QuotaResetEvent> {
    let mut streams = BTreeMap::<i64, BTreeMap<i64, &ReportUsageWindow>>::new();
    for row in rows {
        let Some(window_seconds) = normalized_window_seconds(row) else {
            continue;
        };
        streams
            .entry(window_seconds)
            .or_default()
            .insert(row.source_collected_at_ms, row);
    }

    let mut events = Vec::new();
    for (window_seconds, samples) in streams {
        let ordered = samples.values().copied().collect::<Vec<_>>();
        for pair in ordered.windows(2) {
            if let Some(event) = detect_pair(window_seconds, pair[0], pair[1]) {
                events.push(event);
            }
        }
    }

    mark_combined_early_resets(&mut events);
    events.sort_by_key(|event| (event.detected_at_ms, event.window_key.clone()));
    events
}

pub fn build_mini_usage(
    history: &[ReportUsageWindow],
    live: Option<&UsageSummary>,
    now_ms: i64,
    storage_error: Option<String>,
) -> MiniUsageSummary {
    let reset_events = detect_reset_events(history);
    let mut latest = BTreeMap::<i64, &ReportUsageWindow>::new();
    for row in history {
        let Some(window_seconds) = normalized_window_seconds(row) else {
            continue;
        };
        latest
            .entry(window_seconds)
            .and_modify(|current| {
                if row.source_collected_at_ms > current.source_collected_at_ms {
                    *current = row;
                }
            })
            .or_insert(row);
    }

    let latest_history_at_ms = history.iter().map(|row| row.source_collected_at_ms).max();
    let has_live_five_hour =
        live.is_some_and(|summary| latest_live_window(summary, FIVE_HOURS_SECONDS).is_some());
    let has_live_seven_day =
        live.is_some_and(|summary| latest_live_window(summary, SEVEN_DAYS_SECONDS).is_some());
    let live_has_quota_windows = has_live_five_hour || has_live_seven_day;
    let live_is_authoritative = live_has_quota_windows
        && live.is_some_and(|summary| {
            latest_history_at_ms
                .map(|history_at_ms| summary.queried_at_ms >= history_at_ms)
                .unwrap_or(true)
        });
    let has_latest_history_window = |window_seconds| {
        latest_history_at_ms.is_some_and(|latest_at_ms| {
            history.iter().any(|row| {
                row.source_collected_at_ms == latest_at_ms
                    && normalized_window_seconds(row) == Some(window_seconds)
            })
        })
    };
    let has_five_hour = if live_is_authoritative {
        has_live_five_hour
    } else {
        has_latest_history_window(FIVE_HOURS_SECONDS)
    };
    let has_seven_day = if live_is_authoritative {
        has_live_seven_day
    } else {
        has_latest_history_window(SEVEN_DAYS_SECONDS)
    };
    let quota_mode = if has_seven_day && !has_five_hour {
        "weekly_only"
    } else if has_five_hour || has_seven_day {
        "standard"
    } else {
        "unknown"
    };

    let windows = [FIVE_HOURS_SECONDS, SEVEN_DAYS_SECONDS]
        .into_iter()
        .map(|window_seconds| {
            let temporarily_unavailable =
                quota_mode == "weekly_only" && window_seconds == FIVE_HOURS_SECONDS;
            let cached = latest.get(&window_seconds).copied();
            let live_window = live.and_then(|summary| latest_live_window(summary, window_seconds));
            let live_is_newer = match (live, live_window, cached) {
                (Some(summary), Some(_), Some(row)) => {
                    summary.queried_at_ms >= row.source_collected_at_ms
                }
                (Some(_), Some(_), None) => true,
                _ => false,
            };
            let used_percent = if temporarily_unavailable {
                None
            } else if live_is_newer {
                live_window.and_then(|window| window.used_percent)
            } else {
                cached.and_then(|row| row.used_percent)
            };
            let remaining_percent = if temporarily_unavailable {
                None
            } else if live_is_newer {
                live_window.and_then(|window| window.remaining_percent)
            } else {
                used_percent.map(|value| (100.0 - value).clamp(0.0, 100.0))
            };
            let reset_at_ms = if temporarily_unavailable {
                None
            } else if live_is_newer {
                live_window.and_then(|window| window.reset_at_ms)
            } else {
                cached.and_then(|row| row.reset_at_ms)
            };
            let collected_at_ms = if live_is_newer {
                live.map(|summary| summary.queried_at_ms)
            } else {
                cached.map(|row| row.source_collected_at_ms)
            };
            let key = window_key(window_seconds);

            MiniQuotaWindow {
                window_key: key.to_string(),
                label: window_label(window_seconds).to_string(),
                used_percent,
                remaining_percent,
                reset_at_ms,
                collected_at_ms: if temporarily_unavailable {
                    live.map(|summary| summary.queried_at_ms)
                        .or(latest_history_at_ms)
                } else {
                    collected_at_ms
                },
                availability: if temporarily_unavailable {
                    "temporarily_unavailable"
                } else if remaining_percent.is_some() {
                    "available"
                } else {
                    "unknown"
                }
                .to_string(),
                last_reset: reset_events
                    .iter()
                    .rev()
                    .find(|event| event.window_key == key)
                    .cloned(),
            }
        })
        .collect::<Vec<_>>();

    let queried_at_ms = windows
        .iter()
        .filter_map(|window| window.collected_at_ms)
        .max();
    let has_data = windows
        .iter()
        .any(|window| window.remaining_percent.is_some());
    let live_success = live.map(|summary| summary.success).unwrap_or(true);
    let error = live
        .and_then(|summary| summary.error.clone())
        .or(storage_error);

    MiniUsageSummary {
        queried_at_ms,
        success: has_data && live_success,
        stale: queried_at_ms.is_none_or(|queried_at_ms| now_ms - queried_at_ms > RECENT_DATA_MS),
        quota_mode: quota_mode.to_string(),
        windows,
        error,
    }
}

fn detect_pair(
    window_seconds: i64,
    previous: &ReportUsageWindow,
    current: &ReportUsageWindow,
) -> Option<QuotaResetEvent> {
    let previous_reset_at_ms = previous.reset_at_ms?;
    let next_reset_at_ms = current.reset_at_ms?;
    if next_reset_at_ms - previous_reset_at_ms <= RESET_TIME_JITTER_MS {
        return None;
    }

    let previous_used = previous.used_percent;
    let current_used = current.used_percent;
    if is_idle_drift(previous_used, current_used) {
        return None;
    }

    let scheduled = current.source_collected_at_ms >= previous_reset_at_ms - SCHEDULE_TOLERANCE_MS;
    let used_drop = percentage_drop(previous_used, current_used);
    if !scheduled && used_drop < 5.0 {
        return None;
    }

    let kind = if scheduled {
        "scheduled"
    } else {
        "early_unknown"
    };
    let confidence = if scheduled
        && current.source_collected_at_ms - previous.source_collected_at_ms <= 30 * 60 * 1000
    {
        "high"
    } else {
        "medium"
    };
    let explanation = if scheduled {
        "采样跨过接口预告的 reset_at，且下一窗口的 reset_at 已向后推进。"
    } else {
        "在接口预告的 reset_at 之前额度明显回落，并生成了新的重置时间；来源可能是主动重置或官方补偿。"
    };

    Some(QuotaResetEvent {
        window_key: window_key(window_seconds).to_string(),
        kind: kind.to_string(),
        confidence: confidence.to_string(),
        detected_at_ms: current.source_collected_at_ms,
        effective_at_ms: scheduled.then_some(previous_reset_at_ms),
        occurred_after_ms: previous.source_collected_at_ms,
        occurred_before_ms: current.source_collected_at_ms,
        previous_reset_at_ms,
        next_reset_at_ms,
        previous_used_percent: previous_used,
        current_used_percent: current_used,
        explanation: explanation.to_string(),
    })
}

fn mark_combined_early_resets(events: &mut [QuotaResetEvent]) {
    let mut grouped = BTreeMap::<i64, Vec<usize>>::new();
    for (index, event) in events.iter().enumerate() {
        grouped.entry(event.detected_at_ms).or_default().push(index);
    }

    for indexes in grouped.values() {
        let has_early_weekly = indexes.iter().any(|index| {
            let event = &events[*index];
            event.window_key == "7d" && event.kind == "early_unknown"
        });
        let has_five_hour = indexes
            .iter()
            .any(|index| events[*index].window_key == "5h");
        if !has_early_weekly || !has_five_hour {
            continue;
        }

        for index in indexes {
            let event = &mut events[*index];
            event.kind = "manual_or_compensation".to_string();
            event.confidence = "high".to_string();
            event.effective_at_ms = None;
            event.explanation = "5h 与 7d 在同一次采样中提前回落并同时改写 reset_at，符合主动重置或官方补偿重置特征。".to_string();
        }
    }
}

fn normalized_window_seconds(row: &ReportUsageWindow) -> Option<i64> {
    match row.limit_window_seconds {
        Some(FIVE_HOURS_SECONDS) => Some(FIVE_HOURS_SECONDS),
        Some(SEVEN_DAYS_SECONDS) => Some(SEVEN_DAYS_SECONDS),
        _ => None,
    }
}

fn latest_live_window(summary: &UsageSummary, window_seconds: i64) -> Option<&QuotaWindowEstimate> {
    summary.windows.iter().find(|window| {
        window.limit_window_seconds == Some(window_seconds)
            || (window.limit_window_seconds.is_none()
                && ((window_seconds == FIVE_HOURS_SECONDS && window.window_key == "primary")
                    || (window_seconds == SEVEN_DAYS_SECONDS && window.window_key == "secondary")))
    })
}

fn is_idle_drift(previous_used: Option<f64>, current_used: Option<f64>) -> bool {
    previous_used.is_some_and(|value| value <= 0.1)
        && current_used.is_some_and(|value| value <= 0.1)
}

fn percentage_drop(previous_used: Option<f64>, current_used: Option<f64>) -> f64 {
    match (previous_used, current_used) {
        (Some(previous), Some(current)) => previous - current,
        _ => 0.0,
    }
}

fn window_key(window_seconds: i64) -> &'static str {
    if window_seconds == FIVE_HOURS_SECONDS {
        "5h"
    } else {
        "7d"
    }
}

fn window_label(window_seconds: i64) -> &'static str {
    if window_seconds == FIVE_HOURS_SECONDS {
        "5 小时"
    } else {
        "7 天"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_scheduled_reset_after_advertised_time() {
        let rows = vec![
            row("a", 1_000, FIVE_HOURS_SECONDS, 66.0, 2_000),
            row("b", 2_100, FIVE_HOURS_SECONDS, 0.0, 20_000_000),
        ];

        let events = detect_reset_events(&rows);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, "scheduled");
        assert_eq!(events[0].effective_at_ms, Some(2_000));
    }

    #[test]
    fn ignores_zero_usage_idle_window_drift() {
        let rows = vec![
            row("a", 1_000, FIVE_HOURS_SECONDS, 0.0, 20_000_000),
            row("b", 601_000, FIVE_HOURS_SECONDS, 0.0, 20_600_000),
        ];

        assert!(detect_reset_events(&rows).is_empty());
    }

    #[test]
    fn marks_simultaneous_early_windows_as_manual_or_compensation() {
        let rows = vec![
            row("a", 1_000, FIVE_HOURS_SECONDS, 70.0, 40_000_000),
            row("a", 1_000, SEVEN_DAYS_SECONDS, 40.0, 700_000_000),
            row("b", 2_000, FIVE_HOURS_SECONDS, 0.0, 50_000_000),
            row("b", 2_000, SEVEN_DAYS_SECONDS, 0.0, 710_000_000),
        ];

        let events = detect_reset_events(&rows);
        assert_eq!(events.len(), 2);
        assert!(events
            .iter()
            .all(|event| event.kind == "manual_or_compensation"));
    }

    #[test]
    fn marks_missing_latest_five_hour_window_as_temporarily_unavailable() {
        let rows = vec![
            row("a", 1_000, FIVE_HOURS_SECONDS, 21.0, 20_000_000),
            row("a", 1_000, SEVEN_DAYS_SECONDS, 54.0, 700_000_000),
            row("b", 2_000, SEVEN_DAYS_SECONDS, 58.0, 700_000_000),
        ];

        let summary = build_mini_usage(&rows, None, 2_000, None);
        let five_hour = summary
            .windows
            .iter()
            .find(|window| window.window_key == "5h")
            .expect("5h placeholder");
        let seven_day = summary
            .windows
            .iter()
            .find(|window| window.window_key == "7d")
            .expect("7d window");

        assert_eq!(summary.quota_mode, "weekly_only");
        assert_eq!(five_hour.availability, "temporarily_unavailable");
        assert_eq!(five_hour.remaining_percent, None);
        assert_eq!(seven_day.availability, "available");
        assert_eq!(seven_day.remaining_percent, Some(42.0));
    }

    #[test]
    fn keeps_cached_quota_when_newer_live_request_has_no_windows() {
        let rows = vec![row("cached", 2_000, SEVEN_DAYS_SECONDS, 58.0, 700_000_000)];
        let live = UsageSummary {
            queried_at_ms: 3_000,
            success: false,
            primary_remaining_percent: None,
            secondary_remaining_percent: None,
            alert_count: 0,
            confidence: "low".to_string(),
            windows: Vec::new(),
            error: Some("network error".to_string()),
        };

        let summary = build_mini_usage(&rows, Some(&live), 3_000, None);
        let seven_day = summary
            .windows
            .iter()
            .find(|window| window.window_key == "7d")
            .expect("cached 7d window");

        assert_eq!(summary.quota_mode, "weekly_only");
        assert_eq!(seven_day.availability, "available");
        assert_eq!(seven_day.remaining_percent, Some(42.0));
        assert_eq!(seven_day.collected_at_ms, Some(2_000));
    }

    fn row(
        snapshot: &str,
        collected_at_ms: i64,
        window_seconds: i64,
        used_percent: f64,
        reset_at_ms: i64,
    ) -> ReportUsageWindow {
        ReportUsageWindow {
            source_snapshot_id: snapshot.to_string(),
            source_collected_at_ms: collected_at_ms,
            window_key: if window_seconds == FIVE_HOURS_SECONDS {
                "primary"
            } else {
                "secondary"
            }
            .to_string(),
            used_percent: Some(used_percent),
            limit_window_seconds: Some(window_seconds),
            reset_at: None,
            reset_at_ms: Some(reset_at_ms),
            reset_after_seconds: None,
            parser_version: 1,
        }
    }
}
