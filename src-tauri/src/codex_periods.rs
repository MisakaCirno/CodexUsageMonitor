//! Immutable period boundaries captured before a local-log scan.
use crate::{
    credentials,
    quota_resets::{self, MiniQuotaWindow, MiniUsageSummary},
    settings::AppSettings,
    storage,
    subscription::{self, ManualSubscriptionInfo},
    tray::UsageSummary,
};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsagePeriod {
    pub key: String,
    pub label: String,
    /// active / unavailable / expired / disabled
    pub status: String,
    /// derived / sample_interval / date / calibrated
    pub precision: String,
    /// The latest possible start: usage from here is definitely inside the period.
    pub start_at_ms: Option<i64>,
    /// For an observed early reset, events in [earliest, start) are uncertain.
    pub earliest_start_at_ms: Option<i64>,
    pub end_at_ms: Option<i64>,
    pub counted_until_ms: i64,
    pub observed_at_ms: Option<i64>,
    pub remaining_percent: Option<f64>,
    pub notes: Vec<String>,
}

impl UsagePeriod {
    fn empty(key: &str, label: &str, as_of_ms: i64) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            status: "unavailable".into(),
            precision: "derived".into(),
            start_at_ms: None,
            earliest_start_at_ms: None,
            end_at_ms: None,
            counted_until_ms: as_of_ms,
            observed_at_ms: None,
            remaining_percent: None,
            notes: vec![],
        }
    }

    pub fn range(&self) -> Option<(i64, i64)> {
        if self.status != "active" {
            return None;
        }
        let start = self.start_at_ms?;
        let end = self.end_at_ms?.min(self.counted_until_ms);
        (start <= end).then_some((start, end))
    }

    pub fn uncertain_range(&self) -> Option<(i64, i64)> {
        let (start, end) = self.range()?;
        let earliest = self.earliest_start_at_ms?;
        (earliest < start).then_some((earliest, start.min(end)))
    }
}

pub fn load(
    db_path: &Path,
    settings: &AppSettings,
    live: Option<&UsageSummary>,
    as_of_ms: i64,
) -> Vec<UsagePeriod> {
    let account = credentials::read_codex_credentials(settings).account_id;
    // Without an account, do not fall back to the unscoped historical stream.
    let history = account
        .as_deref()
        .map(|id| {
            storage::list_usage_window_history_scoped(
                db_path,
                50_000,
                None,
                Some(as_of_ms),
                Some(id),
            )
        })
        .transpose();
    let (history, error) = match history {
        Ok(history) => (history.unwrap_or_default(), None),
        Err(error) => (vec![], Some(error)),
    };
    let mini = quota_resets::build_mini_usage(&history, live, as_of_ms, error);
    let manual = subscription::manual_subscription_info(
        &settings.manual_subscription.raw_text,
        &settings.manual_subscription.chatgpt_plan,
        &settings.manual_subscription.billing_period,
        &settings.manual_subscription.renewal_or_expiration_date,
        settings.manual_subscription.renewal_or_expiration_at_ms,
    );
    let saved = manual
        .as_ref()
        .and_then(|m| {
            m.renewal_or_expiration_at_ms
                .or(m.renewal_or_expiration_date_ms)
        })
        .map(|end| {
            storage::open_database(db_path)
                .and_then(|db| storage::query_subscription_period_by_end(&db, end))
        })
        .transpose();
    let mut subscription_period = match saved {
        Ok(saved) => resolve_subscription(manual.as_ref(), saved.flatten().as_ref(), as_of_ms),
        Err(_) => {
            let mut period = resolve_subscription(manual.as_ref(), None, as_of_ms);
            period
                .notes
                .push("未能读取已校准周期，暂按订阅设置推导。".into());
            period
        }
    };
    subscription_period
        .notes
        .push("沿用当前订阅设置；本机日志未按登录账号拆分。".into());
    vec![
        resolve_quota(&mini, "5h", 18_000_000, as_of_ms),
        resolve_quota(&mini, "7d", 604_800_000, as_of_ms),
        subscription_period,
    ]
}

fn resolve_quota(
    mini: &MiniUsageSummary,
    key: &str,
    duration_ms: i64,
    as_of_ms: i64,
) -> UsagePeriod {
    let mut period = UsagePeriod::empty(key, &format!("当前 {key}"), as_of_ms);
    if key == "5h" && mini.quota_mode == "weekly_only" {
        period.status = "disabled".into();
        return period;
    }
    let Some(window) = mini.windows.iter().find(|w| w.window_key == key) else {
        period.notes.push("尚未取得额度窗口，请先刷新额度。".into());
        return period;
    };
    period.observed_at_ms = window.collected_at_ms;
    period.remaining_percent = window.remaining_percent;
    if let Some(error) = &mini.error {
        period.notes.push(format!("额度采集提示：{error}"));
    }
    if window
        .collected_at_ms
        .is_none_or(|at| as_of_ms.saturating_sub(at) > 30 * 60_000)
    {
        period
            .notes
            .push("额度采样超过 30 分钟，周期边界可能需要刷新。".into());
    }
    let Some(end) = window.reset_at_ms else {
        period
            .notes
            .push("未取得重置时间，暂不能确定当前周期。".into());
        return period;
    };
    period.end_at_ms = Some(end);
    let Some(start) = end.checked_sub(duration_ms) else {
        return period;
    };
    period.start_at_ms = Some(start);
    if end <= as_of_ms {
        period.status = "expired".into();
        period
            .notes
            .push("已超过上次预告的重置时间，等待刷新当前窗口。".into());
        return period;
    }
    if start > as_of_ms {
        period
            .notes
            .push("推导出的窗口尚未开始，请刷新额度。".into());
        return period;
    }
    period.status = "active".into();
    period.notes.push("按重置时间减去窗口时长推导起点。".into());
    apply_early_reset(&mut period, window, as_of_ms);
    period
}

fn apply_early_reset(period: &mut UsagePeriod, window: &MiniQuotaWindow, as_of_ms: i64) {
    let Some(reset) = &window.last_reset else {
        return;
    };
    // A reset from a previous window (or unrelated history) must not move this start.
    if period
        .end_at_ms
        .is_none_or(|end| end.abs_diff(reset.next_reset_at_ms) > 120_000)
        || reset.kind == "scheduled"
    {
        return;
    }
    if reset.occurred_after_ms >= reset.occurred_before_ms || reset.occurred_before_ms > as_of_ms {
        return;
    }
    period.precision = "sample_interval".into();
    period.earliest_start_at_ms = Some(reset.occurred_after_ms);
    period.start_at_ms = Some(reset.occurred_before_ms);
    period.notes.retain(|note| !note.starts_with("按重置时间"));
    period
        .notes
        .push("检测到提前重置；两次采样之间的用量单列为边界待确认，未加入确定用量。".into());
}

fn resolve_subscription(
    manual: Option<&ManualSubscriptionInfo>,
    saved: Option<&storage::SubscriptionPeriodRecord>,
    as_of_ms: i64,
) -> UsagePeriod {
    let mut period = UsagePeriod::empty("subscription", "当前订阅周期", as_of_ms);
    let Some(manual) = manual else {
        period
            .notes
            .push("请在设置中填写订阅周期及续订日期。".into());
        return period;
    };
    let Some(api_end) = manual
        .renewal_or_expiration_at_ms
        .or(manual.renewal_or_expiration_date_ms)
    else {
        period.notes.push("订阅设置缺少到期时间。".into());
        return period;
    };
    // Match the current settings, never just choose the largest date in history.
    let saved = saved.filter(|s| s.api_period_end_at_ms == api_end);
    let billing = manual.billing_period.as_deref().unwrap_or("monthly");
    let start = saved
        .map(|s| s.effective_period_start_at_ms)
        .or_else(|| subscription::subscription_period_start_at_ms(api_end, billing));
    let end = saved
        .map(|s| s.effective_period_end_at_ms)
        .unwrap_or(api_end);
    period.start_at_ms = start;
    period.end_at_ms = Some(end);
    period.observed_at_ms = saved.map(|s| s.last_observed_at_ms);
    period.precision = if manual.renewal_or_expiration_at_ms.is_none() {
        "date"
    } else if saved.is_some() {
        "calibrated"
    } else {
        "derived"
    }
    .into();
    if period.precision == "date" {
        period
            .notes
            .push("订阅只提供日期，周期起止按日期解释，边界未精确到具体时刻。".into());
    }
    if saved.is_none_or(|s| s.calibration_status != "confirmed") {
        period.notes.push("当前订阅周期尚待下一次续订校准。".into());
    }
    if end > api_end {
        period.notes.push("已包含现有订阅记录校准的缓冲期。".into());
    }
    if end <= as_of_ms {
        period.status = "expired".into();
        period
            .notes
            .push("记录的订阅周期已结束，请更新订阅或刷新可用性校准。".into());
    } else if start.is_some_and(|s| s <= as_of_ms && s < end) {
        period.status = "active".into();
    } else {
        period.notes.push("订阅周期起点不可用或尚未开始。".into());
    }
    period
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mini(end: i64) -> MiniUsageSummary {
        MiniUsageSummary {
            queried_at_ms: Some(100),
            success: true,
            stale: false,
            quota_mode: "standard".into(),
            error: None,
            windows: vec![MiniQuotaWindow {
                window_key: "5h".into(),
                label: "5h".into(),
                used_percent: Some(20.0),
                remaining_percent: Some(80.0),
                reset_at_ms: Some(end),
                collected_at_ms: Some(100),
                availability: "available".into(),
                last_reset: None,
            }],
        }
    }
    #[test]
    fn quota_uses_current_window_not_lookback_and_expires() {
        let m = mini(18_001_000);
        let p = resolve_quota(&m, "5h", 18_000_000, 5000);
        assert_eq!(p.range(), Some((1000, 5000)));
        assert_eq!(
            resolve_quota(&m, "5h", 18_000_000, 18_001_000).status,
            "expired"
        );
        assert!(resolve_quota(&m, "5h", 18_000_000, 0).range().is_none());
        let mut m = m;
        m.quota_mode = "weekly_only".into();
        assert_eq!(resolve_quota(&m, "5h", 18_000_000, 5000).status, "disabled");
    }
    #[test]
    fn early_reset_separates_uncertainty_and_ignores_other_windows() {
        let mut m = mini(18_001_000);
        m.windows[0].last_reset = Some(quota_resets::QuotaResetEvent {
            window_key: "5h".into(),
            kind: "manual_or_compensation".into(),
            confidence: "high".into(),
            detected_at_ms: 3000,
            effective_at_ms: None,
            occurred_after_ms: 2000,
            occurred_before_ms: 3000,
            previous_reset_at_ms: 10000,
            next_reset_at_ms: 18_001_000,
            previous_used_percent: Some(90.0),
            current_used_percent: Some(0.0),
            explanation: String::new(),
        });
        let p = resolve_quota(&m, "5h", 18_000_000, 5000);
        assert_eq!(p.range(), Some((3000, 5000)));
        assert_eq!(p.uncertain_range(), Some((2000, 3000)));
        m.windows[0].last_reset.as_mut().unwrap().next_reset_at_ms += 200_000;
        assert!(resolve_quota(&m, "5h", 18_000_000, 5000)
            .uncertain_range()
            .is_none());
    }
    #[test]
    fn subscription_preserves_date_precision_and_effective_boundaries() {
        let manual = subscription::manual_subscription_info(
            "",
            "ChatGPT Pro",
            "monthly",
            "2026-09-22",
            None,
        )
        .unwrap();
        let end = manual.renewal_or_expiration_date_ms.unwrap();
        let p = resolve_subscription(Some(&manual), None, end - 1000);
        assert_eq!(p.precision, "date");
        assert_eq!(p.end_at_ms, Some(end));
        assert_eq!(
            resolve_subscription(Some(&manual), None, end).status,
            "expired"
        );
        let saved = storage::SubscriptionPeriodRecord {
            id: "test".into(),
            chatgpt_plan: "Pro".into(),
            billing_period: "monthly".into(),
            renewal_status: "active".into(),
            source: "test".into(),
            api_period_start_at_ms: end - 5000,
            api_period_end_at_ms: end,
            effective_period_start_at_ms: end - 4000,
            effective_period_end_at_ms: end + 1000,
            first_observed_at_ms: end - 5000,
            last_observed_at_ms: end,
            last_available_at_ms: Some(end),
            calibration_status: "pending".into(),
            created_at_ms: end - 5000,
            updated_at_ms: end,
        };
        let p = resolve_subscription(Some(&manual), Some(&saved), end);
        assert_eq!(p.range(), Some((end - 4000, end)));
        assert_eq!(p.end_at_ms, Some(end + 1000));
        assert!(resolve_subscription(None, Some(&saved), end)
            .range()
            .is_none());
    }
}
