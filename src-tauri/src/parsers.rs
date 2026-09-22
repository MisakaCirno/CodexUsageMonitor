use crate::endpoints::{
    EndpointDefinition, DAILY_WORKSPACE_USAGE, RATE_LIMIT_RESET_CREDITS, WHAM_USAGE,
};
use serde::Serialize;
use serde_json::{Map, Value};
use std::fmt;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParserWarning {
    pub parser_name: String,
    pub parser_version: u16,
    pub warning_key: String,
    pub message: String,
    pub json_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticValidationError {
    pub error_key: String,
    pub message: String,
    pub json_path: Option<String>,
}

impl fmt::Display for SemanticValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum ParsedEndpointData {
    WhamUsage {
        windows: Vec<ParsedUsageWindow>,
        access: ParsedUsageAccess,
    },
    DailyWorkspaceUsage {
        rows: Vec<DailyUsageRow>,
    },
    RateLimitResetCredits {
        available_count: Option<i64>,
        total_earned_count: Option<i64>,
        credits: Vec<ParsedResetCredit>,
    },
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedUsageAccess {
    pub plan_type: Option<String>,
    pub allowed: Option<bool>,
    pub limit_reached: Option<bool>,
    pub rate_limit_reached_type: Option<String>,
    pub rate_limit_reached_details: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedUsageWindow {
    pub window_key: String,
    pub used_percent: Option<f64>,
    pub limit_window_seconds: Option<i64>,
    pub reset_at: Option<i64>,
    pub reset_at_ms: Option<i64>,
    pub reset_after_seconds: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyUsageRow {
    pub date: String,
    pub totals: DailyUsageTotals,
    pub clients: Vec<DailyClientUsage>,
    pub models: Vec<DailyModelUsage>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyUsageTotals {
    pub users: i64,
    pub threads: i64,
    pub turns: i64,
    pub credits: f64,
    pub uncached_text_input_tokens: i64,
    pub cached_text_input_tokens: i64,
    pub text_output_tokens: i64,
    pub text_total_tokens: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyClientUsage {
    pub client_id: String,
    pub totals: DailyUsageTotals,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyModelUsage {
    pub model: String,
    pub totals: DailyModelTotals,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyModelTotals {
    pub users: i64,
    pub threads: i64,
    pub turns: i64,
    pub credits: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedResetCredit {
    pub status: String,
    pub title: String,
    pub granted_at: Option<String>,
    pub granted_at_ms: Option<i64>,
    pub expires_at: Option<String>,
    pub expires_at_ms: Option<i64>,
}

pub fn parse_endpoint(
    endpoint: &EndpointDefinition,
    raw_response: &Value,
) -> (Option<ParsedEndpointData>, Vec<ParserWarning>) {
    match endpoint.key {
        key if key == WHAM_USAGE.key => parse_wham_usage(endpoint, raw_response),
        key if key == DAILY_WORKSPACE_USAGE.key => {
            parse_daily_workspace_usage(endpoint, raw_response)
        }
        key if key == RATE_LIMIT_RESET_CREDITS.key => {
            parse_rate_limit_reset_credits(endpoint, raw_response)
        }
        _ => {
            let warning = warning(
                endpoint,
                "unsupported_endpoint",
                format!("No parser is registered for endpoint '{}'.", endpoint.key),
                None::<String>,
            );
            (None, vec![warning])
        }
    }
}

pub fn validate_endpoint_semantics(
    endpoint: &EndpointDefinition,
    raw_response: &Value,
    parsed_response: Option<&ParsedEndpointData>,
) -> Result<(), SemanticValidationError> {
    match endpoint.key {
        key if key == WHAM_USAGE.key => match parsed_response {
            Some(ParsedEndpointData::WhamUsage { windows, .. })
                if windows.iter().any(|window| {
                    window.used_percent.is_some_and(|used_percent| {
                        used_percent.is_finite() && (0.0..=100.0).contains(&used_percent)
                    })
                }) =>
            {
                Ok(())
            }
            _ => Err(semantic_error(
                "missing_usable_quota_window",
                "No quota window contains a used_percent value between 0 and 100.",
                Some("$.rate_limit"),
            )),
        },
        key if key == DAILY_WORKSPACE_USAGE.key => {
            let Some(items) = raw_response
                .as_object()
                .and_then(|root| root.get("data"))
                .and_then(Value::as_array)
            else {
                return Err(semantic_error(
                    "missing_daily_data_array",
                    "The daily workspace response does not contain a data array.",
                    Some("$.data"),
                ));
            };
            if items.is_empty() {
                return Ok(());
            }
            match parsed_response {
                Some(ParsedEndpointData::DailyWorkspaceUsage { rows }) if !rows.is_empty() => {
                    Ok(())
                }
                _ => Err(semantic_error(
                    "missing_usable_daily_row",
                    "The non-empty daily workspace response contains no row with a usable date.",
                    Some("$.data"),
                )),
            }
        }
        key if key == RATE_LIMIT_RESET_CREDITS.key => {
            let available_count = raw_response
                .as_object()
                .and_then(|root| non_negative_integer(root.get("available_count")));
            match (available_count, parsed_response) {
                (
                    Some(raw_count),
                    Some(ParsedEndpointData::RateLimitResetCredits {
                        available_count: parsed_count,
                        ..
                    }),
                ) if Some(raw_count) == *parsed_count => Ok(()),
                _ => Err(semantic_error(
                    "invalid_available_count",
                    "The reset-credit response does not contain a non-negative integer available_count.",
                    Some("$.available_count"),
                )),
            }
        }
        _ => Err(semantic_error(
            "unsupported_endpoint",
            format!(
                "No semantic validator is registered for endpoint '{}'.",
                endpoint.key
            ),
            None::<String>,
        )),
    }
}

fn parse_wham_usage(
    endpoint: &EndpointDefinition,
    raw_response: &Value,
) -> (Option<ParsedEndpointData>, Vec<ParserWarning>) {
    let mut warnings = Vec::new();
    let Some(root) = raw_response.as_object() else {
        warnings.push(warning(
            endpoint,
            "root_not_object",
            "Expected wham usage response root to be an object.",
            Some("$"),
        ));
        return (None, warnings);
    };
    let access = parse_usage_access(root);

    let Some(rate_limit) = object_field(root, "rate_limit") else {
        warnings.push(warning(
            endpoint,
            "missing_rate_limit",
            "Missing rate_limit object.",
            Some("$.rate_limit"),
        ));
        return (
            Some(ParsedEndpointData::WhamUsage {
                windows: Vec::new(),
                access,
            }),
            warnings,
        );
    };

    let mut windows = Vec::new();
    let primary_window = object_field(rate_limit, "primary_window");
    match primary_window {
        Some(window) => windows.push(parse_usage_window(
            endpoint,
            "primary",
            window,
            "$.rate_limit.primary_window",
            &mut warnings,
        )),
        None => warnings.push(warning(
            endpoint,
            "missing_rate_limit_window",
            "Missing primary_window object.",
            Some("$.rate_limit.primary_window"),
        )),
    }

    match object_field(rate_limit, "secondary_window") {
        Some(window) => windows.push(parse_usage_window(
            endpoint,
            "secondary",
            window,
            "$.rate_limit.secondary_window",
            &mut warnings,
        )),
        None if !primary_window.is_some_and(|window| {
            number_i64(window.get("limit_window_seconds")) == Some(604_800)
        }) =>
        {
            warnings.push(warning(
                endpoint,
                "missing_rate_limit_window",
                "Missing secondary_window object.",
                Some("$.rate_limit.secondary_window"),
            ))
        }
        None => {}
    }

    (
        Some(ParsedEndpointData::WhamUsage { windows, access }),
        warnings,
    )
}

fn parse_usage_access(root: &Map<String, Value>) -> ParsedUsageAccess {
    let rate_limit = object_field(root, "rate_limit");
    let reached_type = object_field(root, "rate_limit_reached_type");

    ParsedUsageAccess {
        plan_type: optional_string_field(root, "plan_type"),
        allowed: rate_limit.and_then(|value| bool_field(value, "allowed")),
        limit_reached: rate_limit.and_then(|value| bool_field(value, "limit_reached")),
        rate_limit_reached_type: reached_type
            .and_then(|value| optional_string_field(value, "type")),
        rate_limit_reached_details: reached_type
            .and_then(|value| optional_string_field(value, "details")),
    }
}

fn parse_usage_window(
    endpoint: &EndpointDefinition,
    window_key: &str,
    window: &Map<String, Value>,
    path: &str,
    warnings: &mut Vec<ParserWarning>,
) -> ParsedUsageWindow {
    warn_if_missing(endpoint, window, "used_percent", path, warnings);
    warn_if_missing(endpoint, window, "limit_window_seconds", path, warnings);
    warn_if_missing(endpoint, window, "reset_at", path, warnings);

    let reset_at = number_i64(window.get("reset_at"));
    ParsedUsageWindow {
        window_key: window_key.to_string(),
        used_percent: number_f64(window.get("used_percent")),
        limit_window_seconds: number_i64(window.get("limit_window_seconds")),
        reset_at,
        reset_at_ms: epoch_to_ms(reset_at),
        reset_after_seconds: number_i64(window.get("reset_after_seconds")),
    }
}

fn parse_daily_workspace_usage(
    endpoint: &EndpointDefinition,
    raw_response: &Value,
) -> (Option<ParsedEndpointData>, Vec<ParserWarning>) {
    let mut warnings = Vec::new();
    let Some(root) = raw_response.as_object() else {
        warnings.push(warning(
            endpoint,
            "root_not_object",
            "Expected daily workspace usage response root to be an object.",
            Some("$"),
        ));
        return (None, warnings);
    };

    let Some(data) = root.get("data") else {
        warnings.push(warning(
            endpoint,
            "missing_data",
            "Missing data array.",
            Some("$.data"),
        ));
        return (
            Some(ParsedEndpointData::DailyWorkspaceUsage { rows: Vec::new() }),
            warnings,
        );
    };

    let Some(items) = data.as_array() else {
        warnings.push(warning(
            endpoint,
            "data_not_array",
            "Expected data to be an array.",
            Some("$.data"),
        ));
        return (
            Some(ParsedEndpointData::DailyWorkspaceUsage { rows: Vec::new() }),
            warnings,
        );
    };

    let mut rows = Vec::new();
    for (index, value) in items.iter().enumerate() {
        let path = format!("$.data[{index}]");
        let Some(row) = value.as_object() else {
            warnings.push(warning(
                endpoint,
                "daily_row_not_object",
                "Expected daily usage row to be an object.",
                Some(path),
            ));
            continue;
        };

        let date = string_field(row, "date");
        if date.is_empty() {
            warnings.push(warning(
                endpoint,
                "missing_daily_date",
                "Skipping daily usage row without a date.",
                Some(format!("{path}.date")),
            ));
            continue;
        }

        let totals = match object_field(row, "totals") {
            Some(totals) => parse_daily_totals(totals),
            None => {
                warnings.push(warning(
                    endpoint,
                    "missing_daily_totals",
                    "Missing totals object; falling back to row-level fields.",
                    Some(format!("{path}.totals")),
                ));
                parse_daily_totals(row)
            }
        };

        rows.push(DailyUsageRow {
            date,
            totals,
            clients: parse_client_rows(endpoint, row.get("clients"), &path, &mut warnings),
            models: parse_model_rows(endpoint, row.get("models"), &path, &mut warnings),
        });
    }

    rows.sort_by(|a, b| a.date.cmp(&b.date));
    (
        Some(ParsedEndpointData::DailyWorkspaceUsage { rows }),
        warnings,
    )
}

fn parse_rate_limit_reset_credits(
    endpoint: &EndpointDefinition,
    raw_response: &Value,
) -> (Option<ParsedEndpointData>, Vec<ParserWarning>) {
    let mut warnings = Vec::new();
    let Some(root) = raw_response.as_object() else {
        warnings.push(warning(
            endpoint,
            "root_not_object",
            "Expected reset credits response root to be an object.",
            Some("$"),
        ));
        return (None, warnings);
    };

    warn_if_missing(endpoint, root, "available_count", "$", &mut warnings);
    warn_if_missing(endpoint, root, "total_earned_count", "$", &mut warnings);
    warn_if_missing(endpoint, root, "credits", "$", &mut warnings);

    let mut credits = Vec::new();
    match root.get("credits").and_then(Value::as_array) {
        Some(items) => {
            for (index, value) in items.iter().enumerate() {
                let path = format!("$.credits[{index}]");
                let Some(credit) = value.as_object() else {
                    warnings.push(warning(
                        endpoint,
                        "reset_credit_not_object",
                        "Expected reset credit item to be an object.",
                        Some(path),
                    ));
                    continue;
                };

                for key in ["status", "title", "granted_at", "expires_at"] {
                    warn_if_missing(endpoint, credit, key, &path, &mut warnings);
                }

                let granted_at = optional_string_field(credit, "granted_at");
                let expires_at = optional_string_field(credit, "expires_at");
                credits.push(ParsedResetCredit {
                    status: string_field(credit, "status"),
                    title: string_field(credit, "title"),
                    granted_at_ms: parse_rfc3339_ms(granted_at.as_deref()),
                    granted_at,
                    expires_at_ms: parse_rfc3339_ms(expires_at.as_deref()),
                    expires_at,
                });
            }
        }
        None if root.contains_key("credits") => warnings.push(warning(
            endpoint,
            "credits_not_array",
            "Expected credits to be an array.",
            Some("$.credits"),
        )),
        None => {}
    }

    (
        Some(ParsedEndpointData::RateLimitResetCredits {
            available_count: number_i64(root.get("available_count")),
            total_earned_count: number_i64(root.get("total_earned_count")),
            credits,
        }),
        warnings,
    )
}

fn parse_client_rows(
    endpoint: &EndpointDefinition,
    value: Option<&Value>,
    parent_path: &str,
    warnings: &mut Vec<ParserWarning>,
) -> Vec<DailyClientUsage> {
    let Some(value) = value else {
        return Vec::new();
    };

    let Some(items) = value.as_array() else {
        warnings.push(warning(
            endpoint,
            "clients_not_array",
            "Expected clients to be an array.",
            Some(format!("{parent_path}.clients")),
        ));
        return Vec::new();
    };

    items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let path = format!("{parent_path}.clients[{index}]");
            let Some(client) = item.as_object() else {
                warnings.push(warning(
                    endpoint,
                    "client_row_not_object",
                    "Expected client row to be an object.",
                    Some(path),
                ));
                return None;
            };

            let client_id = string_field(client, "client_id");
            let client_id = if client_id.is_empty() {
                warnings.push(warning(
                    endpoint,
                    "missing_client_id",
                    "Client row is missing client_id; using unknown.",
                    Some(format!("{path}.client_id")),
                ));
                "unknown".to_string()
            } else {
                client_id
            };

            Some(DailyClientUsage {
                client_id,
                totals: parse_daily_totals(client),
            })
        })
        .collect()
}

fn parse_model_rows(
    endpoint: &EndpointDefinition,
    value: Option<&Value>,
    parent_path: &str,
    warnings: &mut Vec<ParserWarning>,
) -> Vec<DailyModelUsage> {
    let Some(value) = value else {
        return Vec::new();
    };

    let Some(items) = value.as_array() else {
        warnings.push(warning(
            endpoint,
            "models_not_array",
            "Expected models to be an array.",
            Some(format!("{parent_path}.models")),
        ));
        return Vec::new();
    };

    items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let path = format!("{parent_path}.models[{index}]");
            let Some(model) = item.as_object() else {
                warnings.push(warning(
                    endpoint,
                    "model_row_not_object",
                    "Expected model row to be an object.",
                    Some(path),
                ));
                return None;
            };

            let model_name = string_field(model, "model");
            let model_name = if model_name.is_empty() {
                warnings.push(warning(
                    endpoint,
                    "missing_model",
                    "Model row is missing model; using unknown.",
                    Some(format!("{path}.model")),
                ));
                "unknown".to_string()
            } else {
                model_name
            };

            Some(DailyModelUsage {
                model: model_name,
                totals: parse_model_totals(model),
            })
        })
        .collect()
}

fn parse_daily_totals(value: &Map<String, Value>) -> DailyUsageTotals {
    DailyUsageTotals {
        users: number_i64(value.get("users")).unwrap_or_default(),
        threads: number_i64(value.get("threads")).unwrap_or_default(),
        turns: number_i64(value.get("turns")).unwrap_or_default(),
        credits: number_f64(value.get("credits")).unwrap_or_default(),
        uncached_text_input_tokens: number_i64(value.get("uncached_text_input_tokens"))
            .unwrap_or_default(),
        cached_text_input_tokens: number_i64(value.get("cached_text_input_tokens"))
            .unwrap_or_default(),
        text_output_tokens: number_i64(value.get("text_output_tokens")).unwrap_or_default(),
        text_total_tokens: number_i64(value.get("text_total_tokens")).unwrap_or_default(),
    }
}

fn parse_model_totals(value: &Map<String, Value>) -> DailyModelTotals {
    DailyModelTotals {
        users: number_i64(value.get("users")).unwrap_or_default(),
        threads: number_i64(value.get("threads")).unwrap_or_default(),
        turns: number_i64(value.get("turns")).unwrap_or_default(),
        credits: number_f64(value.get("credits")).unwrap_or_default(),
    }
}

fn object_field<'a>(record: &'a Map<String, Value>, key: &str) -> Option<&'a Map<String, Value>> {
    record.get(key).and_then(Value::as_object)
}

fn string_field(record: &Map<String, Value>, key: &str) -> String {
    record
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn optional_string_field(record: &Map<String, Value>, key: &str) -> Option<String> {
    record
        .get(key)
        .and_then(Value::as_str)
        .map(ToString::to_string)
}

fn bool_field(record: &Map<String, Value>, key: &str) -> Option<bool> {
    record.get(key).and_then(Value::as_bool)
}

fn number_i64(value: Option<&Value>) -> Option<i64> {
    match value {
        Some(Value::Number(number)) => number
            .as_i64()
            .or_else(|| number.as_f64().map(|value| value.round() as i64)),
        Some(Value::String(text)) => text.parse::<i64>().ok(),
        _ => None,
    }
}

fn non_negative_integer(value: Option<&Value>) -> Option<i64> {
    match value {
        Some(Value::Number(number)) => number.as_i64().filter(|value| *value >= 0),
        Some(Value::String(text)) => text.parse::<i64>().ok().filter(|value| *value >= 0),
        _ => None,
    }
}

fn number_f64(value: Option<&Value>) -> Option<f64> {
    match value {
        Some(Value::Number(number)) => number.as_f64(),
        Some(Value::String(text)) => text.parse::<f64>().ok(),
        _ => None,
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

fn parse_rfc3339_ms(value: Option<&str>) -> Option<i64> {
    value.and_then(|text| {
        chrono::DateTime::parse_from_rfc3339(text)
            .ok()
            .map(|datetime| datetime.timestamp_millis())
    })
}

fn warn_if_missing(
    endpoint: &EndpointDefinition,
    record: &Map<String, Value>,
    key: &str,
    parent_path: &str,
    warnings: &mut Vec<ParserWarning>,
) {
    if !record.contains_key(key) {
        warnings.push(warning(
            endpoint,
            "missing_field",
            format!("Missing field {key}."),
            Some(format!("{parent_path}.{key}")),
        ));
    }
}

fn warning(
    endpoint: &EndpointDefinition,
    warning_key: &str,
    message: impl Into<String>,
    json_path: Option<impl Into<String>>,
) -> ParserWarning {
    ParserWarning {
        parser_name: endpoint.parser.name.to_string(),
        parser_version: endpoint.parser.version,
        warning_key: warning_key.to_string(),
        message: message.into(),
        json_path: json_path.map(Into::into),
    }
}

fn semantic_error(
    error_key: &str,
    message: impl Into<String>,
    json_path: Option<impl Into<String>>,
) -> SemanticValidationError {
    SemanticValidationError {
        error_key: error_key.to_string(),
        message: message.into(),
        json_path: json_path.map(Into::into),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_wham_usage_windows() {
        let raw = json!({
            "rate_limit": {
                "primary_window": {
                    "used_percent": 12.5,
                    "limit_window_seconds": 18000,
                    "reset_at": 1800000000,
                    "reset_after_seconds": 300
                },
                "secondary_window": {
                    "used_percent": 50,
                    "limit_window_seconds": 604800,
                    "reset_at": 1_800_000_000_000i64
                }
            }
        });

        let (parsed, warnings) = parse_endpoint(&WHAM_USAGE, &raw);
        assert!(warnings.is_empty());
        let Some(ParsedEndpointData::WhamUsage { windows, .. }) = parsed else {
            panic!("expected wham usage parsed data");
        };

        assert_eq!(windows.len(), 2);
        assert_eq!(windows[0].window_key, "primary");
        assert_eq!(windows[0].used_percent, Some(12.5));
        assert_eq!(windows[0].reset_at_ms, Some(1_800_000_000_000));
        assert_eq!(windows[1].window_key, "secondary");
        assert_eq!(windows[1].reset_at_ms, Some(1_800_000_000_000));
    }

    #[test]
    fn accepts_weekly_only_primary_window_without_shape_warning() {
        let raw = json!({
            "plan_type": "pro",
            "rate_limit": {
                "allowed": true,
                "limit_reached": false,
                "primary_window": {
                    "used_percent": 58,
                    "limit_window_seconds": 604800,
                    "reset_at": 1_800_000_000
                },
                "secondary_window": null
            }
        });

        let (parsed, warnings) = parse_endpoint(&WHAM_USAGE, &raw);
        assert!(warnings.is_empty());
        let Some(ParsedEndpointData::WhamUsage { windows, access }) = parsed else {
            panic!("expected wham usage parsed data");
        };

        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].window_key, "primary");
        assert_eq!(windows[0].limit_window_seconds, Some(604_800));
        assert_eq!(access.plan_type.as_deref(), Some("pro"));
        assert_eq!(access.allowed, Some(true));
    }

    #[test]
    fn parses_free_plan_limit_state_and_monthly_window() {
        let raw = json!({
            "plan_type": "free",
            "rate_limit": {
                "allowed": false,
                "limit_reached": true,
                "primary_window": {
                    "used_percent": 100,
                    "limit_window_seconds": 2_592_000,
                    "reset_at": 1_786_290_910,
                    "reset_after_seconds": 2_588_767
                },
                "secondary_window": null
            },
            "rate_limit_reached_type": {
                "type": "rate_limit_reached",
                "details": "default"
            }
        });

        let (parsed, warnings) = parse_endpoint(&WHAM_USAGE, &raw);
        let Some(ParsedEndpointData::WhamUsage { windows, access }) = parsed else {
            panic!("expected wham usage parsed data");
        };

        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].warning_key, "missing_rate_limit_window");
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].limit_window_seconds, Some(2_592_000));
        assert_eq!(access.plan_type.as_deref(), Some("free"));
        assert_eq!(access.allowed, Some(false));
        assert_eq!(access.limit_reached, Some(true));
        assert_eq!(
            access.rate_limit_reached_type.as_deref(),
            Some("rate_limit_reached")
        );
        assert_eq!(
            access.rate_limit_reached_details.as_deref(),
            Some("default")
        );
    }

    #[test]
    fn parses_daily_workspace_rows_with_clients_and_models() {
        let raw = json!({
            "data": [{
                "date": "2026-06-17",
                "totals": {
                    "users": 1,
                    "threads": 2,
                    "turns": 3,
                    "credits": 4.5,
                    "uncached_text_input_tokens": 100,
                    "cached_text_input_tokens": 50,
                    "text_output_tokens": 25,
                    "text_total_tokens": 175
                },
                "clients": [{
                    "client_id": "codex",
                    "users": 1,
                    "threads": 2,
                    "turns": 3,
                    "credits": 4,
                    "uncached_text_input_tokens": 10,
                    "cached_text_input_tokens": 5,
                    "text_output_tokens": 2,
                    "text_total_tokens": 17
                }],
                "models": [{
                    "model": "gpt-5.5",
                    "users": 1,
                    "threads": 2,
                    "turns": 3,
                    "credits": 4
                }]
            }]
        });

        let (parsed, warnings) = parse_endpoint(&DAILY_WORKSPACE_USAGE, &raw);
        assert!(warnings.is_empty());
        let Some(ParsedEndpointData::DailyWorkspaceUsage { rows }) = parsed else {
            panic!("expected daily workspace parsed data");
        };

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].date, "2026-06-17");
        assert_eq!(rows[0].totals.text_total_tokens, 175);
        assert_eq!(rows[0].clients[0].client_id, "codex");
        assert_eq!(rows[0].models[0].model, "gpt-5.5");
    }

    #[test]
    fn parses_rate_limit_reset_credits_without_private_identifiers() {
        let raw = json!({
            "credits": [{
                "id": "hidden-id",
                "reset_type": "full",
                "status": "available",
                "granted_at": "2026-06-26T15:54:54Z",
                "expires_at": "2026-07-26T15:54:54Z",
                "profile_image_url": "https://example.invalid/avatar.png",
                "profile_user_id": "hidden-user",
                "title": "Full reset (Weekly + 5 hr)",
                "description": "Hidden in parsed data"
            }],
            "available_count": 1,
            "total_earned_count": 0
        });

        let (parsed, warnings) = parse_endpoint(&RATE_LIMIT_RESET_CREDITS, &raw);
        assert!(warnings.is_empty());
        let Some(ParsedEndpointData::RateLimitResetCredits {
            available_count,
            total_earned_count,
            credits,
        }) = parsed
        else {
            panic!("expected reset credits parsed data");
        };

        assert_eq!(available_count, Some(1));
        assert_eq!(total_earned_count, Some(0));
        assert_eq!(credits.len(), 1);
        assert_eq!(credits[0].status, "available");
        assert_eq!(credits[0].title, "Full reset (Weekly + 5 hr)");
        assert!(credits[0].granted_at_ms.is_some());
        assert!(credits[0].expires_at_ms > credits[0].granted_at_ms);
    }

    #[test]
    fn serializes_reset_credit_counts_as_camel_case() {
        let parsed = ParsedEndpointData::RateLimitResetCredits {
            available_count: Some(1),
            total_earned_count: Some(0),
            credits: Vec::new(),
        };

        let value = serde_json::to_value(parsed).expect("parsed data serializes");
        assert_eq!(value["kind"], "rate_limit_reset_credits");
        assert_eq!(value["availableCount"], 1);
        assert_eq!(value["totalEarnedCount"], 0);
        assert!(value.get("available_count").is_none());
        assert!(value.get("total_earned_count").is_none());
    }

    #[test]
    fn emits_warnings_for_shape_drift() {
        let raw = json!({ "unexpected": true });

        let (parsed, warnings) = parse_endpoint(&DAILY_WORKSPACE_USAGE, &raw);
        assert!(matches!(
            parsed,
            Some(ParsedEndpointData::DailyWorkspaceUsage { .. })
        ));
        assert_eq!(warnings.len(), 1);
        assert_eq!(warnings[0].warning_key, "missing_data");
        assert_eq!(warnings[0].parser_name, "daily_workspace_usage");
        assert_eq!(warnings[0].parser_version, 1);
    }

    #[test]
    fn semantic_validation_accepts_weekly_only_quota_and_empty_daily_data() {
        let weekly = json!({
            "rate_limit": {
                "primary_window": {
                    "used_percent": 42,
                    "limit_window_seconds": 604800
                },
                "secondary_window": null
            }
        });
        let (weekly_parsed, _) = parse_endpoint(&WHAM_USAGE, &weekly);
        assert!(validate_endpoint_semantics(&WHAM_USAGE, &weekly, weekly_parsed.as_ref()).is_ok());

        let empty_daily = json!({ "data": [] });
        let (daily_parsed, _) = parse_endpoint(&DAILY_WORKSPACE_USAGE, &empty_daily);
        assert!(validate_endpoint_semantics(
            &DAILY_WORKSPACE_USAGE,
            &empty_daily,
            daily_parsed.as_ref()
        )
        .is_ok());
    }

    #[test]
    fn semantic_validation_rejects_shape_drift_and_invalid_reset_counts() {
        let missing_quota = json!({ "rate_limit": {} });
        let (quota_parsed, _) = parse_endpoint(&WHAM_USAGE, &missing_quota);
        assert_eq!(
            validate_endpoint_semantics(&WHAM_USAGE, &missing_quota, quota_parsed.as_ref())
                .expect_err("quota must be invalid")
                .error_key,
            "missing_usable_quota_window"
        );

        for used_percent in [-1.0, 101.0] {
            let out_of_range_quota = json!({
                "rate_limit": {
                    "primary_window": { "used_percent": used_percent }
                }
            });
            let (quota_parsed, _) = parse_endpoint(&WHAM_USAGE, &out_of_range_quota);
            assert_eq!(
                validate_endpoint_semantics(
                    &WHAM_USAGE,
                    &out_of_range_quota,
                    quota_parsed.as_ref(),
                )
                .expect_err("out-of-range quota percentage must be invalid")
                .error_key,
                "missing_usable_quota_window"
            );
        }

        let missing_daily = json!({ "rows": [] });
        let (daily_parsed, _) = parse_endpoint(&DAILY_WORKSPACE_USAGE, &missing_daily);
        assert_eq!(
            validate_endpoint_semantics(
                &DAILY_WORKSPACE_USAGE,
                &missing_daily,
                daily_parsed.as_ref()
            )
            .expect_err("daily data must be invalid")
            .error_key,
            "missing_daily_data_array"
        );

        for raw in [
            json!({}),
            json!({ "available_count": -1 }),
            json!({ "available_count": 1.5 }),
        ] {
            let (parsed, _) = parse_endpoint(&RATE_LIMIT_RESET_CREDITS, &raw);
            assert_eq!(
                validate_endpoint_semantics(&RATE_LIMIT_RESET_CREDITS, &raw, parsed.as_ref())
                    .expect_err("reset count must be invalid")
                    .error_key,
                "invalid_available_count"
            );
        }
    }
}
