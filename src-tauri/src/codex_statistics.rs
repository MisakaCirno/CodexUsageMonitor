use crate::{
    codex_periods::UsagePeriod,
    codex_sessions::{self, CodexTokenUsage},
    codex_usage::{self, UsageEvent, UsageLedger, UsageQuality},
    migrations,
    settings::PriceProfileSetting,
    storage,
};
use chrono::DateTime;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Instant, UNIX_EPOCH},
};

// A scan runs off the UI thread. The gate prevents concurrent windows from reading
// every rollout at once; it is released on errors and cancellation too.
static SCANNING: AtomicBool = AtomicBool::new(false);
static CANCELLED: AtomicBool = AtomicBool::new(false);
struct ScanGuard;
impl Drop for ScanGuard {
    fn drop(&mut self) {
        SCANNING.store(false, Ordering::Release);
    }
}
pub fn cancel_scan() {
    CANCELLED.store(true, Ordering::Release);
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatisticsRequest {
    pub start_at_ms: Option<i64>,
    pub end_at_ms: Option<i64>,
    pub thread_id: Option<String>,
    pub include_descendants: bool,
    pub include_archived: bool,
    pub utc_offset_minutes: i32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgress {
    pub completed_files: usize,
    pub total_files: usize,
    pub cached_files: usize,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageTotals {
    pub usage: CodexTokenUsage,
    pub event_count: i64,
    pub cost_usd: f64,
    pub input_cost_usd: f64,
    pub cached_input_cost_usd: f64,
    pub cache_write_cost_usd: f64,
    pub output_cost_usd: f64,
    pub unpriced_tokens: i64,
    pub unpriced_events: i64,
}
impl UsageTotals {
    fn add_event(&mut self, event: &UsageEvent, cost: Option<Cost>) {
        self.usage.add_assign(&event.usage);
        self.event_count += 1;
        if let Some(cost) = cost {
            self.input_cost_usd += cost.input;
            self.cached_input_cost_usd += cost.cached;
            self.cache_write_cost_usd += cost.write;
            self.output_cost_usd += cost.output;
            self.cost_usd += cost.input + cost.cached + cost.write + cost.output;
        } else {
            self.unpriced_tokens += event.usage.total_tokens;
            self.unpriced_events += 1;
        }
    }
    fn add_assign(&mut self, other: &Self) {
        self.usage.add_assign(&other.usage);
        self.event_count += other.event_count;
        self.cost_usd += other.cost_usd;
        self.input_cost_usd += other.input_cost_usd;
        self.cached_input_cost_usd += other.cached_input_cost_usd;
        self.cache_write_cost_usd += other.cache_write_cost_usd;
        self.output_cost_usd += other.output_cost_usd;
        self.unpriced_tokens += other.unpriced_tokens;
        self.unpriced_events += other.unpriced_events;
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatistics {
    pub model: String,
    pub reasoning_effort: Option<String>,
    pub totals: UsageTotals,
    pub price: Option<ModelPrice>,
    pub long_context_events: i64,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyStatistics {
    pub date: String,
    pub totals: UsageTotals,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadStatistics {
    pub id: String,
    pub title: String,
    pub parent_thread_id: Option<String>,
    pub forked_from_id: Option<String>,
    pub is_subagent: bool,
    pub archived: bool,
    pub in_scope: bool,
    pub own: UsageTotals,
    pub tree: UsageTotals,
    pub descendant_count: usize,
}
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatisticsReport {
    #[serde(skip)]
    pub all_local_tokens: i64,
    #[serde(skip)]
    pub utc_offset_minutes: i32,
    pub account_lifetime_share: Option<crate::codex_account_share::AccountShare>,
    pub codex_home: String,
    pub scanned_files: usize,
    pub cached_files: usize,
    pub failed_files: usize,
    pub unstable_files: usize,
    pub duplicate_files: usize,
    pub missing_rollouts: usize,
    pub discovered_threads: usize,
    pub included_threads: usize,
    pub undated_events: i64,
    pub elapsed_ms: u128,
    pub generated_at_ms: i64,
    pub periods: Vec<PeriodStatistics>,
    pub totals: UsageTotals,
    pub main_totals: UsageTotals,
    pub subagent_totals: UsageTotals,
    pub quality: UsageQuality,
    pub models: Vec<ModelStatistics>,
    pub days: Vec<DailyStatistics>,
    pub threads: Vec<ThreadStatistics>,
    pub warnings: Vec<String>,
    pub pricing_date: &'static str,
    pub pricing_url: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodStatistics {
    pub account_share: Option<crate::codex_account_share::AccountShare>,
    pub boundary: UsagePeriod,
    pub totals: UsageTotals,
    pub main_totals: UsageTotals,
    pub subagent_totals: UsageTotals,
    pub uncertain_totals: UsageTotals,
    pub quality: UsageQuality,
    pub undated_events: i64,
    pub included_threads: usize,
    pub models: Vec<ModelStatistics>,
    pub days: Vec<DailyStatistics>,
    pub threads: Vec<ThreadStatistics>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelPrice {
    pub input: f64,
    pub cached_input: f64,
    pub cache_write: Option<f64>,
    pub output: f64,
    pub long_context_threshold: Option<i64>,
    pub source: String,
}
#[derive(Clone, Copy)]
struct Cost {
    input: f64,
    cached: f64,
    write: f64,
    output: f64,
}

fn model_price(model: &str, profiles: &[PriceProfileSetting]) -> Option<ModelPrice> {
    // Exact IDs only. Never guess a rate from a model family or the globally active profile.
    let rates = match model {
        "gpt-6-astra" => Some((10.0, 1.0, 12.5, 50.0)),
        "gpt-5.6-sol" => Some((4.0, 0.4, 5.0, 20.0)),
        "gpt-5.6-terra" => Some((2.0, 0.2, 2.5, 12.0)),
        "gpt-5.6-luna" => Some((0.2, 0.02, 0.25, 1.2)),
        _ => None,
    };
    if let Some((input, cached_input, write, output)) = rates {
        return Some(ModelPrice {
            input,
            cached_input,
            cache_write: Some(write),
            output,
            long_context_threshold: Some(272_000),
            source: "OpenAI Standard · 2026-09-22".into(),
        });
    }
    let profile = profiles.iter().find(|p| p.id == model)?;
    let rates = [
        profile.input_per_million,
        profile.cached_input_per_million,
        profile.output_per_million,
    ];
    if rates.iter().any(|v| !v.is_finite() || *v < 0.0) {
        return None;
    }
    Some(ModelPrice {
        input: rates[0],
        cached_input: rates[1],
        cache_write: None,
        output: rates[2],
        long_context_threshold: None,
        source: format!("本地价格配置 · {}", profile.label),
    })
}

fn price_event(event: &UsageEvent, price: Option<&ModelPrice>) -> Option<Cost> {
    let price = price?;
    let input = event.request_input_tokens?;
    let u = &event.usage;
    if u.cached_input_tokens + u.cache_write_input_tokens > u.input_tokens {
        return None;
    }
    let long = price
        .long_context_threshold
        .is_some_and(|threshold| input > threshold);
    let input_multiplier = if long { 2.0 } else { 1.0 };
    let output_multiplier = if long { 1.5 } else { 1.0 };
    let write = if u.cache_write_input_tokens == 0 {
        0.0
    } else {
        u.cache_write_input_tokens as f64 * price.cache_write? * input_multiplier / 1_000_000.0
    };
    Some(Cost {
        input: (u.input_tokens - u.cached_input_tokens - u.cache_write_input_tokens) as f64
            * price.input
            * input_multiplier
            / 1_000_000.0,
        cached: u.cached_input_tokens as f64 * price.cached_input * input_multiplier / 1_000_000.0,
        write,
        // Reasoning is already included in output_tokens.
        output: u.output_tokens as f64 * price.output * output_multiplier / 1_000_000.0,
    })
}

fn fingerprint(path: &Path) -> Result<(i64, String), String> {
    let metadata = fs::metadata(path).map_err(|e| e.to_string())?;
    let modified = metadata
        .modified()
        .map_err(|e| e.to_string())?
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?;
    Ok((metadata.len() as i64, modified.as_nanos().to_string()))
}
fn discover(
    dir: &Path,
    paths: &mut BTreeMap<PathBuf, bool>,
    archived: bool,
    warnings: &mut Vec<String>,
) {
    if !dir.exists() {
        return;
    }
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => {
            warnings.push(format!("无法读取目录 {}: {e}", dir.display()));
            return;
        }
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                warnings.push(e.to_string());
                continue;
            }
        };
        let kind = match entry.file_type() {
            Ok(kind) => kind,
            Err(e) => {
                warnings.push(e.to_string());
                continue;
            }
        };
        if kind.is_dir() {
            discover(&entry.path(), paths, archived, warnings);
        } else if kind.is_file() && entry.path().extension().is_some_and(|e| e == "jsonl") {
            match entry.path().canonicalize() {
                Ok(path) => {
                    paths.insert(path, archived);
                }
                Err(e) => warnings.push(format!("无法定位日志 {}: {e}", entry.path().display())),
            }
        }
    }
}

fn cached_ledger(
    connection: &Connection,
    path: &Path,
    stamp: &(i64, String),
) -> Option<UsageLedger> {
    let json: Option<String> = connection.query_row(
        "SELECT ledger_json FROM codex_usage_ledger_cache WHERE path=?1 AND file_size=?2 AND modified_ns=?3 AND parser_version=?4",
        params![path.to_string_lossy(), stamp.0, stamp.1, codex_usage::PARSER_VERSION], |r| r.get(0)).optional().ok().flatten();
    json.and_then(|s| serde_json::from_str(&s).ok())
}
fn store_ledger(
    connection: &Connection,
    path: &Path,
    stamp: &(i64, String),
    ledger: &UsageLedger,
) -> Result<(), String> {
    let json = serde_json::to_string(ledger).map_err(|e| e.to_string())?;
    connection.execute("INSERT INTO codex_usage_ledger_cache(path,file_size,modified_ns,parser_version,ledger_json) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(path) DO UPDATE SET file_size=excluded.file_size,modified_ns=excluded.modified_ns,parser_version=excluded.parser_version,ledger_json=excluded.ledger_json",
        params![path.to_string_lossy(), stamp.0, stamp.1, codex_usage::PARSER_VERSION, json]).map_err(|e| e.to_string())?;
    Ok(())
}

struct ThreadLedger {
    ledger: UsageLedger,
    title: String,
    archived: bool,
}

fn descendants(id: &str, parents: &HashMap<String, String>) -> HashSet<String> {
    let mut result = HashSet::from([id.to_owned()]);
    loop {
        let before = result.len();
        for (child, parent) in parents {
            if result.contains(parent) {
                result.insert(child.clone());
            }
        }
        if before == result.len() {
            break;
        }
    }
    result
}

// An inherited snapshot can retain old contexts or be re-timestamped. Compare only
// along explicit fork ancestry; equal token counts in unrelated agents are valid.
fn remove_fork_replays(threads: &mut BTreeMap<String, ThreadLedger>) {
    type Snapshot = (CodexTokenUsage, Option<CodexTokenUsage>);
    let snapshots: HashMap<String, HashSet<Snapshot>> = threads
        .iter()
        .map(|(id, t)| {
            (
                id.clone(),
                t.ledger
                    .events
                    .iter()
                    .filter_map(|e| e.cumulative.clone().map(|c| (c, e.last.clone())))
                    .collect(),
            )
        })
        .collect();
    let forks: HashMap<String, String> = threads
        .iter()
        .filter_map(|(id, t)| {
            t.ledger
                .metadata
                .forked_from_id
                .clone()
                .map(|p| (id.clone(), p))
        })
        .collect();
    for (id, t) in threads.iter_mut() {
        let mut ancestors = Vec::new();
        let mut visited = HashSet::from([id.clone()]);
        let mut current = id;
        while let Some(parent) = forks.get(current) {
            if !visited.insert(parent.clone()) {
                break;
            }
            ancestors.push(parent.clone());
            current = parent;
        }
        t.ledger.events.retain(|event| {
            let inherited = event.cumulative.as_ref().is_some_and(|c| {
                ancestors.iter().any(|a| {
                    snapshots
                        .get(a)
                        .is_some_and(|s| s.contains(&(c.clone(), event.last.clone())))
                })
            });
            if inherited {
                t.ledger.quality.inherited_events += 1;
            }
            !inherited
        });
    }
}

pub fn scan(
    db_path: &Path,
    profiles: &[PriceProfileSetting],
    request: StatisticsRequest,
    periods: Vec<UsagePeriod>,
    progress: impl Fn(ScanProgress),
) -> Result<StatisticsReport, String> {
    if request
        .start_at_ms
        .zip(request.end_at_ms)
        .is_some_and(|(s, e)| s >= e)
    {
        return Err("结束时间必须晚于开始时间".into());
    }
    if !(-14 * 60..=14 * 60).contains(&request.utc_offset_minutes) {
        return Err("无效时区".into());
    }
    SCANNING
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .map_err(|_| "已有统计扫描正在运行")?;
    let _guard = ScanGuard;
    CANCELLED.store(false, Ordering::Release);
    let start = Instant::now();
    let home = codex_sessions::default_codex_home();
    if !home.exists() {
        return Err(format!("Codex 目录不存在：{}", home.display()));
    }
    let mut warnings = Vec::new();
    let index = match codex_sessions::statistics_thread_index() {
        Ok(index) => index,
        Err(e) => {
            warnings.push(format!("任务索引不可用，仍按 JSONL 统计：{e}"));
            Vec::new()
        }
    };
    let index: HashMap<_, _> = index.into_iter().map(|t| (t.id.clone(), t)).collect();
    let mut paths = BTreeMap::new();
    discover(&home.join("sessions"), &mut paths, false, &mut warnings);
    discover(
        &home.join("archived_sessions"),
        &mut paths,
        true,
        &mut warnings,
    );
    for thread in index.values() {
        if let Ok(path) = Path::new(&thread.rollout_path).canonicalize() {
            paths.entry(path).or_insert(thread.archived);
        }
    }
    let connection = storage::open_database(db_path)?;
    migrations::migrate(&connection)?;
    let mut report = StatisticsReport {
        all_local_tokens: 0,
        utc_offset_minutes: request.utc_offset_minutes,
        account_lifetime_share: None,
        codex_home: home.display().to_string(),
        scanned_files: paths.len(),
        cached_files: 0,
        failed_files: 0,
        unstable_files: 0,
        duplicate_files: 0,
        missing_rollouts: 0,
        discovered_threads: 0,
        included_threads: 0,
        undated_events: 0,
        elapsed_ms: 0,
        generated_at_ms: 0,
        periods: vec![],
        totals: UsageTotals::default(),
        main_totals: UsageTotals::default(),
        subagent_totals: UsageTotals::default(),
        quality: UsageQuality::default(),
        models: Vec::new(),
        days: Vec::new(),
        threads: Vec::new(),
        warnings,
        pricing_date: "2026-09-22",
        pricing_url: "https://developers.openai.com/api/docs/pricing",
    };
    let mut threads: BTreeMap<String, ThreadLedger> = BTreeMap::new();
    progress(ScanProgress {
        completed_files: 0,
        total_files: paths.len(),
        cached_files: 0,
    });
    let mut last_progress = Instant::now();
    for (i, (path, archived)) in paths.iter().enumerate() {
        if CANCELLED.load(Ordering::Acquire) {
            return Err("统计已取消".into());
        }
        let result = (|| {
            let stamp = fingerprint(path)?;
            let cached = cached_ledger(&connection, path, &stamp);
            let ledger = if let Some(ledger) = cached {
                report.cached_files += 1;
                ledger
            } else {
                let ledger = codex_usage::read_ledger(path, || CANCELLED.load(Ordering::Acquire))?;
                if fingerprint(path).ok().as_ref() == Some(&stamp) {
                    if let Err(e) = store_ledger(&connection, path, &stamp, &ledger) {
                        if !report
                            .warnings
                            .iter()
                            .any(|w| w.starts_with("缓存写入失败"))
                        {
                            report.warnings.push(format!("缓存写入失败：{e}"));
                        }
                    }
                } else {
                    report.unstable_files += 1;
                }
                ledger
            };
            let id = ledger.metadata.id.clone();
            let indexed = index.get(&id);
            let title = indexed
                .map(|t| t.title.clone())
                .filter(|s| !s.is_empty())
                .or_else(|| ledger.metadata.agent_nickname.clone())
                .unwrap_or_else(|| id.clone());
            let candidate = ThreadLedger {
                ledger,
                title,
                archived: indexed.map(|t| t.archived).unwrap_or(*archived),
            };
            if let Some(existing) = threads.get(&id) {
                report.duplicate_files += 1;
                if existing.ledger.quality.token_events >= candidate.ledger.quality.token_events {
                    return Ok::<_, String>(());
                }
            }
            threads.insert(id, candidate);
            Ok(())
        })();
        if let Err(e) = result {
            if CANCELLED.load(Ordering::Acquire) {
                return Err("统计已取消".into());
            }
            report.failed_files += 1;
            if report.warnings.len() < 16 {
                report
                    .warnings
                    .push(format!("读取失败 {}: {e}", path.display()));
            }
        }
        if last_progress.elapsed().as_millis() >= 100 || i + 1 == paths.len() {
            progress(ScanProgress {
                completed_files: i + 1,
                total_files: paths.len(),
                cached_files: report.cached_files,
            });
            last_progress = Instant::now();
        }
    }
    if CANCELLED.load(Ordering::Acquire) {
        return Err("统计已取消".into());
    }
    report.missing_rollouts = index.keys().filter(|id| !threads.contains_key(*id)).count();
    report.discovered_threads = threads.len();
    remove_fork_replays(&mut threads);
    report.all_local_tokens = threads
        .values()
        .flat_map(|t| &t.ledger.events)
        .try_fold(0_i64, |total, event| {
            total.checked_add(event.usage.total_tokens)
        })
        .ok_or("本机 Token 总量溢出")?;
    aggregate(&threads, profiles, &request, &mut report)?;
    report.periods = aggregate_periods(&threads, profiles, periods, request.utc_offset_minutes)?;
    report.elapsed_ms = start.elapsed().as_millis();
    report.generated_at_ms = chrono::Utc::now().timestamp_millis();
    Ok(report)
}

// Reuse the same deduplicated in-memory ledgers. This never scans or loads files again.
fn aggregate_periods(
    threads: &BTreeMap<String, ThreadLedger>,
    profiles: &[PriceProfileSetting],
    periods: Vec<UsagePeriod>,
    utc_offset_minutes: i32,
) -> Result<Vec<PeriodStatistics>, String> {
    let mut result = Vec::new();
    for boundary in periods {
        if CANCELLED.load(Ordering::Acquire) {
            return Err("统计已取消".into());
        }
        let mut detail = StatisticsReport::default();
        let mut uncertain = StatisticsReport::default();
        let request = |(start, end)| StatisticsRequest {
            start_at_ms: Some(start),
            end_at_ms: Some(end),
            thread_id: None,
            include_descendants: true,
            include_archived: true,
            utc_offset_minutes,
        };
        if let Some(range) = boundary.range() {
            aggregate(threads, profiles, &request(range), &mut detail)?;
        }
        if let Some(range) = boundary.uncertain_range() {
            aggregate(threads, profiles, &request(range), &mut uncertain)?;
        }
        // Retain active tasks and ancestors for drilling down, not the whole catalog three times.
        detail
            .threads
            .retain(|t| t.own.event_count > 0 || t.tree.event_count > 0);
        result.push(PeriodStatistics {
            account_share: None,
            boundary,
            totals: detail.totals,
            main_totals: detail.main_totals,
            subagent_totals: detail.subagent_totals,
            uncertain_totals: uncertain.totals,
            quality: detail.quality,
            undated_events: detail.undated_events,
            included_threads: detail.included_threads,
            models: detail.models,
            days: detail.days,
            threads: detail.threads,
        });
    }
    Ok(result)
}

fn aggregate(
    threads: &BTreeMap<String, ThreadLedger>,
    profiles: &[PriceProfileSetting],
    request: &StatisticsRequest,
    report: &mut StatisticsReport,
) -> Result<(), String> {
    let parents: HashMap<String,String> = threads.iter().filter_map(|(id,t)|
        // A user-created fork is a new task, not a subagent of its source.
        t.ledger.metadata.is_subagent.then(|| t.ledger.metadata.parent_thread_id.clone()).flatten().map(|p| (id.clone(),p))).collect();
    let selected = if let Some(id) = &request.thread_id {
        if !threads.contains_key(id) {
            return Err("所选任务没有可读取的 JSONL".into());
        }
        if request.include_descendants {
            descendants(id, &parents)
        } else {
            HashSet::from([id.clone()])
        }
    } else {
        threads.keys().cloned().collect()
    };
    let mut models: BTreeMap<(String, Option<String>), ModelStatistics> = BTreeMap::new();
    let mut days: BTreeMap<String, UsageTotals> = BTreeMap::new();
    let mut rows: BTreeMap<String, ThreadStatistics> = BTreeMap::new();
    for (id, t) in threads {
        let mut own = UsageTotals::default();
        let included = selected.contains(id) && (request.include_archived || !t.archived);
        if included {
            report.included_threads += 1;
            report.quality.add_assign(&t.ledger.quality);
        }
        for event in &t.ledger.events {
            let in_range = match event.timestamp_ms {
                Some(at) => {
                    request.start_at_ms.is_none_or(|start| at >= start)
                        && request.end_at_ms.is_none_or(|end| at < end)
                }
                None => {
                    if included {
                        report.undated_events += 1;
                    }
                    request.start_at_ms.is_none() && request.end_at_ms.is_none()
                }
            };
            if !in_range || (!request.include_archived && t.archived) {
                continue;
            }
            let model = event
                .model
                .clone()
                .unwrap_or_else(|| "未知 / 无法归属".into());
            let price = model_price(&model, profiles);
            let cost = price_event(event, price.as_ref());
            own.add_event(event, cost);
            if !included {
                continue;
            }
            report.totals.add_event(event, cost);
            if t.ledger.metadata.is_subagent {
                report.subagent_totals.add_event(event, cost);
            } else {
                report.main_totals.add_event(event, cost);
            }
            let long = price
                .as_ref()
                .and_then(|p| p.long_context_threshold)
                .zip(event.request_input_tokens)
                .is_some_and(|(threshold, input)| input > threshold);
            let row = models
                .entry((model.clone(), event.reasoning_effort.clone()))
                .or_insert_with(|| ModelStatistics {
                    model,
                    reasoning_effort: event.reasoning_effort.clone(),
                    totals: UsageTotals::default(),
                    price,
                    long_context_events: 0,
                });
            row.totals.add_event(event, cost);
            if long {
                row.long_context_events += 1;
            }
            let date = event
                .timestamp_ms
                .and_then(|at| at.checked_add(i64::from(request.utc_offset_minutes) * 60_000))
                .and_then(DateTime::from_timestamp_millis)
                .map(|d| d.format("%Y-%m-%d").to_string())
                .unwrap_or_else(|| "日期未知".into());
            days.entry(date).or_default().add_event(event, cost);
        }
        rows.insert(
            id.clone(),
            ThreadStatistics {
                id: id.clone(),
                title: t.title.clone(),
                parent_thread_id: parents.get(id).cloned(),
                forked_from_id: t.ledger.metadata.forked_from_id.clone(),
                is_subagent: t.ledger.metadata.is_subagent,
                archived: t.archived,
                in_scope: included,
                tree: own.clone(),
                own,
                descendant_count: 0,
            },
        );
    }
    // Propagate each independent ledger exactly once to each ancestor, including grandchildren.
    let own_rows: Vec<_> = rows
        .iter()
        .map(|(id, row)| (id.clone(), row.own.clone()))
        .collect();
    let mut cyclic = false;
    for (id, own) in own_rows {
        let mut visited = HashSet::from([id.clone()]);
        let mut current = &id;
        while let Some(parent) = parents.get(current) {
            if !visited.insert(parent.clone()) {
                cyclic = true;
                break;
            }
            if let Some(row) = rows.get_mut(parent) {
                row.tree.add_assign(&own);
                row.descendant_count += 1;
            }
            current = parent;
        }
    }
    if cyclic {
        report
            .warnings
            .push("任务关系存在循环，已停止循环汇总。".into());
    }
    let orphans = parents
        .values()
        .filter(|id| !threads.contains_key(*id))
        .count();
    if orphans > 0 {
        report.warnings.push(format!(
            "{orphans} 个子代理的父任务日志不在本地，仍保留其自身消耗。"
        ));
    }
    report.models = models.into_values().collect();
    report
        .models
        .sort_by_key(|m| std::cmp::Reverse(m.totals.usage.total_tokens));
    report.days = days
        .into_iter()
        .map(|(date, totals)| DailyStatistics { date, totals })
        .collect();
    report.threads = rows.into_values().collect();
    report
        .threads
        .sort_by_key(|t| std::cmp::Reverse(t.tree.usage.total_tokens));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn event(input: i64, cached: i64, write: i64, output: i64) -> UsageEvent {
        UsageEvent {
            timestamp_ms: Some(0),
            model: Some("gpt-6-astra".into()),
            reasoning_effort: None,
            usage: CodexTokenUsage {
                input_tokens: input,
                cached_input_tokens: cached,
                cache_write_input_tokens: write,
                output_tokens: output,
                reasoning_output_tokens: output / 2,
                total_tokens: input + output,
            },
            request_input_tokens: Some(input),
            cumulative: None,
            last: None,
        }
    }
    #[test]
    fn cost_partitions_input_and_does_not_double_charge_reasoning() {
        let e = event(1000, 400, 200, 100);
        let price = model_price("gpt-6-astra", &[]).unwrap();
        let c = price_event(&e, Some(&price)).unwrap();
        assert!((c.input + c.cached + c.write + c.output - 0.0119).abs() < 1e-9);
    }
    #[test]
    fn long_context_is_per_request_not_session_total() {
        let mut e = event(300_000, 0, 0, 1000);
        let price = model_price("gpt-6-astra", &[]).unwrap();
        let c = price_event(&e, Some(&price)).unwrap();
        assert!((c.input + c.output - 6.075).abs() < 1e-9);
        e.request_input_tokens = None;
        assert!(price_event(&e, Some(&price)).is_none());
        assert!(model_price("gpt-6-astra-unknown", &[]).is_none());
    }
    #[test]
    fn recursive_descendants_terminate_with_cycles() {
        let parents = HashMap::from([
            ("child".into(), "root".into()),
            ("grandchild".into(), "child".into()),
            ("root".into(), "grandchild".into()),
        ]);
        assert_eq!(descendants("root", &parents).len(), 3);
    }
    #[test]
    fn unrelated_identical_usage_is_not_fork_replay() {
        let make = |id: &str, fork: Option<&str>| {
            let mut e = event(100, 0, 0, 10);
            e.cumulative = Some(e.usage.clone());
            e.last = Some(e.usage.clone());
            ThreadLedger {
                ledger: UsageLedger {
                    metadata: codex_usage::UsageMetadata {
                        id: id.into(),
                        forked_from_id: fork.map(str::to_owned),
                        ..Default::default()
                    },
                    events: vec![e],
                    quality: Default::default(),
                },
                title: id.into(),
                archived: false,
            }
        };
        let mut threads = BTreeMap::from([
            ("root".into(), make("root", None)),
            ("fork".into(), make("fork", Some("root"))),
            ("other".into(), make("other", None)),
        ]);
        remove_fork_replays(&mut threads);
        assert_eq!(threads["fork"].ledger.events.len(), 0);
        assert_eq!(threads["other"].ledger.events.len(), 1);
    }

    fn empty_report() -> StatisticsReport {
        StatisticsReport {
            all_local_tokens: 0,
            utc_offset_minutes: 0,
            account_lifetime_share: None,
            codex_home: String::new(),
            scanned_files: 0,
            cached_files: 0,
            failed_files: 0,
            unstable_files: 0,
            duplicate_files: 0,
            missing_rollouts: 0,
            discovered_threads: 0,
            included_threads: 0,
            undated_events: 0,
            elapsed_ms: 0,
            generated_at_ms: 0,
            periods: vec![],
            totals: Default::default(),
            main_totals: Default::default(),
            subagent_totals: Default::default(),
            quality: Default::default(),
            models: vec![],
            days: vec![],
            threads: vec![],
            warnings: vec![],
            pricing_date: "test",
            pricing_url: "test",
        }
    }
    #[test]
    fn scope_filters_and_tree_totals_count_each_generation_once() {
        let mut threads = BTreeMap::new();
        for (id, parent, archived) in [
            ("root", None, false),
            ("child", Some("root"), false),
            ("grandchild", Some("child"), true),
        ] {
            let mut e = event(100, 0, 0, 10);
            e.timestamp_ms = Some(1000);
            threads.insert(
                id.into(),
                ThreadLedger {
                    title: id.into(),
                    archived,
                    ledger: UsageLedger {
                        metadata: codex_usage::UsageMetadata {
                            id: id.into(),
                            parent_thread_id: parent.map(str::to_owned),
                            is_subagent: parent.is_some(),
                            ..Default::default()
                        },
                        events: vec![e],
                        quality: Default::default(),
                    },
                },
            );
        }
        let mut request = StatisticsRequest {
            start_at_ms: Some(1000),
            end_at_ms: Some(2000),
            thread_id: Some("root".into()),
            include_descendants: true,
            include_archived: true,
            utc_offset_minutes: 480,
        };
        let mut report = empty_report();
        aggregate(&threads, &[], &request, &mut report).unwrap();
        assert_eq!(report.totals.usage.total_tokens, 330);
        assert_eq!(report.main_totals.usage.total_tokens, 110);
        assert_eq!(report.subagent_totals.usage.total_tokens, 220);
        assert_eq!(
            report
                .threads
                .iter()
                .find(|r| r.id == "root")
                .unwrap()
                .tree
                .usage
                .total_tokens,
            330
        );
        assert_eq!(report.days[0].totals.usage.total_tokens, 330);
        request.include_archived = false;
        let mut report = empty_report();
        aggregate(&threads, &[], &request, &mut report).unwrap();
        assert_eq!(report.totals.usage.total_tokens, 220);
        request.include_descendants = false;
        let mut report = empty_report();
        aggregate(&threads, &[], &request, &mut report).unwrap();
        assert_eq!(report.totals.usage.total_tokens, 110);
        assert_eq!(
            report
                .threads
                .iter()
                .filter(|t| t.in_scope)
                .map(|t| t.id.as_str())
                .collect::<Vec<_>>(),
            vec!["root"]
        );
        request.end_at_ms = Some(1000);
        let mut report = empty_report();
        aggregate(&threads, &[], &request, &mut report).unwrap();
        assert_eq!(report.totals.usage.total_tokens, 0);
    }
    #[test]
    fn unknown_models_keep_tokens_and_cache_invalidates_on_version_or_file_change() {
        let mut e = event(100, 0, 0, 10);
        e.model = Some("unknown".into());
        let mut totals = UsageTotals::default();
        totals.add_event(&e, price_event(&e, None));
        assert_eq!(totals.unpriced_tokens, 110);
        assert_eq!(totals.unpriced_events, 1);
        let connection = Connection::open_in_memory().unwrap();
        migrations::migrate(&connection).unwrap();
        let ledger = UsageLedger {
            events: vec![e],
            ..Default::default()
        };
        let path = Path::new("test.jsonl");
        let stamp = (100, "1000".into());
        store_ledger(&connection, path, &stamp, &ledger).unwrap();
        assert!(cached_ledger(&connection, path, &stamp).is_some());
        assert!(cached_ledger(&connection, path, &(101, "1000".into())).is_none());
        assert!(cached_ledger(&connection, path, &(100, "1001".into())).is_none());
        connection
            .execute("UPDATE codex_usage_ledger_cache SET parser_version=0", [])
            .unwrap();
        assert!(cached_ledger(&connection, path, &stamp).is_none());
    }

    #[test]
    fn overlapping_periods_include_archived_agents_and_separate_reset_uncertainty() {
        let mut threads = BTreeMap::new();
        for (id, child) in [("root", false), ("child", true)] {
            let events = [
                Some(999),
                Some(1000),
                Some(1999),
                Some(2000),
                Some(2999),
                Some(3000),
                None,
            ]
            .into_iter()
            .map(|at| {
                let mut e = event(100, 0, 0, 10);
                e.timestamp_ms = at;
                if child {
                    e.model = Some("unknown-model".into());
                }
                e
            })
            .collect();
            threads.insert(
                id.into(),
                ThreadLedger {
                    title: id.into(),
                    archived: child,
                    ledger: UsageLedger {
                        metadata: codex_usage::UsageMetadata {
                            id: id.into(),
                            parent_thread_id: child.then(|| "root".into()),
                            is_subagent: child,
                            ..Default::default()
                        },
                        events,
                        quality: Default::default(),
                    },
                },
            );
        }
        let period = |key: &str, start, earliest| UsagePeriod {
            key: key.into(),
            label: key.into(),
            status: "active".into(),
            precision: "derived".into(),
            start_at_ms: Some(start),
            earliest_start_at_ms: earliest,
            end_at_ms: Some(4000),
            counted_until_ms: 3000,
            observed_at_ms: Some(3000),
            remaining_percent: None,
            notes: vec![],
        };
        let periods = aggregate_periods(
            &threads,
            &[],
            vec![
                period("5h", 2000, Some(1000)),
                period("7d", 1000, None),
                period("subscription", 0, None),
            ],
            480,
        )
        .unwrap();
        let p = &periods[0];
        assert_eq!(p.totals.usage.total_tokens, 440);
        assert_eq!(p.uncertain_totals.usage.total_tokens, 440);
        assert_eq!(p.main_totals.usage.total_tokens, 220);
        assert_eq!(p.subagent_totals.usage.total_tokens, 220);
        assert_eq!(p.totals.unpriced_tokens, 220);
        assert!((p.totals.cost_usd - 0.003).abs() < 1e-9);
        assert_eq!(p.undated_events, 2);
        assert_eq!(periods[1].totals.usage.total_tokens, 880);
        assert_eq!(periods[2].totals.usage.total_tokens, 1100);
        for p in &periods {
            let sum = p.totals.usage.total_tokens;
            assert_eq!(
                p.models
                    .iter()
                    .map(|m| m.totals.usage.total_tokens)
                    .sum::<i64>(),
                sum
            );
            assert_eq!(
                p.days
                    .iter()
                    .map(|d| d.totals.usage.total_tokens)
                    .sum::<i64>(),
                sum
            );
            assert_eq!(
                p.threads
                    .iter()
                    .map(|t| t.own.usage.total_tokens)
                    .sum::<i64>(),
                sum
            );
            assert_eq!(
                p.threads
                    .iter()
                    .find(|t| t.id == "root")
                    .unwrap()
                    .tree
                    .usage
                    .total_tokens,
                sum
            );
        }
    }
}
