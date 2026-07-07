use crate::{
    credentials::{CodexCredentials, CredentialStatus},
    endpoints::{EndpointDefinition, WHAM_USAGE},
    parsers::{self, ParsedEndpointData, ParserWarning},
};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CodexUsageResult {
    success: bool,
    queried_at: i64,
    endpoint: String,
    credential_status: CredentialStatus,
    credential_message: Option<String>,
    auth_path: String,
    auth_mode: Option<String>,
    account_id: Option<String>,
    last_refresh: Option<String>,
    windows: Vec<UsageWindow>,
    raw_response: Option<Value>,
    error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum EndpointResultSource {
    Live,
    Cache,
    Empty,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EndpointResult {
    pub key: String,
    pub endpoint: String,
    pub method: String,
    pub parser_name: String,
    pub parser_version: u16,
    pub purpose: String,
    pub ok: bool,
    pub status: Option<u16>,
    pub duration_ms: i64,
    pub raw_response: Option<Value>,
    pub parsed_response: Option<ParsedEndpointData>,
    pub parser_warnings: Vec<ParserWarning>,
    pub error: Option<String>,
    pub source: EndpointResultSource,
    pub cached_at_ms: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UsageWindow {
    name: String,
    label: String,
    used_percent: Option<f64>,
    reset_at: Option<i64>,
    reset_at_ms: Option<i64>,
    limit_window_seconds: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct CodexUsageResponse {
    rate_limit: Option<CodexRateLimit>,
}

#[derive(Debug, Deserialize)]
struct CodexRateLimit {
    primary_window: Option<CodexRateLimitWindow>,
    secondary_window: Option<CodexRateLimitWindow>,
}

#[derive(Debug, Deserialize)]
struct CodexRateLimitWindow {
    used_percent: Option<f64>,
    limit_window_seconds: Option<i64>,
    reset_at: Option<i64>,
}

pub(crate) struct QueryError {
    pub message: String,
    pub is_auth_error: bool,
    pub raw_response: Option<Value>,
}

pub(crate) fn result_from_credentials(
    credentials: &CodexCredentials,
    success: bool,
    windows: Vec<UsageWindow>,
    raw_response: Option<Value>,
    error: Option<String>,
) -> CodexUsageResult {
    CodexUsageResult {
        success,
        queried_at: crate::now_ms(),
        endpoint: WHAM_USAGE.url.to_string(),
        credential_status: credentials.status,
        credential_message: credentials.message.clone(),
        auth_path: credentials.auth_path.display().to_string(),
        auth_mode: credentials.auth_mode.clone(),
        account_id: credentials.account_id.clone(),
        last_refresh: credentials.last_refresh.clone(),
        windows,
        raw_response,
        error,
    }
}

pub(crate) fn empty_endpoint_result(
    endpoint: &EndpointDefinition,
    error: Option<String>,
) -> EndpointResult {
    EndpointResult {
        key: endpoint.key.to_string(),
        endpoint: endpoint.url.to_string(),
        method: endpoint.method.as_str().to_string(),
        parser_name: endpoint.parser.name.to_string(),
        parser_version: endpoint.parser.version,
        purpose: endpoint.purpose.to_string(),
        ok: false,
        status: None,
        duration_ms: 0,
        raw_response: None,
        parsed_response: None,
        parser_warnings: Vec::new(),
        error,
        source: EndpointResultSource::Empty,
        cached_at_ms: None,
    }
}

pub(crate) fn endpoint_url_with_query(
    endpoint: &EndpointDefinition,
    params: &[(&str, &str)],
) -> String {
    let mut url = reqwest::Url::parse(endpoint.url).expect("registered endpoint URL is valid");
    {
        let mut query = url.query_pairs_mut();
        for (key, value) in params {
            query.append_pair(key, value);
        }
    }
    url.to_string()
}

pub(crate) fn endpoint_is_auth_error(result: &EndpointResult) -> bool {
    matches!(
        result.status,
        Some(status) if status == StatusCode::UNAUTHORIZED.as_u16()
            || status == StatusCode::FORBIDDEN.as_u16()
    )
}

pub(crate) async fn query_codex_usage(
    access_token: &str,
    account_id: Option<&str>,
) -> Result<(Vec<UsageWindow>, Value), QueryError> {
    let client = reqwest::Client::new();
    let mut request = client
        .get(WHAM_USAGE.url)
        .bearer_auth(access_token)
        .header("Accept", "application/json")
        .header("User-Agent", "codex-cli")
        .timeout(Duration::from_secs(WHAM_USAGE.timeout_seconds));

    if let Some(account_id) = account_id {
        request = request.header("ChatGPT-Account-Id", account_id);
    }

    let response = request.send().await.map_err(|error| QueryError {
        message: format!("Network error while requesting Codex usage: {error}"),
        is_auth_error: false,
        raw_response: None,
    })?;

    let status = response.status();
    let raw_response = response.json::<Value>().await.map_err(|error| QueryError {
        message: format!("Failed to parse Codex usage response JSON: {error}"),
        is_auth_error: false,
        raw_response: None,
    })?;

    if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
        return Err(QueryError {
            message: format!("Codex OAuth authentication failed (HTTP {status})."),
            is_auth_error: true,
            raw_response: Some(raw_response),
        });
    }

    if !status.is_success() {
        return Err(QueryError {
            message: format!("Codex usage API returned HTTP {status}."),
            is_auth_error: false,
            raw_response: Some(raw_response),
        });
    }

    let parsed: CodexUsageResponse =
        serde_json::from_value(raw_response.clone()).map_err(|error| QueryError {
            message: format!("Unexpected Codex usage response shape: {error}"),
            is_auth_error: false,
            raw_response: Some(raw_response.clone()),
        })?;

    let mut windows = Vec::new();
    if let Some(rate_limit) = parsed.rate_limit {
        if let Some(window) = rate_limit.primary_window {
            windows.push(build_usage_window("primary", window));
        }
        if let Some(window) = rate_limit.secondary_window {
            windows.push(build_usage_window("secondary", window));
        }
    }

    Ok((windows, raw_response))
}

pub(crate) async fn query_json_endpoint(
    client: &reqwest::Client,
    endpoint: &EndpointDefinition,
    access_token: &str,
    account_id: Option<&str>,
) -> EndpointResult {
    query_json_endpoint_with_url(client, endpoint, endpoint.url, access_token, account_id).await
}

pub(crate) async fn query_json_endpoint_with_url(
    client: &reqwest::Client,
    endpoint: &EndpointDefinition,
    request_url: &str,
    access_token: &str,
    account_id: Option<&str>,
) -> EndpointResult {
    let started_at = crate::now_ms();
    let mut request = client
        .get(request_url)
        .header("Accept", "application/json")
        .header("User-Agent", "codex-cli")
        .timeout(Duration::from_secs(endpoint.timeout_seconds));

    if endpoint.auth_required {
        request = request.bearer_auth(access_token);
    }

    if let Some(account_id) = account_id {
        request = request.header("ChatGPT-Account-Id", account_id);
    }

    let response = match request.send().await {
        Ok(response) => response,
        Err(error) => {
            return EndpointResult {
                key: endpoint.key.to_string(),
                endpoint: request_url.to_string(),
                method: endpoint.method.as_str().to_string(),
                parser_name: endpoint.parser.name.to_string(),
                parser_version: endpoint.parser.version,
                purpose: endpoint.purpose.to_string(),
                ok: false,
                status: None,
                duration_ms: crate::now_ms() - started_at,
                raw_response: None,
                parsed_response: None,
                parser_warnings: Vec::new(),
                error: Some(format!("Network error: {error}")),
                source: EndpointResultSource::Live,
                cached_at_ms: None,
            };
        }
    };

    let status = response.status();
    let raw_response = match response.json::<Value>().await {
        Ok(value) => value,
        Err(error) => {
            return EndpointResult {
                key: endpoint.key.to_string(),
                endpoint: request_url.to_string(),
                method: endpoint.method.as_str().to_string(),
                parser_name: endpoint.parser.name.to_string(),
                parser_version: endpoint.parser.version,
                purpose: endpoint.purpose.to_string(),
                ok: false,
                status: Some(status.as_u16()),
                duration_ms: crate::now_ms() - started_at,
                raw_response: None,
                parsed_response: None,
                parser_warnings: Vec::new(),
                error: Some(format!("Failed to parse JSON: {error}")),
                source: EndpointResultSource::Live,
                cached_at_ms: None,
            };
        }
    };

    let (parsed_response, parser_warnings) = if status.is_success() {
        parsers::parse_endpoint(endpoint, &raw_response)
    } else {
        (None, Vec::new())
    };

    EndpointResult {
        key: endpoint.key.to_string(),
        endpoint: request_url.to_string(),
        method: endpoint.method.as_str().to_string(),
        parser_name: endpoint.parser.name.to_string(),
        parser_version: endpoint.parser.version,
        purpose: endpoint.purpose.to_string(),
        ok: status.is_success(),
        status: Some(status.as_u16()),
        duration_ms: crate::now_ms() - started_at,
        raw_response: Some(raw_response),
        parsed_response,
        parser_warnings,
        error: if status.is_success() {
            None
        } else {
            Some(format!("HTTP {status}"))
        },
        source: EndpointResultSource::Live,
        cached_at_ms: None,
    }
}

fn build_usage_window(name: &str, window: CodexRateLimitWindow) -> UsageWindow {
    UsageWindow {
        name: name.to_string(),
        label: usage_window_label(name, window.limit_window_seconds),
        used_percent: window.used_percent,
        reset_at_ms: epoch_to_ms(window.reset_at),
        reset_at: window.reset_at,
        limit_window_seconds: window.limit_window_seconds,
    }
}

fn usage_window_label(name: &str, seconds: Option<i64>) -> String {
    match (name, seconds) {
        ("primary", Some(18_000)) => "5 小时窗口".to_string(),
        ("secondary", Some(604_800)) => "每周窗口".to_string(),
        ("primary", _) => "主窗口".to_string(),
        ("secondary", _) => "次窗口".to_string(),
        _ => name.to_string(),
    }
}

fn epoch_to_ms(value: Option<i64>) -> Option<i64> {
    value.map(|epoch| {
        if epoch > 0 && epoch < 10_000_000_000 {
            epoch * 1000
        } else {
            epoch
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_seconds_epoch_to_millis() {
        assert_eq!(epoch_to_ms(Some(1_800_000_000)), Some(1_800_000_000_000));
        assert_eq!(
            epoch_to_ms(Some(1_800_000_000_000)),
            Some(1_800_000_000_000)
        );
    }

    #[test]
    fn builds_endpoint_url_with_query_params() {
        let url = endpoint_url_with_query(
            &crate::endpoints::DAILY_WORKSPACE_USAGE,
            &[("start_date", "2026-06-11"), ("end_date", "2026-06-18")],
        );

        assert_eq!(
            url,
            "https://chatgpt.com/backend-api/wham/analytics/daily-workspace-usage-counts?start_date=2026-06-11&end_date=2026-06-18"
        );
    }

    #[test]
    fn detects_endpoint_auth_errors() {
        let mut result = empty_endpoint_result(&WHAM_USAGE, None);
        result.status = Some(StatusCode::UNAUTHORIZED.as_u16());
        assert!(endpoint_is_auth_error(&result));

        result.status = Some(StatusCode::FORBIDDEN.as_u16());
        assert!(endpoint_is_auth_error(&result));

        result.status = Some(StatusCode::INTERNAL_SERVER_ERROR.as_u16());
        assert!(!endpoint_is_auth_error(&result));
    }
}
