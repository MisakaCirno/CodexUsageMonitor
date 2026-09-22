//! Comparisons with account token activity, deliberately distinct from quota depletion.
use crate::{app_server::AccountUsageReadResult, codex_statistics::PeriodStatistics};
use chrono::{DateTime, NaiveDate};
use serde::Serialize;
use std::collections::BTreeMap;

const DAY_MS: i64 = 86_400_000;

pub(crate) struct AccountUsageSnapshot {
    pub data: Option<AccountUsageReadResult>,
    pub queried_at_ms: i64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountShare {
    /// reference / unavailable / inconsistent / no_usage
    pub status: String,
    pub percentage: Option<f64>,
    pub local_tokens: i64,
    pub account_tokens: Option<u64>,
    pub from_date: Option<String>,
    pub to_date: Option<String>,
    pub compared_days: usize,
    pub utc_offset_minutes: i32,
    pub queried_at_ms: i64,
    pub notes: Vec<String>,
}

impl AccountShare {
    fn empty(snapshot: &AccountUsageSnapshot, offset: i32) -> Self {
        Self {
            status: "unavailable".into(),
            percentage: None,
            local_tokens: 0,
            account_tokens: None,
            from_date: None,
            to_date: None,
            compared_days: 0,
            utc_offset_minutes: offset,
            queried_at_ms: snapshot.queried_at_ms,
            notes: vec![],
        }
    }

    fn calculate(&mut self) {
        let Some(account) = self.account_tokens else {
            return;
        };
        if self.local_tokens < 0 || self.local_tokens as u64 > account {
            self.status = "inconsistent".into();
            self.notes.push(
                "本机记录大于账号报告，可能存在更新延迟或计数口径差异，暂不显示占比。".into(),
            );
        } else if account == 0 {
            self.status = "no_usage".into();
            self.notes
                .push("账号报告的 Token 为零，无法计算比例。".into());
        } else {
            self.status = "reference".into();
            self.percentage = Some(self.local_tokens as f64 / account as f64 * 100.0);
        }
    }
}

pub fn lifetime(local_tokens: i64, snapshot: &AccountUsageSnapshot) -> AccountShare {
    let mut share = AccountShare::empty(snapshot, 0);
    share.local_tokens = local_tokens;
    share.account_tokens = snapshot
        .data
        .as_ref()
        .and_then(|d| d.summary.as_ref())
        .and_then(|s| s.lifetime_tokens);
    share.notes.push("本机全部现存日志 ÷ 当前账号累计 Token。仅在全部历史日志均属于当前账号时可视为占比；缺失日志不会补算，账号更新可能滞后。".into());
    if let Some(error) = &snapshot.error {
        share.notes.push(format!("账号活动读取失败：{error}"));
    }
    if share.account_tokens.is_none() {
        share.notes.push("账号未提供累计 Token。".into());
    }
    share.calculate();
    share
}

pub fn for_period(
    period: &PeriodStatistics,
    snapshot: &AccountUsageSnapshot,
    offset: i32,
) -> AccountShare {
    let mut share = AccountShare::empty(snapshot, offset);
    let Some((start, end)) = period.boundary.range() else {
        share.notes.push("周期边界尚不可用。".into());
        return share;
    };
    if period.boundary.key == "5h" {
        share
            .notes
            .push("账号接口只提供按日 Token，不能计算精确的 5h 占比。".into());
        return share;
    }
    let shift = i64::from(offset) * 60_000;
    let Some(shifted_start) = start.checked_add(shift) else {
        return share;
    };
    let Some(shifted_end) = end.min(snapshot.queried_at_ms).checked_add(shift) else {
        return share;
    };
    // Round inward. Today and partial boundary days cannot be compared with full daily buckets.
    let first = shifted_start.div_euclid(DAY_MS)
        + i64::from(shifted_start.rem_euclid(DAY_MS) != 0 || period.boundary.precision == "date");
    let until = shifted_end.div_euclid(DAY_MS);
    if until <= first {
        share
            .notes
            .push("当前周期还没有完整结束的自然日，暂无法对齐账号日数据。".into());
        return share;
    }
    if until - first > 3660 {
        share.notes.push("周期范围异常，未计算占比。".into());
        return share;
    }
    let date_label = |day: i64| {
        day.checked_mul(DAY_MS)
            .and_then(DateTime::from_timestamp_millis)
            .map(|d| d.format("%Y-%m-%d").to_string())
    };
    share.from_date = date_label(first);
    share.to_date = date_label(until - 1);
    share.notes.push(
        "仅对比周期内已结束的完整自然日，排除今天及边界不完整日期；不是整个周期的精确占比。".into(),
    );
    share.notes.push(
        "账号日期未声明时区，暂按本机时区的同日期对齐；计数口径与更新进度可能不同，仅供参考。"
            .into(),
    );
    if let Some(error) = &snapshot.error {
        share.notes.push(format!("账号活动读取失败：{error}"));
        return share;
    }
    let Some(buckets) = snapshot
        .data
        .as_ref()
        .and_then(|d| d.daily_usage_buckets.as_ref())
    else {
        share.notes.push("账号未提供每日 Token。".into());
        return share;
    };
    let mut daily = BTreeMap::new();
    for bucket in buckets {
        // Invalid dates are not used as evidence that missing days were zero.
        if NaiveDate::parse_from_str(&bucket.start_date, "%Y-%m-%d").is_err() {
            continue;
        }
        if let Some(previous) = daily.insert(bucket.start_date.as_str(), bucket.tokens) {
            if previous != bucket.tokens
                && share
                    .from_date
                    .as_ref()
                    .is_some_and(|s| &bucket.start_date >= s)
                && share
                    .to_date
                    .as_ref()
                    .is_some_and(|e| &bucket.start_date <= e)
            {
                share
                    .notes
                    .push("账号同一日期返回了冲突数据，暂不计算占比。".into());
                return share;
            }
        }
    }
    let local: BTreeMap<_, _> = period
        .days
        .iter()
        .map(|d| (d.date.as_str(), d.totals.usage.total_tokens))
        .collect();
    let mut account_total = 0_u64;
    let mut missing = Vec::new();
    let mut inconsistent = Vec::new();
    for day in first..until {
        let Some(date) = date_label(day) else {
            return share;
        };
        let local_tokens = local.get(date.as_str()).copied().unwrap_or(0);
        let Some(tokens) = daily.get(date.as_str()) else {
            missing.push(date);
            continue;
        };
        let Some(total) = account_total.checked_add(*tokens) else {
            return share;
        };
        account_total = total;
        let Some(total) = share.local_tokens.checked_add(local_tokens) else {
            return share;
        };
        share.local_tokens = total;
        share.compared_days += 1;
        if local_tokens < 0 || local_tokens as u64 > *tokens {
            inconsistent.push(date);
        }
    }
    if !missing.is_empty() {
        share.notes.push(format!(
            "账号缺少 {} 个对比日期（{}），未把缺失数据当作零。",
            missing.len(),
            missing.into_iter().take(4).collect::<Vec<_>>().join("、")
        ));
        return share;
    }
    share.account_tokens = Some(account_total);
    if !inconsistent.is_empty() {
        share.status = "inconsistent".into();
        share.notes.push(format!(
            "{} 的本机记录超过账号日数据，暂不显示占比。",
            inconsistent
                .into_iter()
                .take(4)
                .collect::<Vec<_>>()
                .join("、")
        ));
        return share;
    }
    share.calculate();
    share
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        codex_periods::UsagePeriod,
        codex_statistics::{DailyStatistics, UsageTotals},
    };
    use serde_json::json;
    fn at(value: &str) -> i64 {
        DateTime::parse_from_rfc3339(value)
            .unwrap()
            .timestamp_millis()
    }
    fn fixtures() -> (PeriodStatistics, AccountUsageSnapshot) {
        let period = PeriodStatistics {
            boundary: UsagePeriod {
                key: "7d".into(),
                label: "7d".into(),
                status: "active".into(),
                precision: "derived".into(),
                start_at_ms: Some(at("2026-09-19T22:00:00+08:00")),
                earliest_start_at_ms: None,
                end_at_ms: Some(at("2026-09-26T22:00:00+08:00")),
                counted_until_ms: at("2026-09-22T19:00:00+08:00"),
                observed_at_ms: None,
                remaining_percent: None,
                notes: vec![],
            },
            totals: UsageTotals::default(),
            main_totals: UsageTotals::default(),
            subagent_totals: UsageTotals::default(),
            uncertain_totals: UsageTotals::default(),
            quality: Default::default(),
            undated_events: 0,
            included_threads: 1,
            models: vec![],
            threads: vec![],
            account_share: None,
            days: [
                ("2026-09-19", 900),
                ("2026-09-20", 40),
                ("2026-09-21", 60),
                ("2026-09-22", 1000),
            ]
            .into_iter()
            .map(|(date, tokens)| {
                let mut totals = UsageTotals::default();
                totals.usage.total_tokens = tokens;
                DailyStatistics {
                    date: date.into(),
                    totals,
                }
            })
            .collect(),
        };
        let snapshot = AccountUsageSnapshot { queried_at_ms: at("2026-09-22T18:00:00+08:00"), error: None,
            data: Some(serde_json::from_value(json!({"summary": {"lifetimeTokens": 1000}, "dailyUsageBuckets": [
                {"startDate":"2026-09-19","tokens":1}, {"startDate":"2026-09-20","tokens":100},
                {"startDate":"2026-09-21","tokens":100}, {"startDate":"2026-09-22","tokens":1}
            ]})).unwrap()) };
        (period, snapshot)
    }
    #[test]
    fn uses_only_complete_days_with_matching_dates_and_snapshot_cutoff() {
        let (p, mut snapshot) = fixtures();
        let share = for_period(&p, &snapshot, 480);
        assert_eq!(share.percentage, Some(50.0));
        assert_eq!(share.from_date.as_deref(), Some("2026-09-20"));
        assert_eq!(share.to_date.as_deref(), Some("2026-09-21"));
        assert_eq!(share.local_tokens, 100);
        assert_eq!(share.account_tokens, Some(200));
        snapshot.queried_at_ms = at("2026-09-21T18:00:00+08:00");
        assert_eq!(for_period(&p, &snapshot, 480).percentage, Some(40.0));
    }
    #[test]
    fn no_hourly_denominator_or_complete_day_is_unavailable() {
        let (mut p, s) = fixtures();
        p.boundary.key = "5h".into();
        assert!(for_period(&p, &s, 480).percentage.is_none());
        p.boundary.key = "subscription".into();
        p.boundary.start_at_ms = Some(at("2026-09-22T08:00:00+08:00"));
        assert!(for_period(&p, &s, 480).percentage.is_none());
    }
    #[test]
    fn missing_conflicting_and_lagging_daily_data_never_becomes_a_share() {
        let (p, mut s) = fixtures();
        s.data
            .as_mut()
            .unwrap()
            .daily_usage_buckets
            .as_mut()
            .unwrap()
            .remove(1);
        assert_eq!(for_period(&p, &s, 480).status, "unavailable");
        let (_, mut s) = fixtures();
        let buckets = s
            .data
            .as_mut()
            .unwrap()
            .daily_usage_buckets
            .as_mut()
            .unwrap();
        let mut conflicting = buckets[1].clone();
        conflicting.tokens = 101;
        buckets.push(conflicting);
        assert_eq!(for_period(&p, &s, 480).status, "unavailable");
        let (_, mut s) = fixtures();
        s.data
            .as_mut()
            .unwrap()
            .daily_usage_buckets
            .as_mut()
            .unwrap()[1]
            .tokens = 10;
        let share = for_period(&p, &s, 480);
        // Aggregate would be below 100%, but one day is inconsistent; do not hide it.
        assert_eq!(share.status, "inconsistent");
        assert!(share.percentage.is_none());
    }
    #[test]
    fn date_only_start_is_conservative_and_exact_midnight_is_included() {
        let (mut p, s) = fixtures();
        p.boundary.start_at_ms = Some(at("2026-09-20T00:00:00+08:00"));
        assert_eq!(for_period(&p, &s, 480).compared_days, 2);
        p.boundary.precision = "date".into();
        assert_eq!(for_period(&p, &s, 480).compared_days, 1);
    }
    #[test]
    fn lifetime_is_reference_with_zero_missing_and_over_100_guarded() {
        let (_, mut s) = fixtures();
        assert_eq!(lifetime(250, &s).percentage, Some(25.0));
        assert_eq!(lifetime(1001, &s).status, "inconsistent");
        s.data
            .as_mut()
            .unwrap()
            .summary
            .as_mut()
            .unwrap()
            .lifetime_tokens = Some(0);
        assert_eq!(lifetime(0, &s).status, "no_usage");
        s.data = None;
        assert_eq!(lifetime(0, &s).status, "unavailable");
    }
}
