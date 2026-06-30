use chrono::{Local, NaiveDate, TimeZone};
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ManualSubscriptionInfo {
    pub chatgpt_plan: String,
    pub renewal_or_expiration_date: String,
    pub renewal_or_expiration_date_ms: Option<i64>,
    pub status: String,
    pub status_label: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedSubscriptionText {
    pub chatgpt_plan: String,
    pub renewal_or_expiration_date: NaiveDate,
    pub status: String,
}

pub fn manual_subscription_info(
    raw_text: &str,
    chatgpt_plan: &str,
    renewal_or_expiration_date: &str,
) -> Option<ManualSubscriptionInfo> {
    let parsed_text = parse_subscription_text(raw_text);
    let has_explicit_fields =
        !chatgpt_plan.trim().is_empty() || !renewal_or_expiration_date.trim().is_empty();
    let chatgpt_plan = non_empty(chatgpt_plan).or_else(|| {
        parsed_text
            .as_ref()
            .map(|parsed| parsed.chatgpt_plan.clone())
    })?;
    let renewal_or_expiration_date =
        parse_date_input(renewal_or_expiration_date).or_else(|| {
            parsed_text
                .as_ref()
                .map(|parsed| parsed.renewal_or_expiration_date)
        })?;
    let status = parsed_text
        .as_ref()
        .map(|parsed| parsed.status.as_str())
        .unwrap_or("expires");
    let source = if has_explicit_fields {
        "manual_fields"
    } else {
        "manual_text"
    };

    Some(ManualSubscriptionInfo {
        chatgpt_plan,
        renewal_or_expiration_date: renewal_or_expiration_date.format("%Y-%m-%d").to_string(),
        renewal_or_expiration_date_ms: local_date_ms(renewal_or_expiration_date),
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

pub fn normalized_subscription_fields(
    raw_text: String,
    chatgpt_plan: String,
    renewal_or_expiration_date: String,
) -> (String, String, String) {
    let raw_text = raw_text.trim().to_string();
    let parsed_text = parse_subscription_text(&raw_text);
    let chatgpt_plan = non_empty(&chatgpt_plan)
        .or_else(|| {
            parsed_text
                .as_ref()
                .map(|parsed| parsed.chatgpt_plan.clone())
        })
        .unwrap_or_default();
    let renewal_or_expiration_date = parse_date_input(&renewal_or_expiration_date)
        .or_else(|| {
            parsed_text
                .as_ref()
                .map(|parsed| parsed.renewal_or_expiration_date)
        })
        .map(|date| date.format("%Y-%m-%d").to_string())
        .unwrap_or_default();

    (raw_text, chatgpt_plan, renewal_or_expiration_date)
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
    fn parses_chatgpt_subscription_copy() {
        let parsed = manual_subscription_info(
            "ChatGPT Pro 20x\n\n你的套餐将于 2026年7月7日 自动续订",
            "",
            "",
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
        assert!(manual_subscription_info("你的套餐将于 2026年7月7日 自动续订", "", "").is_none());
    }

    #[test]
    fn accepts_full_width_digits() {
        let parsed =
            manual_subscription_info("ChatGPT Plus\n套餐有效期至 ２０２６年０７月０７日", "", "")
                .expect("parsed full-width date");

        assert_eq!(parsed.renewal_or_expiration_date, "2026-07-07");
        assert_eq!(parsed.status, "expires");
    }

    #[test]
    fn explicit_fields_override_pasted_text() {
        let parsed = manual_subscription_info(
            "ChatGPT Plus\n你的套餐将于 2026年7月7日 自动续订",
            "ChatGPT Pro 20x",
            "2026-08-08",
        )
        .expect("parsed explicit subscription");

        assert_eq!(parsed.chatgpt_plan, "ChatGPT Pro 20x");
        assert_eq!(parsed.renewal_or_expiration_date, "2026-08-08");
        assert_eq!(parsed.status, "auto_renews");
        assert_eq!(parsed.source, "manual_fields");
    }

    #[test]
    fn normalizes_empty_fields_from_pasted_text() {
        let (raw_text, chatgpt_plan, renewal_or_expiration_date) = normalized_subscription_fields(
            " ChatGPT Pro 20x\n你的套餐将于 2026年7月7日 自动续订 ".to_string(),
            "".to_string(),
            "".to_string(),
        );

        assert_eq!(
            raw_text,
            "ChatGPT Pro 20x\n你的套餐将于 2026年7月7日 自动续订"
        );
        assert_eq!(chatgpt_plan, "ChatGPT Pro 20x");
        assert_eq!(renewal_or_expiration_date, "2026-07-07");
    }
}
