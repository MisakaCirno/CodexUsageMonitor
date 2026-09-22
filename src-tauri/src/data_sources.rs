use crate::{
    app_server::{AppServerManager, AppServerProbeReport},
    parsers::ParsedEndpointData,
    storage,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) const DATA_SOURCE_DIAGNOSTICS_SCHEMA_VERSION: u16 = 4;
pub(crate) const QUOTA_CAPABILITY_KEY: &str = "quota_and_reset_credits";
pub(crate) const WORKSPACE_DAILY_CAPABILITY_KEY: &str = "workspace_daily_usage";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ProviderKind {
    AppServer,
    BackendApi,
    LocalCodexData,
}

impl ProviderKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::AppServer => "app_server",
            Self::BackendApi => "backend_api",
            Self::LocalCodexData => "local_codex_data",
        }
    }

    fn from_str(value: &str) -> Option<Self> {
        match value {
            "app_server" => Some(Self::AppServer),
            "backend_api" => Some(Self::BackendApi),
            "local_codex_data" => Some(Self::LocalCodexData),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TransportSource {
    Live,
    Cache,
    Empty,
}

impl TransportSource {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Cache => "cache",
            Self::Empty => "empty",
        }
    }

    fn from_str(value: &str) -> Option<Self> {
        match value {
            "live" => Some(Self::Live),
            "cache" => Some(Self::Cache),
            "empty" => Some(Self::Empty),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RouteStatus {
    Success,
    Partial,
    Unavailable,
}

impl RouteStatus {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Partial => "partial",
            Self::Unavailable => "unavailable",
        }
    }

    fn from_str(value: &str) -> Option<Self> {
        match value {
            "success" => Some(Self::Success),
            "partial" => Some(Self::Partial),
            "unavailable" => Some(Self::Unavailable),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ShadowStatus {
    Match,
    Mismatch,
    Unavailable,
    NotRun,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ShadowComparison {
    pub status: ShadowStatus,
    pub primary_provider: ProviderKind,
    pub shadow_provider: ProviderKind,
    pub differing_fields: Vec<String>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RuntimeResolution {
    pub capability_key: String,
    pub provider: Option<ProviderKind>,
    pub supplemental_providers: Vec<ProviderKind>,
    pub fallback_used: bool,
    pub transport_source: TransportSource,
    pub status: RouteStatus,
    pub adapter_version: Option<String>,
    pub collected_at_ms: i64,
    pub detail: Option<String>,
    pub shadow: Option<ShadowComparison>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DashboardDataSources {
    pub resolutions: Vec<RuntimeResolution>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ProviderRole {
    Preferred,
    Fallback,
    Sole,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ResolutionPolicy {
    PreferInOrder,
    SoleProvider,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProviderRoute {
    pub provider: ProviderKind,
    pub role: ProviderRole,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CapabilityDefinition {
    pub key: String,
    pub label: String,
    pub semantic_contract: String,
    pub policy: ResolutionPolicy,
    pub providers: Vec<ProviderRoute>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) struct ProviderResolution {
    pub capability_key: String,
    pub provider: ProviderKind,
    pub fallback_used: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DataSourceDiagnostics {
    pub schema_version: u16,
    pub generated_at_ms: i64,
    pub automatic_routing: bool,
    pub capabilities: Vec<CapabilityDefinition>,
    pub latest_resolutions: Vec<RuntimeResolution>,
    pub runtime_error: Option<String>,
    pub app_server: AppServerProbeReport,
}

impl RuntimeResolution {
    pub(crate) fn to_storage(
        &self,
        snapshot_id: &str,
    ) -> Result<storage::NewCapabilityProvenance, String> {
        Ok(storage::NewCapabilityProvenance {
            snapshot_id: snapshot_id.to_string(),
            capability_key: self.capability_key.clone(),
            provider: self.provider.map(|provider| provider.as_str().to_string()),
            supplemental_providers_json: serde_json::to_string(&self.supplemental_providers)
                .map_err(|error| {
                    format!("Failed to serialize supplemental data providers: {error}")
                })?,
            transport_source: self.transport_source.as_str().to_string(),
            fallback_used: self.fallback_used,
            route_status: self.status.as_str().to_string(),
            adapter_version: self.adapter_version.clone(),
            detail: self.detail.clone(),
            shadow_summary_json: self
                .shadow
                .as_ref()
                .map(serde_json::to_string)
                .transpose()
                .map_err(|error| format!("Failed to serialize shadow comparison: {error}"))?,
        })
    }

    pub(crate) fn from_storage(
        record: storage::CapabilityProvenanceRecord,
    ) -> Result<Self, String> {
        let provider = record
            .provider
            .as_deref()
            .map(|value| {
                ProviderKind::from_str(value)
                    .ok_or_else(|| format!("Unknown stored data provider '{value}'."))
            })
            .transpose()?;
        let supplemental_providers = serde_json::from_str(&record.supplemental_providers_json)
            .map_err(|error| format!("Invalid stored supplemental providers: {error}"))?;
        let transport_source = TransportSource::from_str(&record.transport_source)
            .ok_or_else(|| format!("Unknown transport source '{}'.", record.transport_source))?;
        let status = RouteStatus::from_str(&record.route_status)
            .ok_or_else(|| format!("Unknown route status '{}'.", record.route_status))?;
        let shadow = record
            .shadow_summary_json
            .as_deref()
            .map(serde_json::from_str)
            .transpose()
            .map_err(|error| format!("Invalid stored shadow comparison: {error}"))?;

        Ok(Self {
            capability_key: record.capability_key,
            provider,
            supplemental_providers,
            fallback_used: record.fallback_used,
            transport_source,
            status,
            adapter_version: record.adapter_version,
            collected_at_ms: record.collected_at_ms,
            detail: record.detail,
            shadow,
        })
    }
}

pub(crate) fn compare_quota_shadow(
    primary_usage: &ParsedEndpointData,
    primary_reset_credits: &ParsedEndpointData,
    shadow_usage: &ParsedEndpointData,
    shadow_reset_credits: &ParsedEndpointData,
) -> ShadowComparison {
    let Some((primary_windows, primary_access)) = usage_parts(primary_usage) else {
        return shadow_unavailable("Primary quota payload was unavailable for comparison.");
    };
    let Some((shadow_windows, shadow_access)) = usage_parts(shadow_usage) else {
        return shadow_unavailable("Backend quota payload was unavailable for comparison.");
    };
    let Some(primary_reset_count) = reset_credit_count(primary_reset_credits) else {
        return shadow_unavailable("Primary reset-credit payload was unavailable for comparison.");
    };
    let Some(shadow_reset_count) = reset_credit_count(shadow_reset_credits) else {
        return shadow_unavailable("Backend reset-credit payload was unavailable for comparison.");
    };

    let mut differing_fields = Vec::new();
    let primary_by_key = primary_windows
        .iter()
        .map(|window| (window.window_key.as_str(), window))
        .collect::<std::collections::BTreeMap<_, _>>();
    let shadow_by_key = shadow_windows
        .iter()
        .map(|window| (window.window_key.as_str(), window))
        .collect::<std::collections::BTreeMap<_, _>>();
    let window_keys = primary_by_key
        .keys()
        .chain(shadow_by_key.keys())
        .copied()
        .collect::<BTreeSet<_>>();

    for key in window_keys {
        match (primary_by_key.get(key), shadow_by_key.get(key)) {
            (Some(primary), Some(shadow)) => {
                if !optional_f64_close(primary.used_percent, shadow.used_percent, 0.1) {
                    differing_fields.push(format!("{key}.usedPercent"));
                }
                if primary.limit_window_seconds != shadow.limit_window_seconds {
                    differing_fields.push(format!("{key}.limitWindowSeconds"));
                }
                if !optional_i64_close(primary.reset_at_ms, shadow.reset_at_ms, 5_000) {
                    differing_fields.push(format!("{key}.resetAtMs"));
                }
            }
            _ => differing_fields.push(format!("{key}.window")),
        }
    }
    if primary_reset_count != shadow_reset_count {
        differing_fields.push("resetCredits.availableCount".to_string());
    }
    if primary_access.allowed != shadow_access.allowed {
        differing_fields.push("access.allowed".to_string());
    }

    if differing_fields.is_empty() {
        ShadowComparison {
            status: ShadowStatus::Match,
            primary_provider: ProviderKind::AppServer,
            shadow_provider: ProviderKind::BackendApi,
            differing_fields,
            summary: "Common quota fields matched the backend shadow response.".to_string(),
        }
    } else {
        ShadowComparison {
            status: ShadowStatus::Mismatch,
            primary_provider: ProviderKind::AppServer,
            shadow_provider: ProviderKind::BackendApi,
            summary: format!(
                "{} common quota field(s) differed from the backend shadow response.",
                differing_fields.len()
            ),
            differing_fields,
        }
    }
}

pub(crate) fn shadow_unavailable(summary: impl Into<String>) -> ShadowComparison {
    ShadowComparison {
        status: ShadowStatus::Unavailable,
        primary_provider: ProviderKind::AppServer,
        shadow_provider: ProviderKind::BackendApi,
        differing_fields: Vec::new(),
        summary: summary.into(),
    }
}

fn usage_parts(
    data: &ParsedEndpointData,
) -> Option<(
    &[crate::parsers::ParsedUsageWindow],
    &crate::parsers::ParsedUsageAccess,
)> {
    match data {
        ParsedEndpointData::WhamUsage { windows, access } => Some((windows, access)),
        _ => None,
    }
}

fn reset_credit_count(data: &ParsedEndpointData) -> Option<Option<i64>> {
    match data {
        ParsedEndpointData::RateLimitResetCredits {
            available_count, ..
        } => Some(*available_count),
        _ => None,
    }
}

fn optional_f64_close(left: Option<f64>, right: Option<f64>, tolerance: f64) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => (left - right).abs() <= tolerance,
        (None, None) => true,
        _ => false,
    }
}

fn optional_i64_close(left: Option<i64>, right: Option<i64>, tolerance: i64) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left.abs_diff(right) <= tolerance as u64,
        (None, None) => true,
        _ => false,
    }
}

pub(crate) fn capability_registry() -> Vec<CapabilityDefinition> {
    vec![
        capability(
            "account_and_plan",
            "Account and plan",
            "Active account email, authentication provider, and plan identity.",
            ResolutionPolicy::SoleProvider,
            vec![route(ProviderKind::AppServer, ProviderRole::Sole)],
        ),
        capability(
            "quota_and_reset_credits",
            "Quota windows and reset credits",
            "Current metered quota windows, reset timestamps, and earned reset-credit availability.",
            ResolutionPolicy::PreferInOrder,
            vec![
                route(ProviderKind::AppServer, ProviderRole::Preferred),
                route(ProviderKind::BackendApi, ProviderRole::Fallback),
            ],
        ),
        capability(
            "account_token_activity",
            "Account token activity",
            "Account-level lifetime, streak, peak, and daily token-activity buckets from Codex services.",
            ResolutionPolicy::SoleProvider,
            vec![route(ProviderKind::AppServer, ProviderRole::Sole)],
        ),
        capability(
            "workspace_daily_usage",
            "Workspace daily usage",
            "Workspace analytics grouped by date, client, and model; this is not interchangeable with account token activity.",
            ResolutionPolicy::SoleProvider,
            vec![route(ProviderKind::BackendApi, ProviderRole::Sole)],
        ),
        capability(
            "supplementary_workspace_analytics",
            "Supplementary workspace analytics",
            "Backend-only code-review, plugin, skill, credit-event, and related workspace analytics.",
            ResolutionPolicy::SoleProvider,
            vec![route(ProviderKind::BackendApi, ProviderRole::Sole)],
        ),
        capability(
            "session_rollups_and_timeline",
            "Session rollups and timeline",
            "Per-session token rollups and detailed local event timelines derived from rollout JSONL.",
            ResolutionPolicy::SoleProvider,
            vec![route(ProviderKind::LocalCodexData, ProviderRole::Sole)],
        ),
    ]
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn resolve_provider(
    capability_key: &str,
    available: &BTreeSet<ProviderKind>,
) -> Option<ProviderResolution> {
    let definition = capability_registry()
        .into_iter()
        .find(|definition| definition.key == capability_key)?;
    definition
        .providers
        .iter()
        .enumerate()
        .find(|(_, route)| available.contains(&route.provider))
        .map(|(index, route)| ProviderResolution {
            capability_key: definition.key,
            provider: route.provider,
            fallback_used: index > 0,
        })
}

pub(crate) async fn collect_diagnostics(
    manager: &AppServerManager,
    auth_path: &Path,
    latest_resolutions: Vec<RuntimeResolution>,
    runtime_error: Option<String>,
) -> DataSourceDiagnostics {
    DataSourceDiagnostics {
        schema_version: DATA_SOURCE_DIAGNOSTICS_SCHEMA_VERSION,
        generated_at_ms: crate::now_ms(),
        automatic_routing: true,
        capabilities: capability_registry(),
        latest_resolutions,
        runtime_error,
        app_server: manager.probe_core_capabilities(auth_path).await,
    }
}

fn capability(
    key: &str,
    label: &str,
    semantic_contract: &str,
    policy: ResolutionPolicy,
    providers: Vec<ProviderRoute>,
) -> CapabilityDefinition {
    CapabilityDefinition {
        key: key.to_string(),
        label: label.to_string(),
        semantic_contract: semantic_contract.to_string(),
        policy,
        providers,
    }
}

fn route(provider: ProviderKind, role: ProviderRole) -> ProviderRoute {
    ProviderRoute { provider, role }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parsers::{ParsedUsageAccess, ParsedUsageWindow};

    fn available(providers: &[ProviderKind]) -> BTreeSet<ProviderKind> {
        providers.iter().copied().collect()
    }

    fn quota(used_percent: f64, reset_at_ms: i64) -> ParsedEndpointData {
        ParsedEndpointData::WhamUsage {
            windows: vec![ParsedUsageWindow {
                window_key: "primary".to_string(),
                used_percent: Some(used_percent),
                limit_window_seconds: Some(18_000),
                reset_at: Some(reset_at_ms / 1_000),
                reset_at_ms: Some(reset_at_ms),
                reset_after_seconds: None,
            }],
            access: ParsedUsageAccess::default(),
        }
    }

    fn reset_credits(available_count: i64) -> ParsedEndpointData {
        ParsedEndpointData::RateLimitResetCredits {
            available_count: Some(available_count),
            total_earned_count: None,
            credits: Vec::new(),
        }
    }

    fn quota_with_access(allowed: Option<bool>) -> ParsedEndpointData {
        let mut data = quota(25.0, 1_800_000_000_000);
        let ParsedEndpointData::WhamUsage { access, .. } = &mut data else {
            unreachable!("quota helper always returns wham usage");
        };
        access.allowed = allowed;
        data
    }

    #[test]
    fn overlapping_quota_data_prefers_app_server() {
        let resolution = resolve_provider(
            "quota_and_reset_credits",
            &available(&[ProviderKind::BackendApi, ProviderKind::AppServer]),
        )
        .expect("resolution");

        assert_eq!(resolution.provider, ProviderKind::AppServer);
        assert!(!resolution.fallback_used);
    }

    #[test]
    fn overlapping_quota_data_falls_back_to_backend() {
        let resolution = resolve_provider(
            "quota_and_reset_credits",
            &available(&[ProviderKind::BackendApi]),
        )
        .expect("resolution");

        assert_eq!(resolution.provider, ProviderKind::BackendApi);
        assert!(resolution.fallback_used);
    }

    #[test]
    fn account_activity_and_workspace_daily_usage_never_share_a_route() {
        let all = available(&[
            ProviderKind::AppServer,
            ProviderKind::BackendApi,
            ProviderKind::LocalCodexData,
        ]);
        let account = resolve_provider("account_token_activity", &all).expect("account route");
        let workspace = resolve_provider("workspace_daily_usage", &all).expect("workspace route");

        assert_eq!(account.provider, ProviderKind::AppServer);
        assert_eq!(workspace.provider, ProviderKind::BackendApi);
    }

    #[test]
    fn account_identity_has_no_invented_backend_fallback() {
        assert!(
            resolve_provider("account_and_plan", &available(&[ProviderKind::BackendApi])).is_none()
        );

        let resolution = resolve_provider(
            "account_and_plan",
            &available(&[ProviderKind::BackendApi, ProviderKind::AppServer]),
        )
        .expect("app-server account route");
        assert_eq!(resolution.provider, ProviderKind::AppServer);
        assert!(!resolution.fallback_used);
    }

    #[test]
    fn local_rollups_remain_local_even_when_app_server_is_available() {
        let resolution = resolve_provider(
            "session_rollups_and_timeline",
            &available(&[ProviderKind::AppServer, ProviderKind::LocalCodexData]),
        )
        .expect("resolution");

        assert_eq!(resolution.provider, ProviderKind::LocalCodexData);
        assert!(!resolution.fallback_used);
    }

    #[test]
    fn evaluation_only_capabilities_are_not_exposed_in_the_product_registry() {
        let keys = capability_registry()
            .into_iter()
            .map(|definition| definition.key)
            .collect::<BTreeSet<_>>();

        assert!(!keys.contains("model_catalog"));
        assert!(!keys.contains("thread_index"));
        assert!(!keys.contains("workspace_messages"));
    }

    #[test]
    fn every_capability_has_exactly_one_preferred_or_sole_route() {
        for definition in capability_registry() {
            let recommended_count = definition
                .providers
                .iter()
                .filter(|route| matches!(route.role, ProviderRole::Preferred | ProviderRole::Sole))
                .count();
            assert_eq!(
                recommended_count, 1,
                "capability '{}' must have one recommended route",
                definition.key
            );
        }
    }

    #[test]
    fn shadow_comparison_tolerates_small_numeric_drift() {
        let comparison = compare_quota_shadow(
            &quota(25.04, 1_800_000_000_000),
            &reset_credits(1),
            &quota(25.0, 1_800_000_003_000),
            &reset_credits(1),
        );

        assert_eq!(comparison.status, ShadowStatus::Match);
        assert!(comparison.differing_fields.is_empty());
    }

    #[test]
    fn shadow_comparison_reports_semantic_differences() {
        let comparison = compare_quota_shadow(
            &quota_with_access(Some(false)),
            &reset_credits(1),
            &quota_with_access(Some(true)),
            &reset_credits(0),
        );

        assert_eq!(comparison.status, ShadowStatus::Mismatch);
        assert_eq!(
            comparison.differing_fields,
            vec!["resetCredits.availableCount", "access.allowed"]
        );
    }

    #[test]
    fn runtime_resolution_round_trips_through_storage_shape() {
        let resolution = RuntimeResolution {
            capability_key: QUOTA_CAPABILITY_KEY.to_string(),
            provider: Some(ProviderKind::AppServer),
            supplemental_providers: vec![ProviderKind::BackendApi],
            fallback_used: false,
            transport_source: TransportSource::Live,
            status: RouteStatus::Success,
            adapter_version: Some("app_server_rate_limits_v1".to_string()),
            collected_at_ms: 1_800_000_000_000,
            detail: Some("canonical app-server response".to_string()),
            shadow: Some(ShadowComparison {
                status: ShadowStatus::Match,
                primary_provider: ProviderKind::AppServer,
                shadow_provider: ProviderKind::BackendApi,
                differing_fields: Vec::new(),
                summary: "matched".to_string(),
            }),
        };
        let stored = resolution
            .to_storage("snapshot-test")
            .expect("serialize resolution");
        let restored = RuntimeResolution::from_storage(storage::CapabilityProvenanceRecord {
            snapshot_id: stored.snapshot_id,
            collected_at_ms: resolution.collected_at_ms,
            capability_key: stored.capability_key,
            provider: stored.provider,
            supplemental_providers_json: stored.supplemental_providers_json,
            transport_source: stored.transport_source,
            fallback_used: stored.fallback_used,
            route_status: stored.route_status,
            adapter_version: stored.adapter_version,
            detail: stored.detail,
            shadow_summary_json: stored.shadow_summary_json,
        })
        .expect("deserialize resolution");

        assert_eq!(restored, resolution);
    }
}
