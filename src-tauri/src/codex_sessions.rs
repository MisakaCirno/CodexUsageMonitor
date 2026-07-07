use crate::storage;
use chrono::DateTime;
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, Row};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    env, fs,
    fs::File,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const CODEX_HOME_ENV: &str = "CODEX_HOME";
const DEFAULT_THREAD_LIMIT: u32 = 300;
const MAX_THREAD_LIMIT: u32 = 1_000;
const DEFAULT_MESSAGE_PAGE_LIMIT: u32 = 60;
const MAX_MESSAGE_PAGE_LIMIT: u32 = 200;
const SQLITE_BUSY_TIMEOUT_MS: u64 = 5_000;
const SESSIONS_DIR: &str = "sessions";
const ARCHIVED_SESSIONS_DIR: &str = "archived_sessions";
const MAX_TITLE_CHARS: usize = 240;
const MAX_PREVIEW_CHARS: usize = 1_200;
const MAX_MESSAGE_CHARS: usize = 12_000;
const MAX_ARGUMENT_CHARS: usize = 1_000;
const MAX_PARSE_WARNINGS: usize = 8;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexThreadListResult {
    pub codex_home: String,
    pub state_database_path: String,
    pub total_threads: i64,
    pub archived_threads: i64,
    pub main_threads: i64,
    pub subagent_threads: i64,
    pub other_threads: i64,
    pub total_tokens: i64,
    pub returned_threads: usize,
    pub threads: Vec<CodexThreadSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexThreadSummary {
    pub id: String,
    pub title: String,
    pub preview: String,
    pub cwd: String,
    pub rollout_path: String,
    pub source: String,
    pub thread_source: String,
    pub thread_kind: String,
    pub parent_thread_id: Option<String>,
    pub agent_nickname: Option<String>,
    pub agent_role: Option<String>,
    pub model_provider: String,
    pub model: Option<String>,
    pub reasoning_effort: Option<String>,
    pub tokens_used: i64,
    pub has_user_event: bool,
    pub archived: bool,
    pub created_at_ms: Option<i64>,
    pub updated_at_ms: Option<i64>,
    pub recency_at_ms: Option<i64>,
    pub rollout_file_size_bytes: Option<i64>,
    pub token_usage: Option<CodexTokenUsage>,
    pub token_event_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexThreadDetail {
    pub thread: CodexThreadSummary,
    pub messages: Vec<CodexConversationMessage>,
    pub calls: Vec<CodexToolCall>,
    pub call_summaries: Vec<CodexToolCallSummary>,
    pub model_summaries: Vec<CodexModelUsageSummary>,
    pub token_aggregation: CodexTokenAggregation,
    pub latest_total_token_usage: Option<CodexTokenUsage>,
    pub latest_last_token_usage: Option<CodexTokenUsage>,
    pub token_event_count: i64,
    pub omitted_message_count: i64,
    pub omitted_call_count: i64,
    pub parse_warning_count: i64,
    pub parse_warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexConversationMessage {
    pub role: String,
    pub phase: Option<String>,
    pub timestamp_ms: Option<i64>,
    pub text: String,
    pub char_count: usize,
    pub truncated: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexConversationTimelineItem {
    pub item_type: String,
    pub timestamp_ms: Option<i64>,
    pub message: Option<CodexConversationMessage>,
    pub call: Option<CodexToolCall>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexThreadTimelinePage {
    pub items: Vec<CodexConversationTimelineItem>,
    pub offset: usize,
    pub next_offset: usize,
    pub limit: usize,
    pub has_more: bool,
    pub returned_items: usize,
    pub scanned_item_count: usize,
    pub parse_warning_count: i64,
    pub parse_warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexToolCall {
    pub name: String,
    pub namespace: Option<String>,
    pub call_id: Option<String>,
    pub kind: String,
    pub timestamp_ms: Option<i64>,
    pub arguments_preview: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexToolCallSummary {
    pub name: String,
    pub namespace: Option<String>,
    pub count: i64,
    pub latest_at_ms: Option<i64>,
    pub sample_arguments_preview: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexTokenUsage {
    pub input_tokens: i64,
    pub cached_input_tokens: i64,
    pub output_tokens: i64,
    pub reasoning_output_tokens: i64,
    pub total_tokens: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexTokenAggregation {
    pub usage: Option<CodexTokenUsage>,
    pub latest_total_usage: Option<CodexTokenUsage>,
    pub latest_last_usage: Option<CodexTokenUsage>,
    pub event_count: i64,
    pub last_usage_event_count: i64,
    pub derived_usage_event_count: i64,
    pub missing_usage_event_count: i64,
    pub first_event_at_ms: Option<i64>,
    pub latest_event_at_ms: Option<i64>,
    pub model_context_window: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodexModelUsageSummary {
    pub model: String,
    pub reasoning_effort: Option<String>,
    pub event_count: i64,
    pub token_usage: CodexTokenUsage,
    pub first_event_at_ms: Option<i64>,
    pub latest_event_at_ms: Option<i64>,
    pub is_fallback_model: bool,
}

#[derive(Debug, Clone)]
struct CodexPaths {
    codex_home: PathBuf,
    state_database_path: PathBuf,
    sessions_path: PathBuf,
    archived_sessions_path: PathBuf,
}

#[derive(Debug)]
struct MutableCallSummary {
    name: String,
    namespace: Option<String>,
    count: i64,
    latest_at_ms: Option<i64>,
    sample_arguments_preview: String,
}

#[derive(Debug, Clone)]
struct CodexModelContext {
    model: String,
    reasoning_effort: Option<String>,
    is_fallback_model: bool,
}

#[derive(Debug, Clone, Default)]
struct CodexThreadMetadata {
    parent_thread_id: Option<String>,
    agent_nickname: Option<String>,
    agent_role: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CodexThreadKind {
    Main,
    Subagent,
    Other,
}

#[derive(Debug, Default)]
struct CodexThreadTotals {
    total_threads: i64,
    archived_threads: i64,
    main_threads: i64,
    subagent_threads: i64,
    other_threads: i64,
    total_tokens: i64,
}

#[derive(Debug)]
struct MutableModelUsageSummary {
    model: String,
    reasoning_effort: Option<String>,
    event_count: i64,
    token_usage: CodexTokenUsage,
    first_event_at_ms: Option<i64>,
    latest_event_at_ms: Option<i64>,
    is_fallback_model: bool,
}

pub fn list_threads(
    limit: Option<u32>,
    include_archived: bool,
) -> Result<CodexThreadListResult, String> {
    let paths = resolve_codex_paths()?;
    let connection = open_readonly_database(&paths.state_database_path)?;
    let requested_limit = limit
        .unwrap_or(DEFAULT_THREAD_LIMIT)
        .clamp(1, MAX_THREAD_LIMIT);
    let totals = thread_totals(&connection)?;
    let threads = query_threads(&connection, requested_limit, include_archived)?;

    Ok(CodexThreadListResult {
        codex_home: display_path(&paths.codex_home),
        state_database_path: display_path(&paths.state_database_path),
        total_threads: totals.total_threads,
        archived_threads: totals.archived_threads,
        main_threads: totals.main_threads,
        subagent_threads: totals.subagent_threads,
        other_threads: totals.other_threads,
        total_tokens: totals.total_tokens,
        returned_threads: threads.len(),
        threads,
    })
}

pub fn enrich_threads(
    thread_ids: Vec<String>,
    cache_db_path: Option<&Path>,
) -> Result<Vec<CodexThreadSummary>, String> {
    let paths = resolve_codex_paths()?;
    let connection = open_readonly_database(&paths.state_database_path)?;
    let mut threads = Vec::new();
    let mut seen = Vec::new();

    for thread_id in thread_ids.into_iter().take(MAX_THREAD_LIMIT as usize) {
        let thread_id = thread_id.trim().to_string();
        if thread_id.is_empty() || seen.iter().any(|seen_id| seen_id == &thread_id) {
            continue;
        }
        seen.push(thread_id.clone());
        if let Some(thread) = query_thread(&connection, &thread_id)? {
            threads.push(thread);
        }
    }

    enrich_threads_with_cached_rollups(&paths, cache_db_path, &mut threads);
    Ok(threads)
}

pub fn thread_detail(
    thread_id: &str,
    max_messages: Option<u32>,
    max_calls: Option<u32>,
    cache_db_path: Option<&Path>,
) -> Result<CodexThreadDetail, String> {
    let paths = resolve_codex_paths()?;
    let connection = open_readonly_database(&paths.state_database_path)?;
    let mut thread = query_thread(&connection, thread_id)?
        .ok_or_else(|| format!("Codex thread '{thread_id}' was not found"))?;
    let rollout_path = resolve_rollout_path(&paths, &thread.rollout_path)?;
    thread.rollout_path = display_path(&rollout_path);
    thread.rollout_file_size_bytes = file_size_for_path(&rollout_path);
    let file_size_bytes = file_size_for_path(&rollout_path);
    let modified_at_ms = file_modified_at_ms(&rollout_path);
    let detail = parse_rollout_file(
        thread,
        &rollout_path,
        max_messages.unwrap_or(240).clamp(1, 1_000) as usize,
        max_calls.unwrap_or(160).clamp(1, 1_000) as usize,
    )?;

    if let (Some(db_path), Some(file_size_bytes), Some(modified_at_ms)) =
        (cache_db_path, file_size_bytes, modified_at_ms)
    {
        let _ = storage::upsert_codex_thread_rollup_cache(
            db_path,
            &cache_entry_from_detail(&detail, file_size_bytes, modified_at_ms),
        );
    }

    Ok(detail)
}

pub fn thread_timeline(
    thread_id: &str,
    offset: Option<u32>,
    limit: Option<u32>,
) -> Result<CodexThreadTimelinePage, String> {
    let paths = resolve_codex_paths()?;
    let connection = open_readonly_database(&paths.state_database_path)?;
    let thread = query_thread(&connection, thread_id)?
        .ok_or_else(|| format!("Codex thread '{thread_id}' was not found"))?;
    let rollout_path = resolve_rollout_path(&paths, &thread.rollout_path)?;
    parse_rollout_timeline_page(
        &rollout_path,
        offset.unwrap_or(0) as usize,
        limit
            .unwrap_or(DEFAULT_MESSAGE_PAGE_LIMIT)
            .clamp(1, MAX_MESSAGE_PAGE_LIMIT) as usize,
    )
}

fn resolve_codex_paths() -> Result<CodexPaths, String> {
    let codex_home = default_codex_home();
    if !codex_home.exists() {
        return Err(format!(
            "Codex home '{}' does not exist",
            codex_home.display()
        ));
    }

    let state_database_path = find_state_database_path(&codex_home)?;
    Ok(CodexPaths {
        sessions_path: codex_home.join(SESSIONS_DIR),
        archived_sessions_path: codex_home.join(ARCHIVED_SESSIONS_DIR),
        codex_home,
        state_database_path,
    })
}

fn default_codex_home() -> PathBuf {
    if let Some(path) = env::var_os(CODEX_HOME_ENV) {
        return PathBuf::from(path);
    }

    home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".codex")
}

fn home_dir() -> Option<PathBuf> {
    env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
}

fn find_state_database_path(codex_home: &Path) -> Result<PathBuf, String> {
    let preferred = codex_home.join("state_5.sqlite");
    if preferred.exists() {
        return Ok(preferred);
    }

    let mut candidates = Vec::new();
    for entry in fs::read_dir(codex_home).map_err(|error| {
        format!(
            "Failed to read Codex home '{}': {error}",
            codex_home.display()
        )
    })? {
        let entry = entry.map_err(|error| {
            format!(
                "Failed to inspect Codex home '{}': {error}",
                codex_home.display()
            )
        })?;
        let file_name = entry.file_name();
        let file_name = file_name.to_string_lossy();
        let Some(version_text) = file_name
            .strip_prefix("state_")
            .and_then(|value| value.strip_suffix(".sqlite"))
        else {
            continue;
        };
        let version = version_text.parse::<i64>().unwrap_or(0);
        candidates.push((version, entry.path()));
    }

    candidates.sort_by(|left, right| right.0.cmp(&left.0));
    candidates
        .into_iter()
        .map(|(_, path)| path)
        .next()
        .ok_or_else(|| {
            format!(
                "No Codex state database was found in '{}'",
                codex_home.display()
            )
        })
}

fn open_readonly_database(path: &Path) -> Result<Connection, String> {
    let connection =
        Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(|error| {
            format!(
                "Failed to open Codex state database '{}': {error}",
                path.display()
            )
        })?;
    connection
        .busy_timeout(Duration::from_millis(SQLITE_BUSY_TIMEOUT_MS))
        .map_err(|error| {
            format!(
                "Failed to configure SQLite busy timeout for '{}': {error}",
                path.display()
            )
        })?;
    Ok(connection)
}

fn thread_totals(connection: &Connection) -> Result<CodexThreadTotals, String> {
    let mut statement = connection
        .prepare(
            "SELECT thread_source,
                    source,
                    archived,
                    tokens_used
             FROM threads",
        )
        .map_err(|error| format!("Failed to prepare Codex thread summary query: {error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, Option<String>>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<i64>>(2)?,
                row.get::<_, Option<i64>>(3)?,
            ))
        })
        .map_err(|error| format!("Failed to summarize Codex threads: {error}"))?;

    let mut totals = CodexThreadTotals::default();
    for row in rows {
        let (thread_source, source, archived, tokens_used) =
            row.map_err(|error| format!("Failed to read Codex thread summary: {error}"))?;
        totals.total_threads += 1;
        totals.total_tokens += tokens_used.unwrap_or_default();
        if archived.unwrap_or_default() != 0 {
            totals.archived_threads += 1;
        }
        match thread_kind_from_values(thread_source.as_deref(), source.as_deref()) {
            CodexThreadKind::Main => totals.main_threads += 1,
            CodexThreadKind::Subagent => totals.subagent_threads += 1,
            CodexThreadKind::Other => totals.other_threads += 1,
        }
    }

    Ok(totals)
}

fn query_threads(
    connection: &Connection,
    limit: u32,
    include_archived: bool,
) -> Result<Vec<CodexThreadSummary>, String> {
    let sql = if include_archived {
        THREAD_SELECT_SQL.to_string()
            + " ORDER BY COALESCE(recency_at_ms, updated_at_ms, updated_at * 1000, 0) DESC LIMIT ?1"
    } else {
        THREAD_SELECT_SQL.to_string()
            + " WHERE archived = 0 ORDER BY COALESCE(recency_at_ms, updated_at_ms, updated_at * 1000, 0) DESC LIMIT ?1"
    };

    let mut statement = connection
        .prepare(&sql)
        .map_err(|error| format!("Failed to prepare Codex thread query: {error}"))?;
    let rows = statement
        .query_map(params![i64::from(limit)], thread_summary_from_row)
        .map_err(|error| format!("Failed to query Codex threads: {error}"))?;

    let mut threads = Vec::new();
    for row in rows {
        threads.push(row.map_err(|error| format!("Failed to read Codex threads: {error}"))?);
    }
    Ok(threads)
}

fn query_thread(
    connection: &Connection,
    thread_id: &str,
) -> Result<Option<CodexThreadSummary>, String> {
    let sql = THREAD_SELECT_SQL.to_string() + " WHERE id = ?1";
    connection
        .query_row(&sql, params![thread_id], thread_summary_from_row)
        .optional()
        .map_err(|error| format!("Failed to load Codex thread '{thread_id}': {error}"))
}

const THREAD_SELECT_SQL: &str = "
SELECT id,
       title,
       preview,
       cwd,
       rollout_path,
       source,
       thread_source,
       model_provider,
       model,
       reasoning_effort,
       tokens_used,
       has_user_event,
       archived,
       created_at_ms,
       updated_at_ms,
       recency_at_ms
FROM threads";

impl CodexThreadKind {
    fn as_str(self) -> &'static str {
        match self {
            CodexThreadKind::Main => "main",
            CodexThreadKind::Subagent => "subagent",
            CodexThreadKind::Other => "other",
        }
    }
}

fn thread_kind_from_values(thread_source: Option<&str>, source: Option<&str>) -> CodexThreadKind {
    let normalized_thread_source = thread_source
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_ascii_lowercase());
    let normalized_source = source
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("");

    if normalized_thread_source.as_deref() == Some("subagent")
        || source_has_subagent_marker(normalized_source)
    {
        return CodexThreadKind::Subagent;
    }

    match normalized_thread_source.as_deref() {
        Some("user") | Some("main") | None => CodexThreadKind::Main,
        Some(_) if normalized_source == "vscode" => CodexThreadKind::Main,
        Some(_) => CodexThreadKind::Other,
    }
}

fn source_has_subagent_marker(source: &str) -> bool {
    serde_json::from_str::<Value>(source)
        .ok()
        .and_then(|value| value.get("subagent").cloned())
        .is_some()
}

fn thread_metadata_from_source(source: &str) -> CodexThreadMetadata {
    let mut metadata = CodexThreadMetadata::default();
    if let Ok(value) = serde_json::from_str::<Value>(source) {
        merge_session_metadata(&mut metadata, &value);
    }
    metadata
}

fn thread_summary_from_row(row: &Row<'_>) -> rusqlite::Result<CodexThreadSummary> {
    let title = row.get::<_, Option<String>>(1)?.unwrap_or_default();
    let preview = row.get::<_, Option<String>>(2)?.unwrap_or_default();
    let cwd = row.get::<_, Option<String>>(3)?.unwrap_or_default();
    let rollout_path = row.get::<_, Option<String>>(4)?.unwrap_or_default();
    let raw_thread_source = row.get::<_, Option<String>>(6)?;
    let source = row
        .get::<_, Option<String>>(5)?
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "unknown".to_string());
    let thread_kind = thread_kind_from_values(raw_thread_source.as_deref(), Some(&source));
    let thread_source = row
        .get::<_, Option<String>>(6)?
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| match thread_kind {
            CodexThreadKind::Main => "main".to_string(),
            CodexThreadKind::Subagent => "subagent".to_string(),
            CodexThreadKind::Other => "unknown".to_string(),
        });
    let model_provider = row
        .get::<_, Option<String>>(7)?
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "unknown".to_string());
    let metadata = thread_metadata_from_source(&source);

    Ok(CodexThreadSummary {
        id: row.get(0)?,
        title: truncate_chars(&normalize_text(&title), MAX_TITLE_CHARS).text,
        preview: truncate_chars(&normalize_text(&preview), MAX_PREVIEW_CHARS).text,
        cwd: display_stored_path(&cwd),
        rollout_file_size_bytes: None,
        rollout_path: display_stored_path(&rollout_path),
        source,
        thread_source,
        thread_kind: thread_kind.as_str().to_string(),
        parent_thread_id: metadata.parent_thread_id,
        agent_nickname: metadata.agent_nickname,
        agent_role: metadata.agent_role,
        model_provider,
        model: row.get(8)?,
        reasoning_effort: row.get(9)?,
        tokens_used: row.get::<_, Option<i64>>(10)?.unwrap_or_default(),
        has_user_event: row.get::<_, Option<i64>>(11)?.unwrap_or_default() != 0,
        archived: row.get::<_, Option<i64>>(12)?.unwrap_or_default() != 0,
        created_at_ms: row.get(13)?,
        updated_at_ms: row.get(14)?,
        recency_at_ms: row.get(15)?,
        token_usage: None,
        token_event_count: 0,
    })
}

fn enrich_threads_with_cached_rollups(
    paths: &CodexPaths,
    cache_db_path: Option<&Path>,
    threads: &mut [CodexThreadSummary],
) {
    let cached_rollups = cache_db_path
        .and_then(|db_path| storage::list_codex_thread_rollup_cache(db_path).ok())
        .map(|entries| {
            entries
                .into_iter()
                .map(|entry| (entry.thread_id.clone(), entry))
                .collect::<BTreeMap<_, _>>()
        })
        .unwrap_or_default();

    for thread in threads {
        enrich_thread_with_cached_rollup(paths, &cached_rollups, thread);
    }
}

fn enrich_thread_with_cached_rollup(
    paths: &CodexPaths,
    cached_rollups: &BTreeMap<String, storage::CodexThreadRollupCacheEntry>,
    thread: &mut CodexThreadSummary,
) {
    let Ok(rollout_path) = resolve_rollout_path(paths, &thread.rollout_path) else {
        return;
    };
    let file_size_bytes = file_size_for_path(&rollout_path);
    let modified_at_ms = file_modified_at_ms(&rollout_path);
    thread.rollout_path = display_path(&rollout_path);
    thread.rollout_file_size_bytes = file_size_bytes;

    let Some(cache) = cached_rollups.get(&thread.id) else {
        return;
    };
    if Some(cache.file_size_bytes) != file_size_bytes
        || Some(cache.modified_at_ms) != modified_at_ms
        || cache.rollout_path != thread.rollout_path
    {
        return;
    }

    thread.token_event_count = cache.token_event_count;
    if cache.token_event_count > 0 || cache.total_tokens > 0 {
        thread.token_usage = Some(CodexTokenUsage {
            input_tokens: cache.input_tokens,
            cached_input_tokens: cache.cached_input_tokens,
            output_tokens: cache.output_tokens,
            reasoning_output_tokens: cache.reasoning_output_tokens,
            total_tokens: cache.total_tokens,
        });
    }
}

fn parse_rollout_file(
    mut thread: CodexThreadSummary,
    rollout_path: &Path,
    max_messages: usize,
    max_calls: usize,
) -> Result<CodexThreadDetail, String> {
    let file = File::open(rollout_path).map_err(|error| {
        format!(
            "Failed to open Codex rollout '{}': {error}",
            rollout_path.display()
        )
    })?;
    let reader = BufReader::new(file);
    let mut messages = Vec::new();
    let mut calls = Vec::new();
    let mut call_summaries: BTreeMap<String, MutableCallSummary> = BTreeMap::new();
    let mut model_summaries: BTreeMap<String, MutableModelUsageSummary> = BTreeMap::new();
    let fallback_model_context = fallback_model_context(&thread);
    let mut current_model_context = fallback_model_context.clone();
    let mut aggregated_token_usage = CodexTokenUsage::default();
    let mut has_aggregated_token_usage = false;
    let mut latest_total_token_usage = None;
    let mut latest_last_token_usage = None;
    let mut previous_total_token_usage = None;
    let mut token_event_count = 0;
    let mut last_usage_event_count = 0;
    let mut derived_usage_event_count = 0;
    let mut missing_usage_event_count = 0;
    let mut first_token_event_at_ms = None;
    let mut latest_token_event_at_ms = None;
    let mut model_context_window = None;
    let mut omitted_message_count = 0;
    let mut omitted_call_count = 0;
    let mut parse_warning_count = 0;
    let mut parse_warnings = Vec::new();

    for (line_index, line) in reader.lines().enumerate() {
        let line = match line {
            Ok(line) => line,
            Err(error) => {
                record_parse_warning(
                    &mut parse_warning_count,
                    &mut parse_warnings,
                    format!("line {}: {error}", line_index + 1),
                );
                continue;
            }
        };
        let value = match serde_json::from_str::<Value>(&line) {
            Ok(value) => value,
            Err(error) => {
                record_parse_warning(
                    &mut parse_warning_count,
                    &mut parse_warnings,
                    format!("line {}: {error}", line_index + 1),
                );
                continue;
            }
        };

        let timestamp_ms = value
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(parse_timestamp_ms);
        let root_type = value.get("type").and_then(Value::as_str).unwrap_or("");
        let payload = value.get("payload").unwrap_or(&Value::Null);
        let payload_type = payload.get("type").and_then(Value::as_str).unwrap_or("");

        if root_type == "session_meta" {
            let mut metadata = CodexThreadMetadata::default();
            merge_session_metadata(&mut metadata, payload);
            apply_thread_metadata(&mut thread, metadata);
            continue;
        }

        if root_type == "turn_context" {
            current_model_context = model_context_from_turn_payload(payload)
                .unwrap_or_else(|| fallback_model_context.clone());
            continue;
        }

        if root_type == "response_item" && payload_type == "message" {
            if let Some(message) =
                conversation_message_from_payload(payload, timestamp_ms, MAX_MESSAGE_CHARS)
            {
                if messages.len() < max_messages {
                    messages.push(message);
                } else {
                    omitted_message_count += 1;
                }
            }
            continue;
        }

        if root_type == "response_item" && is_tool_call_payload(payload_type) {
            let call = tool_call_from_payload(payload, payload_type, timestamp_ms);
            record_call_summary(&mut call_summaries, &call);
            if calls.len() < max_calls {
                calls.push(call);
            } else {
                omitted_call_count += 1;
            }
            continue;
        }

        if root_type == "event_msg" && payload_type == "token_count" {
            token_event_count += 1;
            if first_token_event_at_ms.is_none() {
                first_token_event_at_ms = timestamp_ms;
            }
            latest_token_event_at_ms = timestamp_ms;
            let info = payload.get("info").unwrap_or(&Value::Null);
            if let Some(context_window) = info.get("model_context_window").and_then(Value::as_i64) {
                model_context_window = Some(context_window);
            }
            let total_usage = info
                .get("total_token_usage")
                .and_then(token_usage_from_value);
            let last_usage = info
                .get("last_token_usage")
                .and_then(token_usage_from_value);

            latest_total_token_usage = total_usage.clone();
            latest_last_token_usage = last_usage.clone();

            let event_usage = if let Some(last_usage) = last_usage.as_ref() {
                last_usage_event_count += 1;
                Some(last_usage.clone())
            } else if let Some(total_usage) = total_usage.as_ref() {
                derived_usage_event_count += 1;
                match previous_total_token_usage.as_ref() {
                    Some(previous_usage) => {
                        total_usage.checked_delta(previous_usage).or_else(|| {
                            record_parse_warning(
                                &mut parse_warning_count,
                                &mut parse_warnings,
                                format!(
                                    "line {}: token_count cumulative totals went backwards; used current total as event usage",
                                    line_index + 1
                                ),
                            );
                            Some(total_usage.clone())
                        })
                    }
                    None => Some(total_usage.clone()),
                }
            } else {
                missing_usage_event_count += 1;
                None
            };

            if let Some(event_usage) = event_usage {
                aggregated_token_usage.add_assign(&event_usage);
                has_aggregated_token_usage = true;
                record_model_summary(
                    &mut model_summaries,
                    &current_model_context,
                    &event_usage,
                    timestamp_ms,
                );
            }

            if let Some(total_usage) = total_usage {
                previous_total_token_usage = Some(total_usage);
            }
        }
    }

    let mut call_summaries = call_summaries
        .into_values()
        .map(|summary| CodexToolCallSummary {
            name: summary.name,
            namespace: summary.namespace,
            count: summary.count,
            latest_at_ms: summary.latest_at_ms,
            sample_arguments_preview: summary.sample_arguments_preview,
        })
        .collect::<Vec<_>>();
    call_summaries.sort_by(|left, right| {
        right
            .count
            .cmp(&left.count)
            .then_with(|| left.name.cmp(&right.name))
    });

    let mut model_summaries = model_summaries
        .into_values()
        .map(|summary| CodexModelUsageSummary {
            model: summary.model,
            reasoning_effort: summary.reasoning_effort,
            event_count: summary.event_count,
            token_usage: summary.token_usage,
            first_event_at_ms: summary.first_event_at_ms,
            latest_event_at_ms: summary.latest_event_at_ms,
            is_fallback_model: summary.is_fallback_model,
        })
        .collect::<Vec<_>>();
    model_summaries.sort_by(|left, right| {
        right
            .token_usage
            .total_tokens
            .cmp(&left.token_usage.total_tokens)
            .then_with(|| left.model.cmp(&right.model))
    });

    let token_aggregation = CodexTokenAggregation {
        usage: has_aggregated_token_usage.then_some(aggregated_token_usage),
        latest_total_usage: latest_total_token_usage.clone(),
        latest_last_usage: latest_last_token_usage.clone(),
        event_count: token_event_count,
        last_usage_event_count,
        derived_usage_event_count,
        missing_usage_event_count,
        first_event_at_ms: first_token_event_at_ms,
        latest_event_at_ms: latest_token_event_at_ms,
        model_context_window,
    };
    thread.token_usage = token_aggregation
        .usage
        .clone()
        .or_else(|| latest_total_token_usage.clone());
    thread.token_event_count = token_event_count;

    Ok(CodexThreadDetail {
        thread,
        messages,
        calls,
        call_summaries,
        model_summaries,
        token_aggregation,
        latest_total_token_usage,
        latest_last_token_usage,
        token_event_count,
        omitted_message_count,
        omitted_call_count,
        parse_warning_count,
        parse_warnings,
    })
}

fn parse_rollout_timeline_page(
    rollout_path: &Path,
    offset: usize,
    limit: usize,
) -> Result<CodexThreadTimelinePage, String> {
    let file = File::open(rollout_path).map_err(|error| {
        format!(
            "Failed to open Codex rollout '{}': {error}",
            rollout_path.display()
        )
    })?;
    let reader = BufReader::new(file);
    let mut items = Vec::new();
    let mut item_index = 0usize;
    let mut has_more = false;
    let mut parse_warning_count = 0;
    let mut parse_warnings = Vec::new();

    for (line_index, line) in reader.lines().enumerate() {
        let line = match line {
            Ok(line) => line,
            Err(error) => {
                record_parse_warning(
                    &mut parse_warning_count,
                    &mut parse_warnings,
                    format!("line {}: {error}", line_index + 1),
                );
                continue;
            }
        };
        let value = match serde_json::from_str::<Value>(&line) {
            Ok(value) => value,
            Err(error) => {
                record_parse_warning(
                    &mut parse_warning_count,
                    &mut parse_warnings,
                    format!("line {}: {error}", line_index + 1),
                );
                continue;
            }
        };

        let root_type = value.get("type").and_then(Value::as_str).unwrap_or("");
        let payload = value.get("payload").unwrap_or(&Value::Null);
        let payload_type = payload.get("type").and_then(Value::as_str).unwrap_or("");
        let timestamp_ms = value
            .get("timestamp")
            .and_then(Value::as_str)
            .and_then(parse_timestamp_ms);

        let item = if root_type == "response_item" && payload_type == "message" {
            conversation_message_from_payload(payload, timestamp_ms, usize::MAX).map(|message| {
                CodexConversationTimelineItem {
                    item_type: "message".to_string(),
                    timestamp_ms,
                    message: Some(message),
                    call: None,
                }
            })
        } else if root_type == "response_item" && is_tool_call_payload(payload_type) {
            Some(CodexConversationTimelineItem {
                item_type: "toolCall".to_string(),
                timestamp_ms,
                message: None,
                call: Some(tool_call_from_payload(payload, payload_type, timestamp_ms)),
            })
        } else {
            None
        };

        let Some(item) = item else {
            continue;
        };

        if item_index < offset {
            item_index += 1;
            continue;
        }

        if items.len() >= limit {
            has_more = true;
            break;
        }

        items.push(item);
        item_index += 1;
    }

    let returned_items = items.len();
    let next_offset = offset + returned_items;
    Ok(CodexThreadTimelinePage {
        items,
        offset,
        next_offset,
        limit,
        has_more,
        returned_items,
        scanned_item_count: item_index,
        parse_warning_count,
        parse_warnings,
    })
}

fn fallback_model_context(thread: &CodexThreadSummary) -> CodexModelContext {
    let model = thread
        .model
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("未知模型")
        .to_string();

    CodexModelContext {
        model,
        reasoning_effort: thread.reasoning_effort.clone(),
        is_fallback_model: thread.model.is_none(),
    }
}

fn model_context_from_turn_payload(payload: &Value) -> Option<CodexModelContext> {
    let model = first_string_value(&[
        payload.get("model"),
        payload
            .get("collaboration_mode")
            .and_then(|value| value.get("settings"))
            .and_then(|value| value.get("model")),
    ])?;
    let reasoning_effort = first_string_value(&[
        payload.get("effort"),
        payload.get("reasoning_effort"),
        payload
            .get("collaboration_mode")
            .and_then(|value| value.get("settings"))
            .and_then(|value| value.get("reasoning_effort")),
    ]);

    Some(CodexModelContext {
        model,
        reasoning_effort,
        is_fallback_model: false,
    })
}

fn first_string_value(values: &[Option<&Value>]) -> Option<String> {
    values
        .iter()
        .filter_map(|value| value.and_then(Value::as_str))
        .map(str::trim)
        .find(|value| !value.is_empty())
        .map(ToString::to_string)
}

fn conversation_message_from_payload(
    payload: &Value,
    timestamp_ms: Option<i64>,
    max_chars: usize,
) -> Option<CodexConversationMessage> {
    let role = payload.get("role").and_then(Value::as_str)?;
    if role != "user" && role != "assistant" {
        return None;
    }

    let raw_text = extract_content_text(payload.get("content").unwrap_or(&Value::Null));
    let normalized = normalize_text(&raw_text);
    if normalized.is_empty() {
        return None;
    }
    let char_count = normalized.chars().count();
    let truncated = truncate_chars(&normalized, max_chars);

    Some(CodexConversationMessage {
        role: role.to_string(),
        phase: payload
            .get("phase")
            .and_then(Value::as_str)
            .map(ToString::to_string),
        timestamp_ms,
        text: truncated.text,
        char_count,
        truncated: truncated.truncated,
    })
}

fn extract_content_text(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(items) => items
            .iter()
            .filter_map(|item| {
                item.get("text")
                    .and_then(Value::as_str)
                    .or_else(|| item.get("content").and_then(Value::as_str))
            })
            .collect::<Vec<_>>()
            .join("\n\n"),
        Value::Object(_) => content
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        _ => String::new(),
    }
}

fn is_tool_call_payload(payload_type: &str) -> bool {
    payload_type == "function_call"
        || (payload_type.ends_with("_call") && !payload_type.ends_with("_output"))
}

fn tool_call_from_payload(
    payload: &Value,
    payload_type: &str,
    timestamp_ms: Option<i64>,
) -> CodexToolCall {
    let name = payload
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(payload_type)
        .to_string();
    let namespace = payload
        .get("namespace")
        .and_then(Value::as_str)
        .map(ToString::to_string);
    let call_id = payload
        .get("call_id")
        .or_else(|| payload.get("id"))
        .and_then(Value::as_str)
        .map(ToString::to_string);

    CodexToolCall {
        name,
        namespace,
        call_id,
        kind: payload_type.to_string(),
        timestamp_ms,
        arguments_preview: arguments_preview(payload),
    }
}

fn arguments_preview(payload: &Value) -> String {
    let Some(arguments) = payload.get("arguments") else {
        return "-".to_string();
    };

    if let Some(arguments) = arguments.as_str() {
        if let Ok(parsed) = serde_json::from_str::<Value>(arguments) {
            return truncate_chars(&compact_json(&parsed), MAX_ARGUMENT_CHARS).text;
        }
        return truncate_chars(&normalize_text(arguments), MAX_ARGUMENT_CHARS).text;
    }

    truncate_chars(&compact_json(arguments), MAX_ARGUMENT_CHARS).text
}

fn compact_json(value: &Value) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| value.to_string())
}

fn record_call_summary(summaries: &mut BTreeMap<String, MutableCallSummary>, call: &CodexToolCall) {
    let key = format!("{}::{}", call.namespace.as_deref().unwrap_or(""), call.name);
    let entry = summaries.entry(key).or_insert_with(|| MutableCallSummary {
        name: call.name.clone(),
        namespace: call.namespace.clone(),
        count: 0,
        latest_at_ms: None,
        sample_arguments_preview: call.arguments_preview.clone(),
    });

    entry.count += 1;
    if call.timestamp_ms > entry.latest_at_ms {
        entry.latest_at_ms = call.timestamp_ms;
        entry.sample_arguments_preview = call.arguments_preview.clone();
    }
}

fn record_model_summary(
    summaries: &mut BTreeMap<String, MutableModelUsageSummary>,
    context: &CodexModelContext,
    usage: &CodexTokenUsage,
    timestamp_ms: Option<i64>,
) {
    let key = format!(
        "{}::{}::{}",
        context.model,
        context.reasoning_effort.as_deref().unwrap_or(""),
        context.is_fallback_model
    );
    let entry = summaries
        .entry(key)
        .or_insert_with(|| MutableModelUsageSummary {
            model: context.model.clone(),
            reasoning_effort: context.reasoning_effort.clone(),
            event_count: 0,
            token_usage: CodexTokenUsage::default(),
            first_event_at_ms: timestamp_ms,
            latest_event_at_ms: timestamp_ms,
            is_fallback_model: context.is_fallback_model,
        });

    entry.event_count += 1;
    entry.token_usage.add_assign(usage);
    if entry.first_event_at_ms.is_none() {
        entry.first_event_at_ms = timestamp_ms;
    }
    if timestamp_ms > entry.latest_event_at_ms {
        entry.latest_event_at_ms = timestamp_ms;
    }
}

fn merge_session_metadata(metadata: &mut CodexThreadMetadata, payload: &Value) {
    let subagent = payload.get("subagent").or_else(|| {
        payload
            .get("source")
            .and_then(|value| value.get("subagent"))
    });
    let spawn = subagent.and_then(|value| value.get("thread_spawn"));
    metadata.parent_thread_id = metadata.parent_thread_id.clone().or_else(|| {
        first_string_value(&[
            payload.get("parent_thread_id"),
            spawn.and_then(|value| value.get("parent_thread_id")),
        ])
    });
    metadata.agent_nickname = metadata.agent_nickname.clone().or_else(|| {
        first_string_value(&[
            payload.get("agent_nickname"),
            spawn.and_then(|value| value.get("agent_nickname")),
        ])
    });
    metadata.agent_role = metadata.agent_role.clone().or_else(|| {
        first_string_value(&[
            payload.get("agent_role"),
            spawn.and_then(|value| value.get("agent_role")),
        ])
    });
}

fn apply_thread_metadata(thread: &mut CodexThreadSummary, metadata: CodexThreadMetadata) {
    if metadata.parent_thread_id.is_some() {
        thread.parent_thread_id = metadata.parent_thread_id;
    }
    if metadata.agent_nickname.is_some() {
        thread.agent_nickname = metadata.agent_nickname;
    }
    if metadata.agent_role.is_some() {
        thread.agent_role = metadata.agent_role;
    }
}

fn token_usage_from_value(value: &Value) -> Option<CodexTokenUsage> {
    let input_tokens = value.get("input_tokens")?.as_i64()?;
    let output_tokens = value.get("output_tokens")?.as_i64()?;
    Some(CodexTokenUsage {
        input_tokens,
        cached_input_tokens: value
            .get("cached_input_tokens")
            .and_then(Value::as_i64)
            .unwrap_or(0),
        output_tokens,
        reasoning_output_tokens: value
            .get("reasoning_output_tokens")
            .and_then(Value::as_i64)
            .unwrap_or(0),
        total_tokens: value
            .get("total_tokens")
            .and_then(Value::as_i64)
            .unwrap_or(input_tokens + output_tokens),
    })
}

impl CodexTokenUsage {
    fn add_assign(&mut self, usage: &CodexTokenUsage) {
        self.input_tokens += usage.input_tokens;
        self.cached_input_tokens += usage.cached_input_tokens;
        self.output_tokens += usage.output_tokens;
        self.reasoning_output_tokens += usage.reasoning_output_tokens;
        self.total_tokens += usage.total_tokens;
    }

    fn checked_delta(&self, previous: &CodexTokenUsage) -> Option<CodexTokenUsage> {
        if self.input_tokens < previous.input_tokens
            || self.cached_input_tokens < previous.cached_input_tokens
            || self.output_tokens < previous.output_tokens
            || self.reasoning_output_tokens < previous.reasoning_output_tokens
            || self.total_tokens < previous.total_tokens
        {
            return None;
        }

        Some(CodexTokenUsage {
            input_tokens: self.input_tokens - previous.input_tokens,
            cached_input_tokens: self.cached_input_tokens - previous.cached_input_tokens,
            output_tokens: self.output_tokens - previous.output_tokens,
            reasoning_output_tokens: self.reasoning_output_tokens
                - previous.reasoning_output_tokens,
            total_tokens: self.total_tokens - previous.total_tokens,
        })
    }
}

fn record_parse_warning(count: &mut i64, warnings: &mut Vec<String>, warning: String) {
    *count += 1;
    if warnings.len() < MAX_PARSE_WARNINGS {
        warnings.push(warning);
    }
}

fn parse_timestamp_ms(timestamp: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(timestamp)
        .ok()
        .map(|value| value.timestamp_millis())
}

fn normalize_text(value: &str) -> String {
    value
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

struct TruncatedText {
    text: String,
    truncated: bool,
}

fn truncate_chars(value: &str, max_chars: usize) -> TruncatedText {
    if value.chars().count() <= max_chars {
        return TruncatedText {
            text: value.to_string(),
            truncated: false,
        };
    }

    let mut text = value.chars().take(max_chars).collect::<String>();
    text.push_str("\n...[已截断]");
    TruncatedText {
        text,
        truncated: true,
    }
}

fn resolve_rollout_path(paths: &CodexPaths, stored_path: &str) -> Result<PathBuf, String> {
    let candidates = rollout_candidate_paths(paths, stored_path);
    for candidate in &candidates {
        if candidate.exists() {
            return Ok(candidate.clone());
        }
    }

    let checked_paths = candidates
        .iter()
        .map(|path| display_path(path))
        .collect::<Vec<_>>()
        .join(", ");
    Err(format!(
        "Codex rollout file was not found. Checked: {checked_paths}"
    ))
}

fn rollout_candidate_paths(paths: &CodexPaths, stored_path: &str) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    let stored = path_from_stored_path(stored_path);

    if let Some(relative) = rollout_relative_path(&stored, &paths.sessions_path)
        .or_else(|| rollout_relative_path(&stored, &paths.archived_sessions_path))
    {
        push_unique_path(&mut candidates, paths.sessions_path.join(&relative));
        push_unique_path(&mut candidates, paths.archived_sessions_path.join(relative));
    } else {
        push_unique_path(&mut candidates, stored.clone());
        if !stored.is_absolute() {
            push_unique_path(&mut candidates, paths.sessions_path.join(&stored));
            push_unique_path(&mut candidates, paths.archived_sessions_path.join(stored));
        }
    }

    candidates
}

fn rollout_relative_path(path: &Path, root: &Path) -> Option<PathBuf> {
    path.strip_prefix(root).ok().map(Path::to_path_buf)
}

fn push_unique_path(paths: &mut Vec<PathBuf>, path: PathBuf) {
    if !paths.iter().any(|candidate| candidate == &path) {
        paths.push(path);
    }
}

fn file_size_for_path(path: &Path) -> Option<i64> {
    fs::metadata(path)
        .ok()
        .and_then(|metadata| i64::try_from(metadata.len()).ok())
}

fn file_modified_at_ms(path: &Path) -> Option<i64> {
    fs::metadata(path)
        .ok()
        .and_then(|metadata| metadata.modified().ok())
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
}

fn path_from_stored_path(stored_path: &str) -> PathBuf {
    PathBuf::from(display_stored_path(stored_path))
}

fn cache_entry_from_detail(
    detail: &CodexThreadDetail,
    file_size_bytes: i64,
    modified_at_ms: i64,
) -> storage::CodexThreadRollupCacheEntry {
    let usage = detail
        .token_aggregation
        .usage
        .as_ref()
        .or(detail.latest_total_token_usage.as_ref())
        .cloned()
        .unwrap_or_default();
    storage::CodexThreadRollupCacheEntry {
        thread_id: detail.thread.id.clone(),
        rollout_path: detail.thread.rollout_path.clone(),
        file_size_bytes,
        modified_at_ms,
        input_tokens: usage.input_tokens,
        cached_input_tokens: usage.cached_input_tokens,
        output_tokens: usage.output_tokens,
        reasoning_output_tokens: usage.reasoning_output_tokens,
        total_tokens: usage.total_tokens,
        token_event_count: detail.token_event_count,
        parsed_at_ms: current_time_ms(),
    }
}

fn display_stored_path(stored_path: &str) -> String {
    stored_path
        .strip_prefix(r"\\?\")
        .unwrap_or(stored_path)
        .to_string()
}

fn display_path(path: &Path) -> String {
    display_stored_path(&path.display().to_string())
}

fn current_time_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn thread_summary_accepts_nullable_codex_state_columns() {
        let connection = Connection::open_in_memory().expect("in-memory database should open");
        let thread = connection
            .query_row(
                "
                SELECT 'thread-1',
                       NULL,
                       NULL,
                       NULL,
                       NULL,
                       NULL,
                       NULL,
                       NULL,
                       NULL,
                       NULL,
                       NULL,
                       NULL,
                       NULL,
                       NULL,
                       NULL,
                       NULL
                ",
                [],
                thread_summary_from_row,
            )
            .expect("nullable Codex state columns should be tolerated");

        assert_eq!(thread.id, "thread-1");
        assert_eq!(thread.title, "");
        assert_eq!(thread.preview, "");
        assert_eq!(thread.source, "unknown");
        assert_eq!(thread.thread_source, "main");
        assert_eq!(thread.thread_kind, "main");
        assert_eq!(thread.model_provider, "unknown");
        assert_eq!(thread.tokens_used, 0);
        assert!(!thread.has_user_event);
        assert!(!thread.archived);
    }

    #[test]
    fn thread_summary_reads_subagent_metadata_from_source_json() {
        let connection = Connection::open_in_memory().expect("in-memory database should open");
        let source = json!({
            "subagent": {
                "thread_spawn": {
                    "parent_thread_id": "parent-1",
                    "agent_nickname": "Curie",
                    "agent_role": "worker"
                }
            }
        })
        .to_string();
        let thread = connection
            .query_row(
                "
                SELECT 'thread-1',
                       'Sub task',
                       '',
                       'D:/repo',
                       'rollout.jsonl',
                       ?1,
                       NULL,
                       'openai',
                       'gpt-5',
                       NULL,
                       42,
                       1,
                       0,
                       NULL,
                       NULL,
                       NULL
                ",
                params![source],
                thread_summary_from_row,
            )
            .expect("source JSON should classify and hydrate SubAgent metadata");

        assert_eq!(thread.thread_source, "subagent");
        assert_eq!(thread.thread_kind, "subagent");
        assert_eq!(thread.parent_thread_id.as_deref(), Some("parent-1"));
        assert_eq!(thread.agent_nickname.as_deref(), Some("Curie"));
        assert_eq!(thread.agent_role.as_deref(), Some("worker"));
    }

    #[test]
    fn token_usage_accepts_legacy_records_without_total_tokens() {
        let usage = token_usage_from_value(&json!({
            "input_tokens": 100,
            "cached_input_tokens": 40,
            "output_tokens": 12,
            "reasoning_output_tokens": 5
        }))
        .expect("legacy token usage should parse");

        assert_eq!(usage.input_tokens, 100);
        assert_eq!(usage.cached_input_tokens, 40);
        assert_eq!(usage.output_tokens, 12);
        assert_eq!(usage.reasoning_output_tokens, 5);
        assert_eq!(usage.total_tokens, 112);
    }

    #[test]
    fn token_usage_delta_rejects_backwards_cumulative_totals() {
        let previous = CodexTokenUsage {
            input_tokens: 100,
            cached_input_tokens: 20,
            output_tokens: 10,
            reasoning_output_tokens: 4,
            total_tokens: 110,
        };
        let current = CodexTokenUsage {
            input_tokens: 95,
            cached_input_tokens: 20,
            output_tokens: 11,
            reasoning_output_tokens: 5,
            total_tokens: 106,
        };

        assert!(current.checked_delta(&previous).is_none());
    }

    #[test]
    fn session_metadata_reads_subagent_spawn_shape() {
        let mut metadata = CodexThreadMetadata::default();
        merge_session_metadata(
            &mut metadata,
            &json!({
                "source": {
                    "subagent": {
                        "thread_spawn": {
                            "parent_thread_id": "parent-1",
                            "agent_nickname": "Banach",
                            "agent_role": "worker"
                        }
                    }
                },
                "thread_source": "subagent"
            }),
        );

        assert_eq!(metadata.parent_thread_id.as_deref(), Some("parent-1"));
        assert_eq!(metadata.agent_nickname.as_deref(), Some("Banach"));
        assert_eq!(metadata.agent_role.as_deref(), Some("worker"));
    }

    #[test]
    fn rollout_candidates_prefer_active_sessions_over_archived_sessions() {
        let codex_home = PathBuf::from(r"C:\Users\tester\.codex");
        let paths = CodexPaths {
            sessions_path: codex_home.join(SESSIONS_DIR),
            archived_sessions_path: codex_home.join(ARCHIVED_SESSIONS_DIR),
            state_database_path: codex_home.join("state_5.sqlite"),
            codex_home,
        };
        let stored_path = paths
            .archived_sessions_path
            .join("2026")
            .join("07")
            .join("03")
            .join("rollout-test.jsonl");

        let candidates = rollout_candidate_paths(&paths, &stored_path.display().to_string());

        assert_eq!(
            candidates.first(),
            Some(
                &paths
                    .sessions_path
                    .join("2026")
                    .join("07")
                    .join("03")
                    .join("rollout-test.jsonl")
            )
        );
        assert_eq!(candidates.get(1), Some(&stored_path));
    }

    #[test]
    fn rollout_timeline_page_reads_only_requested_window() {
        let path = env::temp_dir().join(format!(
            "codex-usage-monitor-rollout-page-{}.jsonl",
            std::process::id()
        ));
        let content = [
            r#"{"timestamp":"2026-07-03T00:00:00Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"text":"first"}]}}"#,
            r#"{"timestamp":"2026-07-03T00:00:00.500Z","type":"response_item","payload":{"type":"function_call","name":"shell_command","namespace":"functions","call_id":"call-1","arguments":"{\"command\":\"git status\"}"}}"#,
            r#"{"timestamp":"2026-07-03T00:00:01Z","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"text":"second"}]}}"#,
            r#"{"timestamp":"2026-07-03T00:00:02Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"text":"third"}]}}"#,
        ]
        .join("\n");
        fs::write(&path, content).expect("test rollout should be written");

        let page = parse_rollout_timeline_page(&path, 1, 1).expect("timeline page should parse");
        let _ = fs::remove_file(&path);

        assert_eq!(page.offset, 1);
        assert_eq!(page.next_offset, 2);
        assert!(page.has_more);
        assert_eq!(page.returned_items, 1);
        let call = page.items[0]
            .call
            .as_ref()
            .expect("second item should be a call");
        assert_eq!(call.name, "shell_command");
        assert_eq!(call.namespace.as_deref(), Some("functions"));
        assert_eq!(call.call_id.as_deref(), Some("call-1"));
    }
}
