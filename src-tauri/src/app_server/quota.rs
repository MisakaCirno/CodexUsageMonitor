use super::protocol::{
    RateLimitBucket, RateLimitResetCredit, RateLimitWindow, RateLimitsReadResult,
};
use crate::parsers::{ParsedResetCredit, ParsedUsageAccess, ParsedUsageWindow};

pub(crate) const APP_SERVER_QUOTA_ADAPTER_VERSION: &str = "app_server_rate_limits_v1";

#[derive(Debug, Clone)]
pub(crate) struct AppServerQuotaSnapshot {
    pub selected_bucket_id: String,
    pub windows: Vec<ParsedUsageWindow>,
    pub access: ParsedUsageAccess,
    pub reset_credit_available_count: Option<i64>,
    pub reset_credits: Vec<ParsedResetCredit>,
}

pub(super) fn adapt_rate_limits(
    result: RateLimitsReadResult,
) -> Result<AppServerQuotaSnapshot, String> {
    let ordinary_usage_allowed = result.ordinary_usage_allowed;
    let reset_credit_available_count = result
        .rate_limit_reset_credits
        .as_ref()
        .and_then(|credits| credits.available_count)
        .map(i64::try_from)
        .transpose()
        .map_err(|_| {
            "Codex app-server reset-credit count exceeded the supported range.".to_string()
        })?;
    let (bucket_id, bucket) =
        select_canonical_bucket(result.rate_limits, result.rate_limits_by_limit_id)?;
    let mut windows = Vec::new();
    if let Some(window) = bucket
        .primary
        .as_ref()
        .and_then(|window| adapt_window("primary", window))
    {
        windows.push(window);
    }
    if let Some(window) = bucket
        .secondary
        .as_ref()
        .and_then(|window| adapt_window("secondary", window))
    {
        windows.push(window);
    }
    if !windows.iter().any(|window| window.used_percent.is_some()) {
        return Err(
            "Codex app-server returned no usable quota-window usage percentage.".to_string(),
        );
    }

    Ok(AppServerQuotaSnapshot {
        selected_bucket_id: bucket_id,
        windows,
        access: ParsedUsageAccess {
            plan_type: bucket.plan_type,
            allowed: ordinary_usage_allowed,
            ..ParsedUsageAccess::default()
        },
        reset_credit_available_count,
        reset_credits: result
            .rate_limit_reset_credits
            .and_then(|credits| credits.credits)
            .unwrap_or_default()
            .into_iter()
            .map(adapt_reset_credit)
            .collect(),
    })
}

fn select_canonical_bucket(
    compatibility_view: Option<RateLimitBucket>,
    mut buckets: std::collections::BTreeMap<String, RateLimitBucket>,
) -> Result<(String, RateLimitBucket), String> {
    if let Some(bucket) = compatibility_view.filter(has_windows) {
        let bucket_id = bucket
            .limit_id
            .clone()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "compatibility_view".to_string());
        return Ok((bucket_id, bucket));
    }

    if let Some(bucket) = buckets.remove("codex") {
        return Ok(("codex".to_string(), bucket));
    }

    let mut codex_keys = buckets
        .iter()
        .filter(|(_, bucket)| bucket.limit_id.as_deref() == Some("codex"))
        .map(|(key, _)| key.clone())
        .collect::<Vec<_>>();
    if codex_keys.len() == 1 {
        let key = codex_keys.pop().expect("one codex key");
        let bucket = buckets.remove(&key).expect("selected codex bucket");
        return Ok(("codex".to_string(), bucket));
    }

    if buckets.len() == 1 {
        let (key, bucket) = buckets.into_iter().next().expect("one quota bucket");
        return Ok((
            bucket
                .limit_id
                .clone()
                .filter(|value| !value.trim().is_empty())
                .unwrap_or(key),
            bucket,
        ));
    }

    Err(
        "Codex app-server returned multiple quota buckets without a canonical Codex bucket."
            .to_string(),
    )
}

fn has_windows(bucket: &RateLimitBucket) -> bool {
    bucket.primary.is_some() || bucket.secondary.is_some()
}

fn adapt_window(window_key: &str, window: &RateLimitWindow) -> Option<ParsedUsageWindow> {
    let limit_window_seconds = window
        .window_duration_mins
        .filter(|minutes| *minutes > 0)
        .and_then(|minutes| minutes.checked_mul(60));
    let reset_at = window.resets_at.filter(|value| *value > 0);
    if window.used_percent.is_none() && limit_window_seconds.is_none() && reset_at.is_none() {
        return None;
    }

    Some(ParsedUsageWindow {
        window_key: window_key.to_string(),
        used_percent: window.used_percent.filter(|used_percent| {
            used_percent.is_finite() && (0.0..=100.0).contains(used_percent)
        }),
        limit_window_seconds,
        reset_at,
        reset_at_ms: epoch_to_ms(reset_at),
        reset_after_seconds: None,
    })
}

fn adapt_reset_credit(credit: RateLimitResetCredit) -> ParsedResetCredit {
    ParsedResetCredit {
        status: credit.status.unwrap_or_else(|| "available".to_string()),
        title: credit
            .title
            .or(credit.description)
            .unwrap_or_else(|| "Rate-limit reset".to_string()),
        granted_at: None,
        granted_at_ms: epoch_to_ms(credit.granted_at),
        expires_at: None,
        expires_at_ms: epoch_to_ms(credit.expires_at),
    }
}

fn epoch_to_ms(value: Option<i64>) -> Option<i64> {
    value.filter(|value| *value > 0).and_then(|value| {
        if value < 10_000_000_000 {
            value.checked_mul(1_000)
        } else {
            Some(value)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn adapts_the_compatibility_bucket_without_flattening_model_buckets() {
        let result: RateLimitsReadResult = serde_json::from_value(json!({
            "ordinaryUsageAllowed": true,
            "rateLimits": {
                "limitId": "codex",
                "planType": "plus",
                "primary": {
                    "usedPercent": 25.5,
                    "windowDurationMins": 300,
                    "resetsAt": 1_800_000_000
                },
                "secondary": {
                    "usedPercent": 42.0,
                    "windowDurationMins": 10_080,
                    "resetsAt": 1_800_604_800
                }
            },
            "rateLimitsByLimitId": {
                "codex_model": {
                    "limitId": "codex_model",
                    "primary": { "usedPercent": 99.0 }
                }
            },
            "rateLimitResetCredits": {
                "availableCount": 2,
                "credits": []
            }
        }))
        .expect("rate limits");

        let snapshot = adapt_rate_limits(result).expect("quota snapshot");

        assert_eq!(snapshot.selected_bucket_id, "codex");
        assert_eq!(snapshot.windows.len(), 2);
        assert_eq!(snapshot.windows[0].used_percent, Some(25.5));
        assert_eq!(snapshot.windows[0].limit_window_seconds, Some(18_000));
        assert_eq!(snapshot.windows[0].reset_at_ms, Some(1_800_000_000_000));
        assert_eq!(snapshot.windows[1].limit_window_seconds, Some(604_800));
        assert_eq!(snapshot.access.plan_type.as_deref(), Some("plus"));
        assert_eq!(snapshot.access.allowed, Some(true));
        assert_eq!(snapshot.reset_credit_available_count, Some(2));
    }

    #[test]
    fn rejects_ambiguous_multi_bucket_payloads() {
        let result: RateLimitsReadResult = serde_json::from_value(json!({
            "rateLimitsByLimitId": {
                "alpha": { "primary": { "usedPercent": 10 } },
                "beta": { "primary": { "usedPercent": 20 } }
            },
            "rateLimitResetCredits": { "availableCount": 0 }
        }))
        .expect("rate limits");

        let error = adapt_rate_limits(result).expect_err("ambiguous payload");

        assert!(error.contains("multiple quota buckets"));
    }

    #[test]
    fn preserves_quota_when_reset_credit_availability_is_null() {
        let result: RateLimitsReadResult = serde_json::from_value(json!({
            "ordinaryUsageAllowed": false,
            "rateLimits": { "primary": { "usedPercent": 10 } },
            "rateLimitResetCredits": null
        }))
        .expect("rate limits");

        let snapshot = adapt_rate_limits(result).expect("quota snapshot");

        assert_eq!(snapshot.windows.len(), 1);
        assert_eq!(snapshot.access.allowed, Some(false));
        assert_eq!(snapshot.reset_credit_available_count, None);
        assert!(snapshot.reset_credits.is_empty());
    }

    #[test]
    fn rejects_out_of_range_quota_percentages() {
        let result: RateLimitsReadResult = serde_json::from_value(json!({
            "rateLimits": { "primary": { "usedPercent": 101 } },
            "rateLimitResetCredits": { "availableCount": 0 }
        }))
        .expect("rate limits");

        let error = adapt_rate_limits(result).expect_err("invalid percentage");

        assert!(error.contains("no usable quota-window"));
    }
}
