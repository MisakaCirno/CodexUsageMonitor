//! A ledger of observed usage, independent of conversation text and API pricing.
use crate::codex_sessions::{token_usage_from_value, CodexTokenUsage};
use serde::{Deserialize, Serialize};
use serde_json::{value::RawValue, Value};
use std::{
    collections::HashSet,
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
};

pub const PARSER_VERSION: i64 = 2;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageQuality {
    pub token_events: i64,
    pub duplicate_events: i64,
    pub inherited_events: i64,
    pub counter_resets: i64,
    pub missing_usage_events: i64,
    pub invalid_lines: i64,
    pub unallocated_baseline_tokens: i64,
    pub unattributed_events: i64,
}

impl UsageQuality {
    pub fn add_assign(&mut self, other: &Self) {
        self.token_events += other.token_events;
        self.duplicate_events += other.duplicate_events;
        self.inherited_events += other.inherited_events;
        self.counter_resets += other.counter_resets;
        self.missing_usage_events += other.missing_usage_events;
        self.invalid_lines += other.invalid_lines;
        self.unallocated_baseline_tokens += other.unallocated_baseline_tokens;
        self.unattributed_events += other.unattributed_events;
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageMetadata {
    pub id: String,
    pub parent_thread_id: Option<String>,
    pub forked_from_id: Option<String>,
    pub created_at_ms: Option<i64>,
    pub agent_nickname: Option<String>,
    pub is_subagent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageEvent {
    pub timestamp_ms: Option<i64>,
    pub model: Option<String>,
    pub reasoning_effort: Option<String>,
    pub usage: CodexTokenUsage,
    // None when a cumulative difference may represent several requests.
    pub request_input_tokens: Option<i64>,
    pub cumulative: Option<CodexTokenUsage>,
    pub last: Option<CodexTokenUsage>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageLedger {
    pub metadata: UsageMetadata,
    pub events: Vec<UsageEvent>,
    pub quality: UsageQuality,
}

#[derive(Default)]
pub struct UsageTracker {
    pub metadata: UsageMetadata,
    pub quality: UsageQuality,
    pub latest_total: Option<CodexTokenUsage>,
    pub latest_last: Option<CodexTokenUsage>,
    pub last_usage_events: i64,
    pub derived_usage_events: i64,
    previous_total: Option<CodexTokenUsage>,
    model: Option<String>,
    effort: Option<String>,
    turn_id: Option<String>,
    seen_context: bool,
    inherited_context: bool,
    seen_events: HashSet<String>,
}

pub fn timestamp(value: &Value) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(value.as_str()?)
        .ok()
        .map(|v| v.timestamp_millis())
}

fn string(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)?
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

fn valid_usage(value: &Value) -> Option<CodexTokenUsage> {
    let usage = token_usage_from_value(value)?;
    (usage.input_tokens >= 0
        && usage.cached_input_tokens >= 0
        && usage.cache_write_input_tokens >= 0
        && usage.output_tokens >= 0
        && usage.reasoning_output_tokens >= 0
        && usage.total_tokens >= 0
        && usage
            .cached_input_tokens
            .saturating_add(usage.cache_write_input_tokens)
            <= usage.input_tokens
        && usage.reasoning_output_tokens <= usage.output_tokens
        && usage.input_tokens.checked_add(usage.output_tokens) == Some(usage.total_tokens))
    .then_some(usage)
}

impl UsageTracker {
    pub fn consume(&mut self, value: &Value) -> Option<UsageEvent> {
        let payload = &value["payload"];
        let at = timestamp(&value["timestamp"]);
        match value["type"].as_str().unwrap_or("") {
            "session_meta" => {
                self.metadata.id = string(payload, "id").unwrap_or_default();
                self.metadata.created_at_ms = timestamp(&payload["timestamp"]).or(at);
                let subagent = payload
                    .get("subagent")
                    .unwrap_or(&payload["source"]["subagent"]);
                let spawn = &subagent["thread_spawn"];
                self.metadata.parent_thread_id = string(payload, "parent_thread_id")
                    .or_else(|| string(spawn, "parent_thread_id"));
                self.metadata.forked_from_id = string(payload, "forked_from_id");
                self.metadata.agent_nickname =
                    string(payload, "agent_nickname").or_else(|| string(spawn, "agent_nickname"));
                self.metadata.is_subagent = payload["source"].get("subagent").is_some()
                    || payload["source"] == "subagent"
                    || payload["thread_source"] == "subagent"
                    || payload.get("subagent").is_some()
                    || (self.metadata.parent_thread_id.is_some()
                        && self.metadata.forked_from_id.is_none());
                return None;
            }
            "turn_context" => {
                self.model = string(payload, "model")
                    .or_else(|| string(&payload["collaboration_mode"]["settings"], "model"));
                self.effort =
                    string(payload, "effort").or_else(|| string(payload, "reasoning_effort"));
                self.turn_id = string(payload, "turn_id");
                self.seen_context = true;
                self.inherited_context = self.metadata.forked_from_id.is_some()
                    && at
                        .zip(self.metadata.created_at_ms)
                        .is_some_and(|(at, created)| at < created);
                return None;
            }
            "event_msg" if payload["type"] == "token_count" => {}
            _ => return None,
        }
        self.quality.token_events += 1;
        let info = &payload["info"];
        let total = valid_usage(&info["total_token_usage"]);
        let last = valid_usage(&info["last_token_usage"]);
        self.latest_total = total.clone();
        self.latest_last = last.clone();

        // Fork replay can have newly-written timestamps. Before its first context it is
        // inherited; retain the cumulative baseline but never charge the replay.
        if self.metadata.forked_from_id.is_some()
            && (!self.seen_context
                || self.inherited_context
                || at
                    .zip(self.metadata.created_at_ms)
                    .is_some_and(|(at, created)| at < created))
        {
            self.quality.inherited_events += 1;
            if total.is_some() {
                self.previous_total = total;
            }
            return None;
        }

        if let Some(current) = &total {
            if self.previous_total.as_ref() == Some(current) {
                self.quality.duplicate_events += 1;
                return None;
            }
        }
        // Without cumulative counters only an identical timestamp/turn/usage is a duplicate.
        // Never deduplicate different requests simply because they consumed equal tokens.
        if at.is_some() {
            let signature = format!("{at:?}|{:?}|{total:?}|{last:?}", self.turn_id);
            if !self.seen_events.insert(signature) {
                self.quality.duplicate_events += 1;
                return None;
            }
        }

        let mut attributable = true;
        let usage = match (&total, &self.previous_total) {
            (Some(current), Some(previous)) => match current.checked_delta(previous) {
                Some(delta) => {
                    if last.as_ref() == Some(&delta) {
                        self.last_usage_events += 1;
                    } else {
                        self.derived_usage_events += 1;
                        // A gap can include earlier models and several requests.
                        attributable = false;
                    }
                    Some(delta)
                }
                None => {
                    self.quality.counter_resets += 1;
                    if last.is_some() {
                        self.last_usage_events += 1;
                    }
                    last.clone()
                }
            },
            (Some(current), None) => {
                if let Some(last) = &last {
                    self.last_usage_events += 1;
                    self.quality.unallocated_baseline_tokens +=
                        (current.total_tokens - last.total_tokens).max(0);
                    Some(last.clone())
                } else {
                    self.quality.unallocated_baseline_tokens += current.total_tokens;
                    None
                }
            }
            (None, _) => {
                if last.is_some() {
                    self.last_usage_events += 1;
                    // No-usage quota notifications must not destroy a valid baseline.
                    self.previous_total = None;
                }
                // Break the cumulative baseline so a later total cannot include this twice.
                last.clone()
            }
        };
        if total.is_some() {
            self.previous_total = total.clone();
        }
        let Some(usage) = usage else {
            self.quality.missing_usage_events += 1;
            return None;
        };
        if usage.total_tokens == 0 {
            return None;
        }
        if !attributable || self.model.is_none() {
            self.quality.unattributed_events += 1;
        }
        Some(UsageEvent {
            timestamp_ms: at,
            model: attributable.then(|| self.model.clone()).flatten(),
            reasoning_effort: attributable.then(|| self.effort.clone()).flatten(),
            request_input_tokens: attributable.then_some(usage.input_tokens),
            usage,
            cumulative: total,
            last,
        })
    }
}

// Borrow payloads so large messages and tool outputs are validated and skipped
// without allocating a Value tree for their contents.
#[derive(Deserialize)]
struct RecordHeader<'a> {
    #[serde(rename = "type")]
    kind: Option<&'a str>,
    #[serde(borrow)]
    payload: Option<&'a RawValue>,
}

fn usage_record(line: &str) -> Result<Option<Value>, serde_json::Error> {
    let header: RecordHeader<'_> = serde_json::from_str(line)?;
    let relevant = match header.kind {
        Some("session_meta" | "turn_context") => true,
        Some("event_msg") => header
            .payload
            .and_then(|raw| serde_json::from_str::<RecordHeader<'_>>(raw.get()).ok())
            .is_some_and(|payload| payload.kind == Some("token_count")),
        _ => false,
    };
    if relevant {
        serde_json::from_str(line).map(Some)
    } else {
        Ok(None)
    }
}

pub fn read_ledger(path: &Path, cancelled: impl Fn() -> bool) -> Result<UsageLedger, String> {
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut tracker = UsageTracker::default();
    let mut events = Vec::new();
    for (index, line) in BufReader::new(file).lines().enumerate() {
        if index % 256 == 0 && cancelled() {
            return Err("统计已取消".into());
        }
        let line = line.map_err(|e| format!("{}: {e}", path.display()))?;
        if line.trim().is_empty() {
            continue;
        }
        match usage_record(&line) {
            Ok(Some(value)) => {
                if let Some(event) = tracker.consume(&value) {
                    events.push(event);
                }
            }
            Ok(None) => {}
            Err(_) => tracker.quality.invalid_lines += 1,
        }
    }
    if tracker.metadata.id.is_empty() {
        return Err(format!("{}: 缺少 session_meta.id", path.display()));
    }
    Ok(UsageLedger {
        metadata: tracker.metadata,
        events,
        quality: tracker.quality,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn usage(input: i64, output: i64) -> Value {
        json!({"input_tokens":input,"cached_input_tokens":0,"output_tokens":output,"total_tokens":input+output})
    }
    fn event(total: Value, last: Value, second: u32) -> Value {
        json!({"timestamp":format!("2026-09-22T00:00:{second:02}Z"),"type":"event_msg",
            "payload":{"type":"token_count","info":{"total_token_usage":total,"last_token_usage":last}}})
    }
    fn tracker() -> UsageTracker {
        let mut tracker = UsageTracker::default();
        tracker.consume(&json!({"type":"turn_context","payload":{"model":"gpt-6-astra"}}));
        tracker
    }
    #[test]
    fn repeated_totals_do_not_charge_last_usage_again() {
        let mut t = tracker();
        assert_eq!(
            t.consume(&event(usage(100, 10), usage(100, 10), 1))
                .unwrap()
                .usage
                .total_tokens,
            110
        );
        assert!(t
            .consume(&event(usage(100, 10), usage(100, 10), 2))
            .is_none());
        assert_eq!(
            t.consume(&event(usage(200, 20), usage(100, 10), 3))
                .unwrap()
                .usage
                .total_tokens,
            110
        );
        assert_eq!(t.quality.duplicate_events, 1);
    }
    #[test]
    fn reset_uses_last_not_entire_current_total() {
        let mut t = tracker();
        t.consume(&event(usage(1000, 100), usage(100, 10), 1));
        assert_eq!(
            t.consume(&event(usage(500, 50), usage(20, 2), 2))
                .unwrap()
                .usage
                .total_tokens,
            22
        );
        assert_eq!(t.quality.counter_resets, 1);
        assert_eq!(t.quality.unallocated_baseline_tokens, 990);
    }
    #[test]
    fn gaps_are_counted_but_not_attributed_to_latest_model() {
        let mut t = tracker();
        t.consume(&event(usage(100, 10), usage(100, 10), 1));
        let event = t
            .consume(&event(usage(400, 40), usage(100, 10), 2))
            .unwrap();
        assert_eq!(event.usage.total_tokens, 330);
        assert!(event.model.is_none());
        assert!(event.request_input_tokens.is_none());
    }
    #[test]
    fn last_only_breaks_baseline_to_avoid_double_count() {
        let mut t = tracker();
        t.consume(&event(usage(100, 10), usage(100, 10), 1));
        t.consume(&event(Value::Null, usage(100, 10), 2));
        assert_eq!(
            t.consume(&event(usage(300, 30), usage(100, 10), 3))
                .unwrap()
                .usage
                .total_tokens,
            110
        );
    }
    #[test]
    fn inherited_fork_prefix_is_only_a_baseline() {
        let mut t = UsageTracker::default();
        t.consume(
            &json!({"type":"session_meta","payload":{"id":"child","forked_from_id":"parent"}}),
        );
        assert!(t
            .consume(&event(usage(1000, 100), usage(100, 10), 1))
            .is_none());
        t.consume(&json!({"type":"turn_context","payload":{"model":"gpt-5.6-luna"}}));
        assert_eq!(
            t.consume(&event(usage(1100, 110), usage(100, 10), 2))
                .unwrap()
                .usage
                .total_tokens,
            110
        );
        assert_eq!(t.quality.inherited_events, 1);
    }
    #[test]
    fn cache_writes_and_reasoning_are_subsets() {
        let mut u = usage(100, 20);
        u["cached_input_tokens"] = json!(40);
        u["cache_write_input_tokens"] = json!(30);
        u["reasoning_output_tokens"] = json!(10);
        assert_eq!(valid_usage(&u).unwrap().cache_write_input_tokens, 30);
        u["cache_write_input_tokens"] = json!(90);
        assert!(valid_usage(&u).is_none());
    }

    #[test]
    fn switching_models_and_duplicate_last_only_events() {
        let mut t = tracker();
        assert_eq!(
            t.consume(&event(usage(100, 10), usage(100, 10), 1))
                .unwrap()
                .model
                .as_deref(),
            Some("gpt-6-astra")
        );
        t.consume(
            &json!({"type":"turn_context","payload":{"model":"gpt-5.6-luna","effort":"high"}}),
        );
        let e = t
            .consume(&event(usage(200, 20), usage(100, 10), 2))
            .unwrap();
        assert_eq!(e.model.as_deref(), Some("gpt-5.6-luna"));
        assert_eq!(e.reasoning_effort.as_deref(), Some("high"));
        let last_only = event(Value::Null, usage(100, 10), 3);
        assert!(t.consume(&last_only).is_some());
        assert!(t.consume(&last_only).is_none());
        assert!(t.consume(&event(Value::Null, usage(100, 10), 4)).is_some());
    }

    #[test]
    fn empty_or_invalid_usage_does_not_become_free_usage() {
        let mut t = tracker();
        assert!(t.consume(&event(Value::Null, Value::Null, 1)).is_none());
        assert!(t.consume(&event(usage(-1, 0), usage(-1, 0), 2)).is_none());
        assert_eq!(t.quality.missing_usage_events, 2);
    }

    #[test]
    fn quota_only_notification_preserves_duplicate_detection() {
        let mut t = tracker();
        t.consume(&event(usage(100, 10), usage(100, 10), 1));
        assert!(t.consume(&event(Value::Null, Value::Null, 2)).is_none());
        assert!(t
            .consume(&event(usage(100, 10), usage(100, 10), 3))
            .is_none());
        assert_eq!(t.quality.duplicate_events, 1);
    }

    #[test]
    fn selective_reader_skips_text_but_validates_json() {
        assert!(usage_record(
            r#"{"type":"response_item","payload":{"type":"message","content":[{"text":"test"}]}}"#
        )
        .unwrap()
        .is_none());
        assert!(usage_record(
            r#"{"type":"event_msg","payload":{"type":"agent_message","message":"test"}}"#
        )
        .unwrap()
        .is_none());
        assert!(usage_record(r#"{"type":"response_item","payload": {broken}"#).is_err());
        let line = event(usage(100, 10), usage(100, 10), 1).to_string();
        assert_eq!(
            usage_record(&line).unwrap(),
            Some(serde_json::from_str(&line).unwrap())
        );
    }
}
