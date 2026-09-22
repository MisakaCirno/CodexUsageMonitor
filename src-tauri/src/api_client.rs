use crate::{
    credentials::{CodexCredentials, CredentialStatus},
    endpoints::{EndpointDefinition, WHAM_USAGE},
    parsers::{self, ParsedEndpointData, ParserWarning},
};
use reqwest::StatusCode;
use serde::Serialize;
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

    let (parsed_response, _) = parsers::parse_endpoint(&WHAM_USAGE, &raw_response);
    parsers::validate_endpoint_semantics(&WHAM_USAGE, &raw_response, parsed_response.as_ref())
        .map_err(|error| QueryError {
            message: endpoint_semantic_error(&WHAM_USAGE, &error),
            is_auth_error: false,
            raw_response: Some(raw_response.clone()),
        })?;
    let Some(ParsedEndpointData::WhamUsage { windows, .. }) = parsed_response else {
        return Err(QueryError {
            message: endpoint_semantic_error(
                &WHAM_USAGE,
                &parsers::SemanticValidationError {
                    error_key: "missing_parsed_usage".to_string(),
                    message: "The quota response could not be parsed.".to_string(),
                    json_path: Some("$.rate_limit".to_string()),
                },
            ),
            is_auth_error: false,
            raw_response: Some(raw_response),
        });
    };
    let windows = windows.into_iter().map(build_usage_window).collect();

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

    endpoint_result_from_response(
        endpoint,
        request_url,
        status,
        crate::now_ms() - started_at,
        raw_response,
    )
}

fn endpoint_result_from_response(
    endpoint: &EndpointDefinition,
    request_url: &str,
    status: StatusCode,
    duration_ms: i64,
    raw_response: Value,
) -> EndpointResult {
    let (mut parsed_response, parser_warnings) = if status.is_success() {
        parsers::parse_endpoint(endpoint, &raw_response)
    } else {
        (None, Vec::new())
    };
    let semantic_error = if status.is_success() {
        parsers::validate_endpoint_semantics(endpoint, &raw_response, parsed_response.as_ref())
            .err()
    } else {
        None
    };
    if semantic_error.is_some() {
        parsed_response = None;
    }
    let ok = status.is_success() && semantic_error.is_none();
    let error = if !status.is_success() {
        Some(format!("HTTP {status}"))
    } else {
        semantic_error
            .as_ref()
            .map(|error| endpoint_semantic_error(endpoint, error))
    };

    EndpointResult {
        key: endpoint.key.to_string(),
        endpoint: request_url.to_string(),
        method: endpoint.method.as_str().to_string(),
        parser_name: endpoint.parser.name.to_string(),
        parser_version: endpoint.parser.version,
        purpose: endpoint.purpose.to_string(),
        ok,
        status: Some(status.as_u16()),
        duration_ms,
        raw_response: Some(raw_response),
        parsed_response,
        parser_warnings,
        error,
        source: EndpointResultSource::Live,
        cached_at_ms: None,
    }
}

fn build_usage_window(window: parsers::ParsedUsageWindow) -> UsageWindow {
    let name = window.window_key;
    UsageWindow {
        label: usage_window_label(&name, window.limit_window_seconds),
        name,
        used_percent: window.used_percent,
        reset_at_ms: window.reset_at_ms,
        reset_at: window.reset_at,
        limit_window_seconds: window.limit_window_seconds,
    }
}

pub(crate) fn endpoint_semantic_error(
    endpoint: &EndpointDefinition,
    error: &parsers::SemanticValidationError,
) -> String {
    format!(
        "Endpoint '{}' returned semantically unusable data: {}",
        endpoint.key, error
    )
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn semantic_failure_keeps_http_status_raw_json_and_warnings() {
        let raw = json!({ "unexpected": true });

        let result = endpoint_result_from_response(
            &crate::endpoints::DAILY_WORKSPACE_USAGE,
            crate::endpoints::DAILY_WORKSPACE_USAGE.url,
            StatusCode::OK,
            12,
            raw.clone(),
        );

        assert!(!result.ok);
        assert_eq!(result.status, Some(200));
        assert_eq!(result.duration_ms, 12);
        assert_eq!(result.raw_response, Some(raw));
        assert!(result.parsed_response.is_none());
        assert_eq!(result.parser_warnings.len(), 1);
        assert!(result
            .error
            .as_deref()
            .is_some_and(|error| error.contains("semantically unusable")));
    }

    #[test]
    fn empty_daily_data_is_a_semantically_valid_success() {
        let result = endpoint_result_from_response(
            &crate::endpoints::DAILY_WORKSPACE_USAGE,
            crate::endpoints::DAILY_WORKSPACE_USAGE.url,
            StatusCode::OK,
            8,
            json!({ "data": [] }),
        );

        assert!(result.ok);
        assert!(matches!(
            result.parsed_response,
            Some(ParsedEndpointData::DailyWorkspaceUsage { ref rows }) if rows.is_empty()
        ));
        assert!(result.error.is_none());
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
