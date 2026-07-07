use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{Emitter, Manager};

use crate::{notifications, settings, storage, tray};

const COLLECTION_RUN_FINISHED_EVENT: &str = "codex-usage://collection-run-finished";
const RUN_TRIGGER_MANUAL: &str = "manual";
const RUN_TRIGGER_MANUAL_START: &str = "manual_start";
const RUN_TRIGGER_STARTUP: &str = "startup";
const RUN_TRIGGER_SCHEDULED: &str = "scheduled";
const ABANDONED_RUN_ERROR: &str = "Collection run was left unfinished by a previous app session.";

#[derive(Clone, Default)]
pub struct SchedulerState {
    inner: Arc<Mutex<SchedulerRuntime>>,
}

#[derive(Debug, Default)]
struct SchedulerRuntime {
    enabled: bool,
    running: bool,
    generation: u64,
    interval_minutes: u32,
    run_count: u64,
    last_started_at_ms: Option<i64>,
    last_finished_at_ms: Option<i64>,
    next_run_at_ms: Option<i64>,
    last_success: Option<bool>,
    last_snapshot_id: Option<String>,
    last_error: Option<String>,
    consecutive_failure_count: u64,
    recovered_unfinished_run_count: u64,
    last_recovery_error: Option<String>,
}

struct CollectionRunLog {
    db_path: PathBuf,
    run_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchedulerStatus {
    pub enabled: bool,
    pub running: bool,
    pub generation: u64,
    pub interval_minutes: u32,
    pub run_count: u64,
    pub last_started_at_ms: Option<i64>,
    pub last_finished_at_ms: Option<i64>,
    pub next_run_at_ms: Option<i64>,
    pub last_success: Option<bool>,
    pub last_snapshot_id: Option<String>,
    pub last_error: Option<String>,
    pub consecutive_failure_count: u64,
    pub recovered_unfinished_run_count: u64,
    pub last_recovery_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchedulerRunResult {
    pub started_at_ms: i64,
    pub finished_at_ms: i64,
    pub success: bool,
    pub snapshot_id: Option<String>,
    pub error: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CollectionRunFinishedEvent<'a> {
    run: &'a SchedulerRunResult,
    dashboard: &'a crate::CodexDashboardResult,
}

pub fn status(state: &SchedulerState) -> SchedulerStatus {
    let runtime = state.inner.lock().expect("scheduler state poisoned");
    status_from_runtime(&runtime)
}

pub fn start(app: tauri::AppHandle, state: SchedulerState) -> Result<SchedulerStatus, String> {
    let app_settings = settings::load_settings(&app)?;
    configure_with_settings(app, state, &app_settings, true)
}

pub fn start_if_configured(app: tauri::AppHandle, state: SchedulerState) {
    let Ok(app_settings) = settings::load_settings(&app) else {
        return;
    };
    if app_settings.auto_refresh_enabled {
        let immediate_trigger = app_settings
            .collect_on_startup
            .then_some(RUN_TRIGGER_STARTUP);
        let _ = start_with_settings(app, state, &app_settings, immediate_trigger);
    }
}

pub fn recover_unfinished_runs(app: &tauri::AppHandle, state: &SchedulerState) {
    let result = recover_unfinished_runs_inner(app);
    let mut runtime = state.inner.lock().expect("scheduler state poisoned");
    match result {
        Ok(recovered_count) => {
            runtime.recovered_unfinished_run_count = runtime
                .recovered_unfinished_run_count
                .saturating_add(recovered_count.max(0) as u64);
            runtime.last_recovery_error = None;
        }
        Err(error) => {
            runtime.last_recovery_error = Some(error);
        }
    }
}

pub fn configure_with_settings(
    app: tauri::AppHandle,
    state: SchedulerState,
    app_settings: &settings::AppSettings,
    run_immediately: bool,
) -> Result<SchedulerStatus, String> {
    if app_settings.auto_refresh_enabled {
        let immediate_trigger = run_immediately.then_some(RUN_TRIGGER_MANUAL_START);
        start_with_settings(app, state, app_settings, immediate_trigger)
    } else {
        Ok(stop(&state))
    }
}

pub fn stop(state: &SchedulerState) -> SchedulerStatus {
    let mut runtime = state.inner.lock().expect("scheduler state poisoned");
    runtime.enabled = false;
    runtime.generation = runtime.generation.saturating_add(1);
    runtime.next_run_at_ms = None;
    status_from_runtime(&runtime)
}

pub async fn run_now(
    app: tauri::AppHandle,
    state: SchedulerState,
) -> Result<SchedulerRunResult, String> {
    run_collection_once(app, state, None, RUN_TRIGGER_MANUAL).await
}

fn start_with_settings(
    app: tauri::AppHandle,
    state: SchedulerState,
    app_settings: &settings::AppSettings,
    immediate_trigger: Option<&'static str>,
) -> Result<SchedulerStatus, String> {
    let interval_minutes = app_settings.auto_refresh_interval_minutes.clamp(1, 24 * 60);
    let generation = {
        let mut runtime = state.inner.lock().expect("scheduler state poisoned");
        runtime.enabled = true;
        runtime.generation = runtime.generation.saturating_add(1);
        runtime.interval_minutes = interval_minutes;
        runtime.next_run_at_ms = Some(crate::now_ms() + i64::from(interval_minutes) * 60_000);
        runtime.last_error = None;
        runtime.generation
    };
    tray::refresh_status(&app);

    let loop_state = state.clone();
    tauri::async_runtime::spawn(async move {
        if let Some(trigger) = immediate_trigger {
            let _ = run_collection_once(app.clone(), loop_state.clone(), Some(generation), trigger)
                .await;
        }

        loop {
            tokio::time::sleep(Duration::from_secs(u64::from(interval_minutes) * 60)).await;
            if !is_generation_enabled(&loop_state, generation) {
                break;
            }

            let _ = run_collection_once(
                app.clone(),
                loop_state.clone(),
                Some(generation),
                RUN_TRIGGER_SCHEDULED,
            )
            .await;
            schedule_next_run(&loop_state, generation, interval_minutes);
            tray::refresh_status(&app);
        }
    });

    Ok(status(&state))
}

fn recover_unfinished_runs_inner(app: &tauri::AppHandle) -> Result<i64, String> {
    let app_settings = settings::load_settings(app)?;
    let db_path = settings::resolve_database_path(app, &app_settings)?;
    if !db_path.exists() {
        return Ok(0);
    }

    storage::mark_unfinished_collection_runs_abandoned(
        &db_path,
        crate::now_ms(),
        ABANDONED_RUN_ERROR,
    )
}

async fn run_collection_once(
    app: tauri::AppHandle,
    state: SchedulerState,
    generation: Option<u64>,
    trigger: &str,
) -> Result<SchedulerRunResult, String> {
    let started_at_ms = crate::now_ms();
    {
        let mut runtime = state.inner.lock().expect("scheduler state poisoned");
        if let Some(generation) = generation {
            if !runtime.enabled || runtime.generation != generation {
                return Err("Scheduler generation is no longer active.".to_string());
            }
        }
        if runtime.running {
            return Err("Scheduler collection is already running.".to_string());
        }
        runtime.running = true;
        runtime.last_started_at_ms = Some(started_at_ms);
        runtime.last_error = None;
    }
    tray::refresh_status(&app);

    let run_log = start_run_log(&app, trigger, started_at_ms);
    let dashboard = crate::collect_dashboard(&app).await;
    let finished_at_ms = crate::now_ms();
    let snapshot_id = dashboard
        .snapshot
        .as_ref()
        .map(|snapshot| snapshot.id.clone());
    let error = dashboard
        .storage_error
        .clone()
        .or_else(|| dashboard.error.clone());
    let success = dashboard.success && error.is_none();

    let consecutive_failure_count = {
        let mut runtime = state.inner.lock().expect("scheduler state poisoned");
        runtime.running = false;
        runtime.run_count = runtime.run_count.saturating_add(1);
        runtime.last_finished_at_ms = Some(finished_at_ms);
        runtime.last_success = Some(success);
        runtime.last_snapshot_id = snapshot_id.clone();
        runtime.last_error = error.clone();
        if success {
            runtime.consecutive_failure_count = 0;
        } else {
            runtime.consecutive_failure_count = runtime.consecutive_failure_count.saturating_add(1);
        }
        runtime.consecutive_failure_count
    };
    record_consecutive_failure_notification(&app, consecutive_failure_count, error.as_deref());
    tray::refresh_status(&app);

    finish_run_log(
        run_log,
        finished_at_ms,
        success,
        snapshot_id.clone(),
        error.clone(),
    );

    let result = SchedulerRunResult {
        started_at_ms,
        finished_at_ms,
        success,
        snapshot_id,
        error,
    };
    emit_collection_run_finished(&app, &result, &dashboard);

    Ok(result)
}

fn emit_collection_run_finished(
    app: &tauri::AppHandle,
    run: &SchedulerRunResult,
    dashboard: &crate::CodexDashboardResult,
) {
    let _ = app.emit(
        COLLECTION_RUN_FINISHED_EVENT,
        CollectionRunFinishedEvent { run, dashboard },
    );
}

fn record_consecutive_failure_notification(
    app: &tauri::AppHandle,
    consecutive_failure_count: u64,
    error: Option<&str>,
) {
    if consecutive_failure_count < 2 {
        return;
    }
    let Some(notification_state) = app.try_state::<notifications::NotificationState>() else {
        return;
    };

    notifications::record_candidates(
        notification_state.inner(),
        crate::now_ms(),
        vec![notifications::candidate(
            "scheduler_consecutive_failures",
            "error",
            "Codex collection keeps failing",
            format!(
                "Collection failed {consecutive_failure_count} times in a row. {}",
                error.unwrap_or("No error detail was reported.")
            ),
            "scheduler",
        )],
    );
}

fn start_run_log(
    app: &tauri::AppHandle,
    trigger: &str,
    started_at_ms: i64,
) -> Option<CollectionRunLog> {
    let app_settings = settings::load_settings(app).ok()?;
    let db_path = settings::resolve_database_path(app, &app_settings).ok()?;
    let run_id = storage::next_id("run", started_at_ms);
    let run = storage::NewCollectionRun {
        id: run_id.clone(),
        trigger: trigger.to_string(),
        started_at_ms,
        created_at_ms: crate::now_ms(),
    };

    storage::start_collection_run(&db_path, &run)
        .ok()
        .map(|_| CollectionRunLog { db_path, run_id })
}

fn finish_run_log(
    run_log: Option<CollectionRunLog>,
    finished_at_ms: i64,
    success: bool,
    snapshot_id: Option<String>,
    error: Option<String>,
) {
    let Some(run_log) = run_log else {
        return;
    };

    let finish = storage::CollectionRunFinish {
        finished_at_ms,
        success,
        snapshot_id,
        error,
    };
    let _ = storage::finish_collection_run(&run_log.db_path, &run_log.run_id, &finish);
}

fn is_generation_enabled(state: &SchedulerState, generation: u64) -> bool {
    let runtime = state.inner.lock().expect("scheduler state poisoned");
    runtime.enabled && runtime.generation == generation
}

fn schedule_next_run(state: &SchedulerState, generation: u64, interval_minutes: u32) {
    let mut runtime = state.inner.lock().expect("scheduler state poisoned");
    if runtime.enabled && runtime.generation == generation {
        runtime.next_run_at_ms = Some(crate::now_ms() + i64::from(interval_minutes) * 60_000);
    }
}

fn status_from_runtime(runtime: &SchedulerRuntime) -> SchedulerStatus {
    SchedulerStatus {
        enabled: runtime.enabled,
        running: runtime.running,
        generation: runtime.generation,
        interval_minutes: runtime.interval_minutes,
        run_count: runtime.run_count,
        last_started_at_ms: runtime.last_started_at_ms,
        last_finished_at_ms: runtime.last_finished_at_ms,
        next_run_at_ms: runtime.next_run_at_ms,
        last_success: runtime.last_success,
        last_snapshot_id: runtime.last_snapshot_id.clone(),
        last_error: runtime.last_error.clone(),
        consecutive_failure_count: runtime.consecutive_failure_count,
        recovered_unfinished_run_count: runtime.recovered_unfinished_run_count,
        last_recovery_error: runtime.last_recovery_error.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stop_disables_scheduler_and_bumps_generation_without_canceling_in_flight_run() {
        let state = SchedulerState::default();
        {
            let mut runtime = state.inner.lock().expect("scheduler state");
            runtime.enabled = true;
            runtime.running = true;
            runtime.generation = 7;
            runtime.next_run_at_ms = Some(123);
        }

        let status = stop(&state);

        assert!(!status.enabled);
        assert!(status.running);
        assert_eq!(status.generation, 8);
        assert_eq!(status.next_run_at_ms, None);
    }

    #[test]
    fn status_reports_consecutive_failure_count() {
        let state = SchedulerState::default();
        {
            let mut runtime = state.inner.lock().expect("scheduler state");
            runtime.last_success = Some(false);
            runtime.consecutive_failure_count = 3;
        }

        let status = status(&state);

        assert_eq!(status.consecutive_failure_count, 3);
    }
}
