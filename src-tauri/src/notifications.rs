use serde::Serialize;
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex},
};

const DEFAULT_COOLDOWN_MS: i64 = 30 * 60_000;
const MAX_RECENT_NOTIFICATIONS: usize = 50;

#[derive(Clone, Default)]
pub struct NotificationState {
    inner: Arc<Mutex<NotificationRuntime>>,
}

#[derive(Debug, Default)]
struct NotificationRuntime {
    next_sequence: u64,
    last_emitted_at_by_key: BTreeMap<String, i64>,
    recent_notifications: VecDeque<NotificationRecord>,
    suppressed_by_cooldown_count: u64,
}

#[derive(Debug, Clone)]
pub struct NotificationCandidate {
    pub key: String,
    pub severity: String,
    pub title: String,
    pub body: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationRecord {
    pub id: String,
    pub key: String,
    pub severity: String,
    pub title: String,
    pub body: String,
    pub source: String,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationStatus {
    pub cooldown_ms: i64,
    pub recent_notifications: Vec<NotificationRecord>,
    pub suppressed_by_cooldown_count: u64,
}

pub fn status(state: &NotificationState) -> NotificationStatus {
    let runtime = state.inner.lock().expect("notification state poisoned");
    NotificationStatus {
        cooldown_ms: DEFAULT_COOLDOWN_MS,
        recent_notifications: runtime.recent_notifications.iter().rev().cloned().collect(),
        suppressed_by_cooldown_count: runtime.suppressed_by_cooldown_count,
    }
}

pub fn record_candidates(
    state: &NotificationState,
    now_ms: i64,
    candidates: Vec<NotificationCandidate>,
) -> Vec<NotificationRecord> {
    let mut runtime = state.inner.lock().expect("notification state poisoned");
    let mut emitted = Vec::new();

    for candidate in candidates {
        if is_in_cooldown(&runtime, &candidate.key, now_ms) {
            runtime.suppressed_by_cooldown_count =
                runtime.suppressed_by_cooldown_count.saturating_add(1);
            continue;
        }

        runtime.next_sequence = runtime.next_sequence.saturating_add(1);
        let record = NotificationRecord {
            id: format!("notification-{now_ms}-{}", runtime.next_sequence),
            key: candidate.key.clone(),
            severity: candidate.severity,
            title: candidate.title,
            body: candidate.body,
            source: candidate.source,
            created_at_ms: now_ms,
        };

        runtime.last_emitted_at_by_key.insert(candidate.key, now_ms);
        runtime.recent_notifications.push_back(record.clone());
        while runtime.recent_notifications.len() > MAX_RECENT_NOTIFICATIONS {
            runtime.recent_notifications.pop_front();
        }
        emitted.push(record);
    }

    emitted
}

fn is_in_cooldown(runtime: &NotificationRuntime, key: &str, now_ms: i64) -> bool {
    runtime
        .last_emitted_at_by_key
        .get(key)
        .map(|last_emitted_at_ms| now_ms - last_emitted_at_ms < DEFAULT_COOLDOWN_MS)
        .unwrap_or(false)
}

pub fn candidate(
    key: impl Into<String>,
    severity: impl Into<String>,
    title: impl Into<String>,
    body: impl Into<String>,
    source: impl Into<String>,
) -> NotificationCandidate {
    NotificationCandidate {
        key: key.into(),
        severity: severity.into(),
        title: title.into(),
        body: body.into(),
        source: source.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_candidates_suppresses_repeated_keys_during_cooldown() {
        let state = NotificationState::default();
        let first = record_candidates(&state, 1_000, vec![test_candidate("usage_low")]);
        let second = record_candidates(&state, 2_000, vec![test_candidate("usage_low")]);
        let status = status(&state);

        assert_eq!(first.len(), 1);
        assert!(second.is_empty());
        assert_eq!(status.recent_notifications.len(), 1);
        assert_eq!(status.suppressed_by_cooldown_count, 1);
    }

    #[test]
    fn record_candidates_allows_key_after_cooldown() {
        let state = NotificationState::default();
        let first = record_candidates(&state, 1_000, vec![test_candidate("usage_low")]);
        let second = record_candidates(
            &state,
            1_000 + DEFAULT_COOLDOWN_MS + 1,
            vec![test_candidate("usage_low")],
        );

        assert_eq!(first.len(), 1);
        assert_eq!(second.len(), 1);
    }

    fn test_candidate(key: &str) -> NotificationCandidate {
        candidate(key, "warning", "Usage warning", "Body", "test")
    }
}
