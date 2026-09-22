use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) const ACCOUNT_READ_METHOD: &str = "account/read";
pub(crate) const RATE_LIMITS_READ_METHOD: &str = "account/rateLimits/read";
pub(crate) const ACCOUNT_USAGE_READ_METHOD: &str = "account/usage/read";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InitializeParams {
    pub client_info: ClientInfo,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClientInfo {
    pub name: String,
    pub title: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AccountReadParams {
    pub refresh_token: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AccountReadResult {
    #[serde(default)]
    pub account: Option<AppServerAccount>,
    #[serde(default)]
    pub requires_openai_auth: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppServerAccount {
    #[serde(rename = "type", default)]
    pub account_type: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub plan_type: Option<String>,
    #[serde(default)]
    pub credential_source: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RateLimitsReadResult {
    #[serde(default)]
    pub ordinary_usage_allowed: Option<bool>,
    #[serde(default)]
    pub rate_limits: Option<RateLimitBucket>,
    #[serde(default)]
    pub rate_limits_by_limit_id: BTreeMap<String, RateLimitBucket>,
    #[serde(default)]
    pub rate_limit_reset_credits: Option<RateLimitResetCredits>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RateLimitBucket {
    #[serde(default)]
    pub limit_id: Option<String>,
    #[serde(default)]
    pub limit_name: Option<String>,
    #[serde(default)]
    pub primary: Option<RateLimitWindow>,
    #[serde(default)]
    pub secondary: Option<RateLimitWindow>,
    #[serde(default)]
    pub plan_type: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RateLimitWindow {
    #[serde(default)]
    pub used_percent: Option<f64>,
    #[serde(default)]
    pub window_duration_mins: Option<i64>,
    #[serde(default)]
    pub resets_at: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RateLimitResetCredits {
    #[serde(default)]
    pub available_count: Option<u64>,
    #[serde(default)]
    pub credits: Option<Vec<RateLimitResetCredit>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub(crate) struct RateLimitResetCredit {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub reset_type: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub granted_at: Option<i64>,
    #[serde(default)]
    pub expires_at: Option<i64>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AccountUsageReadResult {
    #[serde(default)]
    pub summary: Option<AccountUsageSummary>,
    #[serde(default)]
    pub daily_usage_buckets: Option<Vec<AccountDailyUsageBucket>>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AccountUsageSummary {
    #[serde(default)]
    pub lifetime_tokens: Option<u64>,
    #[serde(default)]
    pub peak_daily_tokens: Option<u64>,
    #[serde(default)]
    pub longest_running_turn_sec: Option<u64>,
    #[serde(default)]
    pub current_streak_days: Option<u64>,
    #[serde(default)]
    pub longest_streak_days: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AccountDailyUsageBucket {
    pub start_date: String,
    pub tokens: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_multi_bucket_rate_limits_and_ignores_new_fields() {
        let value = json!({
            "ordinaryUsageAllowed": true,
            "rateLimits": {
                "limitId": "codex",
                "primary": {
                    "usedPercent": 25.5,
                    "windowDurationMins": 300,
                    "resetsAt": 1_800_000_000
                }
            },
            "rateLimitsByLimitId": {
                "codex": {
                    "limitId": "codex",
                    "limitName": null,
                    "primary": { "usedPercent": 25.5 },
                    "futureField": { "nested": true }
                },
                "codex_model": {
                    "limitId": "codex_model",
                    "limitName": "Model quota",
                    "secondary": { "usedPercent": 42 }
                }
            },
            "rateLimitResetCredits": {
                "availableCount": 2,
                "credits": []
            },
            "futureTopLevelField": true
        });

        let parsed: RateLimitsReadResult = serde_json::from_value(value).expect("rate limits");

        assert_eq!(parsed.ordinary_usage_allowed, Some(true));
        assert_eq!(parsed.rate_limits_by_limit_id.len(), 2);
        assert_eq!(
            parsed
                .rate_limits
                .as_ref()
                .and_then(|bucket| bucket.primary.as_ref())
                .and_then(|window| window.used_percent),
            Some(25.5)
        );
        assert_eq!(
            parsed
                .rate_limit_reset_credits
                .as_ref()
                .and_then(|credits| credits.available_count),
            Some(2)
        );
    }

    #[test]
    fn account_usage_is_deserialized_as_a_separate_semantic_payload() {
        let value = json!({
            "summary": {
                "lifetimeTokens": 1_234_567,
                "peakDailyTokens": 45_678,
                "longestRunningTurnSec": null,
                "currentStreakDays": 8,
                "longestStreakDays": 14
            },
            "dailyUsageBuckets": [
                { "startDate": "2026-06-18", "tokens": 12_345 }
            ]
        });

        let parsed: AccountUsageReadResult = serde_json::from_value(value).expect("account usage");

        assert_eq!(
            parsed
                .summary
                .as_ref()
                .and_then(|summary| summary.lifetime_tokens),
            Some(1_234_567)
        );
        assert_eq!(parsed.daily_usage_buckets.as_ref().map(Vec::len), Some(1));

        let serialized = serde_json::to_value(&parsed).expect("serialize account usage");
        assert_eq!(serialized["summary"]["lifetimeTokens"], 1_234_567);
        assert_eq!(
            serialized["dailyUsageBuckets"][0]["startDate"],
            "2026-06-18"
        );
    }

    #[test]
    fn account_shape_supports_non_chatgpt_providers() {
        let value = json!({
            "account": {
                "type": "amazonBedrock",
                "credentialSource": "awsManaged"
            },
            "requiresOpenaiAuth": false
        });

        let parsed: AccountReadResult = serde_json::from_value(value).expect("account");

        assert_eq!(
            parsed
                .account
                .as_ref()
                .and_then(|account| account.account_type.as_deref()),
            Some("amazonBedrock")
        );
        assert_eq!(parsed.requires_openai_auth, Some(false));

        let serialized = serde_json::to_value(&parsed).expect("serialize account");
        assert_eq!(serialized["account"]["type"], "amazonBedrock");
        assert_eq!(serialized["account"]["credentialSource"], "awsManaged");
        assert_eq!(serialized["requiresOpenaiAuth"], false);
    }
}
