use chrono::{Duration, Local, NaiveDate};

use crate::storage::DailyUsageHistoryBounds;

pub(crate) const DAILY_WORKSPACE_MAX_RANGE_DAYS: i64 = 364;
pub(crate) const DAILY_WORKSPACE_INCREMENTAL_REFRESH_DAYS: i64 = 5;
pub(crate) const DAILY_WORKSPACE_CACHE_TTL_MS: i64 = 8 * 60 * 60 * 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DailyWorkspaceUsageRangeMode {
    InitialBackfill,
    IncrementalCatchUp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DailyWorkspaceUsageDateRange {
    pub start_date: String,
    pub end_date: String,
    pub mode: DailyWorkspaceUsageRangeMode,
}

pub(crate) fn daily_workspace_usage_date_range(
    bounds: Option<&DailyUsageHistoryBounds>,
) -> DailyWorkspaceUsageDateRange {
    daily_workspace_usage_date_range_for_today(bounds, Local::now().date_naive())
}

pub(crate) fn daily_workspace_usage_date_range_for_today(
    bounds: Option<&DailyUsageHistoryBounds>,
    today: NaiveDate,
) -> DailyWorkspaceUsageDateRange {
    // Probed on 2026-06-18:
    // - daily_workspace_usage accepts start_date/end_date, not start/end.
    // - The server rejects a 365-day date diff, so we cap requests at 364 days.
    // - end_date behaves as an exclusive upper bound for completed daily rows.
    let end = today;
    let max_start = end - Duration::days(DAILY_WORKSPACE_MAX_RANGE_DAYS);

    let (start, mode) = match bounds {
        Some(bounds) if bounds.row_count > 0 => {
            let refresh_start = end - Duration::days(DAILY_WORKSPACE_INCREMENTAL_REFRESH_DAYS);
            let catch_up_start = bounds
                .latest_usage_date
                .as_deref()
                .and_then(parse_usage_date)
                .map(|latest| latest - Duration::days(1))
                .unwrap_or(refresh_start);
            let desired_start = catch_up_start.min(refresh_start);
            (
                desired_start.max(max_start),
                DailyWorkspaceUsageRangeMode::IncrementalCatchUp,
            )
        }
        _ => (max_start, DailyWorkspaceUsageRangeMode::InitialBackfill),
    };

    DailyWorkspaceUsageDateRange {
        start_date: format_usage_date(start.min(end - Duration::days(1))),
        end_date: format_usage_date(end),
        mode,
    }
}

fn parse_usage_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()
}

fn format_usage_date(value: NaiveDate) -> String {
    value.format("%Y-%m-%d").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(value: &str) -> NaiveDate {
        NaiveDate::parse_from_str(value, "%Y-%m-%d").expect("valid date")
    }

    #[test]
    fn plans_max_backfill_without_local_daily_history() {
        let range = daily_workspace_usage_date_range_for_today(None, date("2026-06-18"));

        assert_eq!(range.mode, DailyWorkspaceUsageRangeMode::InitialBackfill);
        assert_eq!(range.start_date, "2025-06-19");
        assert_eq!(range.end_date, "2026-06-18");
    }

    #[test]
    fn plans_short_refresh_when_history_is_current() {
        let bounds = DailyUsageHistoryBounds {
            row_count: 42,
            first_usage_date: Some("2026-05-01".to_string()),
            latest_usage_date: Some("2026-06-17".to_string()),
        };

        let range = daily_workspace_usage_date_range_for_today(Some(&bounds), date("2026-06-18"));

        assert_eq!(range.mode, DailyWorkspaceUsageRangeMode::IncrementalCatchUp);
        assert_eq!(range.start_date, "2026-06-13");
        assert_eq!(range.end_date, "2026-06-18");
    }

    #[test]
    fn widens_incremental_range_to_cover_collection_gaps() {
        let bounds = DailyUsageHistoryBounds {
            row_count: 42,
            first_usage_date: Some("2026-03-01".to_string()),
            latest_usage_date: Some("2026-05-01".to_string()),
        };

        let range = daily_workspace_usage_date_range_for_today(Some(&bounds), date("2026-06-18"));

        assert_eq!(range.mode, DailyWorkspaceUsageRangeMode::IncrementalCatchUp);
        assert_eq!(range.start_date, "2026-04-30");
        assert_eq!(range.end_date, "2026-06-18");
    }

    #[test]
    fn clamps_large_collection_gap_to_server_range_limit() {
        let bounds = DailyUsageHistoryBounds {
            row_count: 42,
            first_usage_date: Some("2024-01-01".to_string()),
            latest_usage_date: Some("2024-02-01".to_string()),
        };

        let range = daily_workspace_usage_date_range_for_today(Some(&bounds), date("2026-06-18"));

        assert_eq!(range.mode, DailyWorkspaceUsageRangeMode::IncrementalCatchUp);
        assert_eq!(range.start_date, "2025-06-19");
        assert_eq!(range.end_date, "2026-06-18");
    }
}
