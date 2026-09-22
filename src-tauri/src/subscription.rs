use crate::storage;
use chrono::{DateTime, Datelike, Duration, Local, Months, NaiveDate, TimeZone, Utc};
use serde::Serialize;
use serde_json::Value;
use std::path::Path;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ManualSubscriptionInfo {
    pub chatgpt_plan: String,
    pub billing_period: Option<String>,
    pub billing_period_label: Option<String>,
    pub renewal_or_expiration_date: String,
    pub renewal_or_expiration_date_ms: Option<i64>,
    pub renewal_or_expiration_at_ms: Option<i64>,
    pub status: String,
    pub status_label: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionImportPreview {
    pub recognized: bool,
    pub importable: bool,
    pub source: String,
    pub message: String,
    pub chatgpt_plan: String,
    pub billing_period: Option<String>,
    pub billing_period_label: Option<String>,
    pub renewal_or_expiration_date: String,
    pub renewal_or_expiration_at_ms: Option<i64>,
    pub status: String,
    pub status_label: String,
    pub active: Option<bool>,
    pub account_structure: Option<String>,
    pub account_plan_type: Option<String>,
    pub subscription_plan: Option<String>,
    pub checked_at_ms: Option<i64>,
    pub raw_text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedSubscriptionText {
    pub chatgpt_plan: String,
    pub renewal_or_expiration_date: NaiveDate,
    pub status: String,
}

pub fn sync_subscription_period(
    db_path: &Path,
    subscription: &ManualSubscriptionInfo,
    observed_at_ms: i64,
) -> Result<storage::SubscriptionPeriodRecord, String> {
    let api_period_end_at_ms = subscription
        .renewal_or_expiration_at_ms
        .or(subscription.renewal_or_expiration_date_ms)
        .ok_or_else(|| "Subscription period has no usable end time.".to_string())?;
    let billing_period = subscription.billing_period.as_deref().unwrap_or("monthly");
    let api_period_start_at_ms =
        subscription_period_start_at_ms(api_period_end_at_ms, billing_period)
            .ok_or_else(|| "Subscription period start could not be calculated.".to_string())?;

    storage::upsert_subscription_period(
        db_path,
        &storage::NewSubscriptionPeriod {
            chatgpt_plan: subscription.chatgpt_plan.clone(),
            billing_period: billing_period.to_string(),
            renewal_status: subscription.status.clone(),
            source: subscription.source.clone(),
            api_period_start_at_ms,
            api_period_end_at_ms,
            observed_at_ms,
        },
    )
}

pub fn record_subscription_availability(
    db_path: &Path,
    available_at_ms: i64,
) -> Result<Option<storage::SubscriptionPeriodRecord>, String> {
    storage::record_subscription_availability(db_path, available_at_ms)
}

pub(crate) fn subscription_period_start_at_ms(end_at_ms: i64, billing_period: &str) -> Option<i64> {
    let end = DateTime::<Utc>::from_timestamp_millis(end_at_ms)?;
    let start = match billing_period {
        "yearly" => end.checked_sub_months(Months::new(12))?,
        "weekly" => end.checked_sub_signed(Duration::days(7))?,
        "daily" => end.checked_sub_signed(Duration::days(1))?,
        _ => end.checked_sub_months(Months::new(1))?,
    };
    Some(start.timestamp_millis())
}

#[derive(Debug, Clone, Copy)]
struct JsonSubscriptionDate {
    date: NaiveDate,
    at_ms: Option<i64>,
    status: &'static str,
}

pub fn manual_subscription_info(
    raw_text: &str,
    chatgpt_plan: &str,
    billing_period: &str,
    renewal_or_expiration_date: &str,
    renewal_or_expiration_at_ms: Option<i64>,
) -> Option<ManualSubscriptionInfo> {
    let parsed_text = parse_subscription_text(raw_text);
    let precise_date = renewal_or_expiration_at_ms.and_then(local_date_from_epoch_ms);
    let has_explicit_fields = !chatgpt_plan.trim().is_empty()
        || !billing_period.trim().is_empty()
        || !renewal_or_expiration_date.trim().is_empty()
        || renewal_or_expiration_at_ms.is_some();
    let chatgpt_plan = non_empty(chatgpt_plan).or_else(|| {
        parsed_text
            .as_ref()
            .map(|parsed| parsed.chatgpt_plan.clone())
    })?;
    let renewal_or_expiration_date =
        parse_date_input(renewal_or_expiration_date).or_else(|| {
            precise_date.or_else(|| {
                parsed_text
                    .as_ref()
                    .map(|parsed| parsed.renewal_or_expiration_date)
            })
        })?;
    let renewal_or_expiration_at_ms =
        matching_precise_epoch_ms(renewal_or_expiration_at_ms, renewal_or_expiration_date);
    let status = parsed_text
        .as_ref()
        .map(|parsed| parsed.status.as_str())
        .unwrap_or("expires");
    let source = if has_explicit_fields {
        "manual_fields"
    } else {
        "manual_text"
    };
    let billing_period = normalize_billing_period(billing_period);
    let billing_period_label = billing_period.as_deref().map(format_billing_period_label);

    Some(ManualSubscriptionInfo {
        chatgpt_plan,
        billing_period,
        billing_period_label,
        renewal_or_expiration_date: renewal_or_expiration_date.format("%Y-%m-%d").to_string(),
        renewal_or_expiration_date_ms: renewal_or_expiration_at_ms
            .or_else(|| local_date_ms(renewal_or_expiration_date)),
        renewal_or_expiration_at_ms,
        status: status.to_string(),
        status_label: renewal_status_label(status).to_string(),
        source: source.to_string(),
    })
}

pub fn parse_subscription_text(raw_text: &str) -> Option<ParsedSubscriptionText> {
    let text = raw_text.trim();
    if text.is_empty() {
        return None;
    }

    let chatgpt_plan = chatgpt_plan(text)?;
    let renewal_or_expiration_date = first_date(text)?;
    let status = renewal_status(text);

    Some(ParsedSubscriptionText {
        chatgpt_plan,
        status: status.to_string(),
        renewal_or_expiration_date,
    })
}

pub fn parse_subscription_import(raw_text: &str) -> SubscriptionImportPreview {
    let text = raw_text.trim();
    if text.is_empty() {
        return SubscriptionImportPreview::empty("请先粘贴脚本返回的 JSON。");
    }

    if let Some(preview) = parse_subscription_import_json(text) {
        return preview;
    }

    if let Some(parsed) = parse_subscription_text(text) {
        return SubscriptionImportPreview::from_manual_text(text, parsed);
    }

    SubscriptionImportPreview::empty("没有识别到可导入的订阅信息。")
}

pub fn normalized_subscription_fields(
    raw_text: String,
    chatgpt_plan: String,
    billing_period: String,
    renewal_or_expiration_date: String,
    renewal_or_expiration_at_ms: Option<i64>,
) -> (String, String, String, String, Option<i64>) {
    let raw_text = raw_text.trim().to_string();
    let parsed_text = parse_subscription_text(&raw_text);
    let renewal_or_expiration_at_ms = normalize_epoch_ms(renewal_or_expiration_at_ms);
    let precise_date = renewal_or_expiration_at_ms.and_then(local_date_from_epoch_ms);
    let chatgpt_plan = non_empty(&chatgpt_plan)
        .or_else(|| {
            parsed_text
                .as_ref()
                .map(|parsed| parsed.chatgpt_plan.clone())
        })
        .unwrap_or_default();
    let renewal_or_expiration_date = parse_date_input(&renewal_or_expiration_date)
        .or(precise_date)
        .or_else(|| {
            parsed_text
                .as_ref()
                .map(|parsed| parsed.renewal_or_expiration_date)
        })
        .map(|date| date.format("%Y-%m-%d").to_string())
        .unwrap_or_default();
    let renewal_or_expiration_at_ms = parse_date_input(&renewal_or_expiration_date)
        .and_then(|date| matching_precise_epoch_ms(renewal_or_expiration_at_ms, date));
    let billing_period = normalize_billing_period(&billing_period).unwrap_or_default();

    (
        raw_text,
        chatgpt_plan,
        billing_period,
        renewal_or_expiration_date,
        renewal_or_expiration_at_ms,
    )
}

impl SubscriptionImportPreview {
    fn empty(message: &str) -> Self {
        Self {
            recognized: false,
            importable: false,
            source: "unknown".to_string(),
            message: message.to_string(),
            chatgpt_plan: String::new(),
            billing_period: None,
            billing_period_label: None,
            renewal_or_expiration_date: String::new(),
            renewal_or_expiration_at_ms: None,
            status: "unknown".to_string(),
            status_label: renewal_status_label("unknown").to_string(),
            active: None,
            account_structure: None,
            account_plan_type: None,
            subscription_plan: None,
            checked_at_ms: None,
            raw_text: String::new(),
        }
    }

    fn from_manual_text(raw_text: &str, parsed: ParsedSubscriptionText) -> Self {
        let renewal_or_expiration_date = date_string(parsed.renewal_or_expiration_date);
        Self {
            recognized: true,
            importable: true,
            source: "manual_text".to_string(),
            message: "已识别旧格式订阅文本。".to_string(),
            chatgpt_plan: parsed.chatgpt_plan,
            billing_period: None,
            billing_period_label: None,
            renewal_or_expiration_date,
            renewal_or_expiration_at_ms: None,
            status_label: renewal_status_label(&parsed.status).to_string(),
            status: parsed.status,
            active: None,
            account_structure: None,
            account_plan_type: None,
            subscription_plan: None,
            checked_at_ms: None,
            raw_text: raw_text.trim().to_string(),
        }
    }
}

fn parse_subscription_import_json(text: &str) -> Option<SubscriptionImportPreview> {
    let payload = serde_json::from_str::<Value>(text).ok()?;
    let checked_at_ms = json_timestamp_ms(payload.get("checked_at"));
    let mut fallback = None;

    for candidate in subscription_json_candidate_nodes(&payload) {
        let Some(preview) = parse_subscription_json_node(candidate, checked_at_ms) else {
            continue;
        };

        if preview.importable {
            return Some(preview);
        }

        fallback.get_or_insert(preview);
    }

    fallback
}

fn subscription_json_candidate_nodes(payload: &Value) -> Vec<&Value> {
    let mut candidates = Vec::new();

    if let Some(default_account) = payload
        .get("default_account")
        .filter(|value| value.is_object())
    {
        candidates.push(default_account);
    }

    if let Some(default_account) = payload.get("default").filter(|value| value.is_object()) {
        candidates.push(default_account);
    }

    if let Some(accounts) = payload.get("accounts").and_then(Value::as_array) {
        candidates.extend(accounts.iter().filter(|value| value.is_object()));
    }

    if let Some(accounts) = payload.get("accounts").and_then(Value::as_object) {
        candidates.extend(accounts.values().filter(|value| value.is_object()));
    }

    if payload.get("entitlement").is_some() || payload.get("account").is_some() {
        candidates.push(payload);
    }

    candidates
}

fn parse_subscription_json_node(
    node: &Value,
    checked_at_ms: Option<i64>,
) -> Option<SubscriptionImportPreview> {
    let entitlement = node.get("entitlement").filter(|value| value.is_object());
    let account = node.get("account").filter(|value| value.is_object());
    let active = json_bool(entitlement, "has_active_subscription");
    let account_structure =
        json_string(Some(node), "structure").or_else(|| json_string(account, "structure"));
    let account_plan_type =
        json_string(account, "plan_type").or_else(|| json_string(Some(node), "plan_type"));
    let subscription_plan = json_string(entitlement, "subscription_plan");
    let billing_period = json_string(entitlement, "billing_period")
        .and_then(|value| normalize_billing_period(&value));
    let billing_period_label = billing_period.as_deref().map(format_billing_period_label);
    let workspace_type = json_string(Some(node), "workspace_type")
        .or_else(|| json_string(account, "workspace_type"));
    let plan = subscription_plan
        .as_deref()
        .or(account_plan_type.as_deref())
        .or(workspace_type.as_deref())
        .map(format_chatgpt_plan)
        .unwrap_or_default();
    let date = subscription_date_from_json(entitlement);
    let recognized = entitlement.is_some()
        || active.is_some()
        || account_structure.is_some()
        || account_plan_type.is_some()
        || subscription_plan.is_some()
        || !plan.is_empty();

    if !recognized {
        return None;
    }

    let status = date.map(|date| date.status).unwrap_or("unknown");
    let renewal_or_expiration_date = date.map(|date| date_string(date.date)).unwrap_or_default();
    let renewal_or_expiration_at_ms = date.and_then(|date| date.at_ms);
    let importable = active != Some(false) && !plan.is_empty() && date.is_some();
    let raw_text = if importable {
        subscription_import_raw_text(&plan, &renewal_or_expiration_date, status)
    } else {
        String::new()
    };
    let message = subscription_import_message(active, importable, !plan.is_empty(), date.is_some());

    Some(SubscriptionImportPreview {
        recognized: true,
        importable,
        source: "chatgpt_web".to_string(),
        message: message.to_string(),
        chatgpt_plan: plan,
        billing_period,
        billing_period_label,
        renewal_or_expiration_date,
        renewal_or_expiration_at_ms,
        status: status.to_string(),
        status_label: renewal_status_label(status).to_string(),
        active,
        account_structure,
        account_plan_type,
        subscription_plan,
        checked_at_ms,
        raw_text,
    })
}

fn subscription_import_message(
    active: Option<bool>,
    importable: bool,
    has_plan: bool,
    has_date: bool,
) -> &'static str {
    if importable {
        "已识别可导入的订阅信息。"
    } else if active == Some(false) {
        "当前账号未检测到有效订阅。"
    } else if !has_plan && !has_date {
        "识别到账号信息，但没有订阅套餐和续订/到期时间。"
    } else if !has_plan {
        "识别到续订/到期时间，但没有订阅套餐。"
    } else if !has_date {
        "识别到订阅套餐，但没有续订/到期时间。"
    } else {
        "订阅信息不完整，暂不能导入。"
    }
}

fn subscription_date_from_json(entitlement: Option<&Value>) -> Option<JsonSubscriptionDate> {
    let entitlement = entitlement?;

    if let Some((date, at_ms)) = json_date_info(entitlement.get("renews_at")) {
        return Some(JsonSubscriptionDate {
            date,
            at_ms,
            status: "auto_renews",
        });
    }

    if let Some((date, at_ms)) = json_date_info(entitlement.get("cancels_at")) {
        return Some(JsonSubscriptionDate {
            date,
            at_ms,
            status: "ends",
        });
    }

    if let Some((date, at_ms)) = json_date_info(entitlement.get("expires_at")) {
        return Some(JsonSubscriptionDate {
            date,
            at_ms,
            status: "expires",
        });
    }

    None
}

fn json_date_info(value: Option<&Value>) -> Option<(NaiveDate, Option<i64>)> {
    let value = value?;

    if let Some(epoch_ms) = json_number(Some(value), "epoch_ms") {
        return local_date_from_epoch_ms(epoch_ms).map(|date| (date, Some(epoch_ms)));
    }

    if let Some(utc) =
        json_string(Some(value), "utc").or_else(|| value.as_str().map(str::to_string))
    {
        if let Some(epoch_ms) = parse_rfc3339_epoch_ms(&utc) {
            return local_date_from_epoch_ms(epoch_ms).map(|date| (date, Some(epoch_ms)));
        }
        if let Some(date) = first_date(&utc) {
            return Some((date, None));
        }
    }

    json_string(Some(value), "local")
        .and_then(|text| first_date(&text))
        .map(|date| (date, None))
}

fn json_timestamp_ms(value: Option<&Value>) -> Option<i64> {
    let value = value?;
    json_number(Some(value), "epoch_ms")
        .or_else(|| json_string(Some(value), "utc").and_then(|text| parse_rfc3339_epoch_ms(&text)))
        .or_else(|| value.as_str().and_then(parse_rfc3339_epoch_ms))
}

fn parse_rfc3339_epoch_ms(value: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(value.trim())
        .ok()
        .map(|datetime| datetime.timestamp_millis())
}

fn json_string(source: Option<&Value>, key: &str) -> Option<String> {
    let value = source?.get(key)?.as_str()?.trim();
    if value.is_empty() {
        None
    } else {
        Some(value.chars().take(120).collect())
    }
}

fn json_number(source: Option<&Value>, key: &str) -> Option<i64> {
    normalize_epoch_ms(source?.get(key)?.as_i64())
}

fn json_bool(source: Option<&Value>, key: &str) -> Option<bool> {
    source?.get(key)?.as_bool()
}

fn format_chatgpt_plan(value: &str) -> String {
    let value = value.trim();
    let lower = value.to_ascii_lowercase();
    let plan = if lower.contains("plus") {
        "ChatGPT Plus".to_string()
    } else if lower.contains("pro") {
        "ChatGPT Pro".to_string()
    } else if lower.contains("team") {
        "ChatGPT Team".to_string()
    } else if lower.contains("enterprise") {
        "ChatGPT Enterprise".to_string()
    } else if lower.contains("guest") {
        "ChatGPT Guest".to_string()
    } else {
        let normalized = value
            .chars()
            .map(|ch| if ch == '_' || ch == '-' { ' ' } else { ch })
            .collect::<String>()
            .split_whitespace()
            .filter(|part| !part.eq_ignore_ascii_case("plan"))
            .filter(|part| !part.eq_ignore_ascii_case("subscription"))
            .collect::<Vec<_>>()
            .join(" ");
        if normalized.to_ascii_lowercase().starts_with("chatgpt") {
            normalized
        } else {
            format!("ChatGPT {normalized}")
        }
    };

    plan.chars().take(80).collect()
}

fn normalize_billing_period(value: &str) -> Option<String> {
    let normalized = value.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return None;
    }

    let period = match normalized.as_str() {
        "month" | "monthly" => "monthly".to_string(),
        "year" | "yearly" | "annual" | "annually" => "yearly".to_string(),
        "week" | "weekly" => "weekly".to_string(),
        "day" | "daily" => "daily".to_string(),
        _ => normalized.chars().take(40).collect(),
    };
    Some(period)
}

fn format_billing_period_label(value: &str) -> String {
    match value {
        "monthly" => "月度".to_string(),
        "yearly" => "年度".to_string(),
        "weekly" => "每周".to_string(),
        "daily" => "每日".to_string(),
        _ => value.to_string(),
    }
}

fn subscription_import_raw_text(
    plan: &str,
    renewal_or_expiration_date: &str,
    status: &str,
) -> String {
    if plan.is_empty() || renewal_or_expiration_date.is_empty() {
        return String::new();
    }

    let Some(date) = parse_date_input(renewal_or_expiration_date) else {
        return String::new();
    };
    let date_label = format!("{}年{}月{}日", date.year(), date.month(), date.day());

    match status {
        "auto_renews" => format!("{plan}\n你的套餐将于 {date_label} 自动续订"),
        "ends" => format!("{plan}\n你的套餐将于 {date_label} 结束"),
        "expires" => format!("{plan}\n套餐有效期至 {date_label}"),
        _ => format!("{plan}\n订阅日期 {date_label}"),
    }
}

fn date_string(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

fn chatgpt_plan(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .find(|line| {
            !line.is_empty()
                && !line.contains("套餐")
                && !line.contains("订阅")
                && !line.contains("续订")
                && !line.contains("到期")
        })
        .map(|line| line.chars().take(80).collect::<String>())
}

fn first_date(text: &str) -> Option<NaiveDate> {
    let numbers = digit_groups(text);
    numbers.windows(3).find_map(|group| {
        let year = group[0];
        let month = group[1];
        let day = group[2];
        if !(2000..=2100).contains(&year) {
            return None;
        }

        NaiveDate::from_ymd_opt(year, month as u32, day as u32)
    })
}

fn parse_date_input(value: &str) -> Option<NaiveDate> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }

    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
        .ok()
        .or_else(|| first_date(trimmed))
}

fn non_empty(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        None
    } else {
        Some(value.chars().take(80).collect())
    }
}

fn normalize_epoch_ms(value: Option<i64>) -> Option<i64> {
    value.filter(|timestamp| *timestamp > 0)
}

fn matching_precise_epoch_ms(value: Option<i64>, date: NaiveDate) -> Option<i64> {
    let value = normalize_epoch_ms(value)?;
    if local_date_from_epoch_ms(value) == Some(date) {
        Some(value)
    } else {
        None
    }
}

fn local_date_from_epoch_ms(value: i64) -> Option<NaiveDate> {
    Local
        .timestamp_millis_opt(value)
        .single()
        .map(|datetime| datetime.date_naive())
}

fn digit_groups(text: &str) -> Vec<i32> {
    let mut groups = Vec::new();
    let mut current = String::new();

    for ch in text.chars() {
        if let Some(digit) = ascii_digit(ch) {
            current.push(digit);
        } else if !current.is_empty() {
            if let Ok(value) = current.parse::<i32>() {
                groups.push(value);
            }
            current.clear();
        }
    }

    if !current.is_empty() {
        if let Ok(value) = current.parse::<i32>() {
            groups.push(value);
        }
    }

    groups
}

fn ascii_digit(ch: char) -> Option<char> {
    if ch.is_ascii_digit() {
        Some(ch)
    } else if ('０'..='９').contains(&ch) {
        char::from_digit(ch as u32 - '０' as u32, 10)
    } else {
        None
    }
}

fn renewal_status(text: &str) -> &'static str {
    if text.contains("自动续订") {
        "auto_renews"
    } else if text.contains("不会续订")
        || text.contains("不再续订")
        || text.contains("取消")
        || text.contains("结束")
    {
        "ends"
    } else if text.contains("到期") || text.contains("有效期至") || text.contains("有效至")
    {
        "expires"
    } else {
        "unknown"
    }
}

fn renewal_status_label(status: &str) -> &'static str {
    match status {
        "auto_renews" => "自动续订",
        "ends" => "将结束",
        "expires" => "有效至",
        _ => "日期",
    }
}

fn local_date_ms(date: NaiveDate) -> Option<i64> {
    let midnight = date.and_hms_opt(0, 0, 0)?;
    Local
        .from_local_datetime(&midnight)
        .single()
        .map(|datetime| datetime.timestamp_millis())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monthly_subscription_period_preserves_month_end_semantics() {
        let end = DateTime::parse_from_rfc3339("2026-03-31T16:39:26Z")
            .expect("month end")
            .timestamp_millis();
        let start = subscription_period_start_at_ms(end, "monthly")
            .and_then(DateTime::<Utc>::from_timestamp_millis)
            .expect("monthly period start");

        assert_eq!(start.to_rfc3339(), "2026-02-28T16:39:26+00:00");
    }

    #[test]
    fn fixed_length_subscription_periods_use_expected_duration() {
        let end = DateTime::parse_from_rfc3339("2026-08-10T16:39:26Z")
            .expect("period end")
            .timestamp_millis();
        let weekly = subscription_period_start_at_ms(end, "weekly").expect("weekly period start");
        let daily = subscription_period_start_at_ms(end, "daily").expect("daily period start");

        assert_eq!(end - weekly, Duration::days(7).num_milliseconds());
        assert_eq!(end - daily, Duration::days(1).num_milliseconds());
    }

    #[test]
    fn yearly_subscription_period_uses_calendar_year() {
        let end = DateTime::parse_from_rfc3339("2028-02-29T16:39:26Z")
            .expect("leap year end")
            .timestamp_millis();
        let start = subscription_period_start_at_ms(end, "yearly")
            .and_then(DateTime::<Utc>::from_timestamp_millis)
            .expect("yearly period start");

        assert_eq!(start.to_rfc3339(), "2027-02-28T16:39:26+00:00");
    }

    #[test]
    fn parses_chatgpt_subscription_copy() {
        let parsed = manual_subscription_info(
            "ChatGPT Pro 20x\n\n你的套餐将于 2026年7月7日 自动续订",
            "",
            "",
            "",
            None,
        )
        .expect("parsed subscription");

        assert_eq!(parsed.chatgpt_plan, "ChatGPT Pro 20x");
        assert_eq!(parsed.renewal_or_expiration_date, "2026-07-07");
        assert_eq!(parsed.status, "auto_renews");
        assert_eq!(parsed.status_label, "自动续订");
        assert_eq!(parsed.source, "manual_text");
    }

    #[test]
    fn skips_planless_text() {
        assert!(
            manual_subscription_info("你的套餐将于 2026年7月7日 自动续订", "", "", "", None)
                .is_none()
        );
    }

    #[test]
    fn accepts_full_width_digits() {
        let parsed = manual_subscription_info(
            "ChatGPT Plus\n套餐有效期至 ２０２６年０７月０７日",
            "",
            "",
            "",
            None,
        )
        .expect("parsed full-width date");

        assert_eq!(parsed.renewal_or_expiration_date, "2026-07-07");
        assert_eq!(parsed.status, "expires");
    }

    #[test]
    fn explicit_fields_override_pasted_text() {
        let parsed = manual_subscription_info(
            "ChatGPT Plus\n你的套餐将于 2026年7月7日 自动续订",
            "ChatGPT Pro 20x",
            "",
            "2026-08-08",
            None,
        )
        .expect("parsed explicit subscription");

        assert_eq!(parsed.chatgpt_plan, "ChatGPT Pro 20x");
        assert_eq!(parsed.renewal_or_expiration_date, "2026-08-08");
        assert_eq!(parsed.status, "auto_renews");
        assert_eq!(parsed.source, "manual_fields");
    }

    #[test]
    fn normalizes_empty_fields_from_pasted_text() {
        let (
            raw_text,
            chatgpt_plan,
            billing_period,
            renewal_or_expiration_date,
            renewal_or_expiration_at_ms,
        ) = normalized_subscription_fields(
            " ChatGPT Pro 20x\n你的套餐将于 2026年7月7日 自动续订 ".to_string(),
            "".to_string(),
            "".to_string(),
            "".to_string(),
            None,
        );

        assert_eq!(
            raw_text,
            "ChatGPT Pro 20x\n你的套餐将于 2026年7月7日 自动续订"
        );
        assert_eq!(chatgpt_plan, "ChatGPT Pro 20x");
        assert_eq!(billing_period, "");
        assert_eq!(renewal_or_expiration_date, "2026-07-07");
        assert_eq!(renewal_or_expiration_at_ms, None);
    }

    #[test]
    fn preserves_precise_subscription_time_when_date_matches() {
        let precise_ms = Local
            .with_ymd_and_hms(2026, 7, 7, 21, 55, 58)
            .single()
            .expect("local datetime")
            .timestamp_millis();
        let (
            raw_text,
            chatgpt_plan,
            billing_period,
            renewal_or_expiration_date,
            renewal_or_expiration_at_ms,
        ) = normalized_subscription_fields(
            "".to_string(),
            "ChatGPT Pro".to_string(),
            "ANNUAL".to_string(),
            "".to_string(),
            Some(precise_ms),
        );

        assert_eq!(raw_text, "");
        assert_eq!(chatgpt_plan, "ChatGPT Pro");
        assert_eq!(billing_period, "yearly");
        assert_eq!(renewal_or_expiration_date, "2026-07-07");
        assert_eq!(renewal_or_expiration_at_ms, Some(precise_ms));

        let parsed =
            manual_subscription_info("", "ChatGPT Pro", "yearly", "2026-07-07", Some(precise_ms))
                .expect("precise subscription");
        assert_eq!(parsed.renewal_or_expiration_date_ms, Some(precise_ms));
        assert_eq!(parsed.renewal_or_expiration_at_ms, Some(precise_ms));
        assert_eq!(parsed.billing_period.as_deref(), Some("yearly"));
        assert_eq!(parsed.billing_period_label.as_deref(), Some("年度"));
    }

    #[test]
    fn previews_importable_chatgpt_web_subscription_json() {
        let precise_ms = Local
            .with_ymd_and_hms(2026, 7, 7, 21, 55, 58)
            .single()
            .expect("local datetime")
            .timestamp_millis();
        let payload = format!(
            r#"{{
                "checked_at": {{ "epoch_ms": 1783432558948 }},
                "default_account": {{
                    "structure": "personal",
                    "plan_type": "paid",
                    "entitlement": {{
                        "has_active_subscription": true,
                        "subscription_plan": "chatgptproplan",
                        "billing_period": "monthly",
                        "renews_at": {{ "epoch_ms": {precise_ms} }}
                    }}
                }}
            }}"#
        );

        let preview = parse_subscription_import(&payload);

        assert!(preview.recognized);
        assert!(preview.importable);
        assert_eq!(preview.source, "chatgpt_web");
        assert_eq!(preview.chatgpt_plan, "ChatGPT Pro");
        assert_eq!(preview.billing_period.as_deref(), Some("monthly"));
        assert_eq!(preview.billing_period_label.as_deref(), Some("月度"));
        assert_eq!(preview.renewal_or_expiration_date, "2026-07-07");
        assert_eq!(preview.renewal_or_expiration_at_ms, Some(precise_ms));
        assert_eq!(preview.status, "auto_renews");
        assert_eq!(preview.active, Some(true));
        assert!(preview.raw_text.contains("自动续订"));
    }

    #[test]
    fn previews_inactive_chatgpt_web_subscription_json_without_importing() {
        let preview = parse_subscription_import(
            r#"{
                "checked_at": { "epoch_ms": 1783432558948 },
                "default_account": {
                    "structure": "personal",
                    "plan_type": "guest",
                    "entitlement": {
                        "has_active_subscription": false,
                        "subscription_plan": "chatgptguestplan",
                        "expires_at": { "utc": null, "local": null, "epoch_ms": null }
                    }
                }
            }"#,
        );

        assert!(preview.recognized);
        assert!(!preview.importable);
        assert_eq!(preview.source, "chatgpt_web");
        assert_eq!(preview.chatgpt_plan, "ChatGPT Guest");
        assert_eq!(preview.active, Some(false));
        assert_eq!(preview.message, "当前账号未检测到有效订阅。");
        assert_eq!(preview.raw_text, "");
    }

    #[test]
    fn previews_raw_accounts_check_payload() {
        let preview = parse_subscription_import(
            r#"{
                "accounts": {
                    "account-id": {
                        "account": {
                            "structure": "personal",
                            "plan_type": "pro"
                        },
                        "entitlement": {
                            "has_active_subscription": true,
                            "subscription_plan": "chatgptpro",
                            "billing_period": "monthly",
                            "renews_at": "2026-08-10T16:39:26+00:00"
                        },
                        "last_active_subscription": {
                            "will_renew": true
                        }
                    }
                },
                "account_ordering": ["account-id"]
            }"#,
        );

        assert!(preview.recognized);
        assert!(preview.importable);
        assert_eq!(preview.chatgpt_plan, "ChatGPT Pro");
        assert_eq!(preview.billing_period.as_deref(), Some("monthly"));
        assert_eq!(preview.billing_period_label.as_deref(), Some("月度"));
        assert_eq!(preview.status, "auto_renews");
    }
}
