use serde::Serialize;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use crate::settings;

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
        let _ = configure_with_settings(app, state, &app_settings, app_settings.collect_on_startup);
    }
}

pub fn configure_with_settings(
    app: tauri::AppHandle,
    state: SchedulerState,
    app_settings: &settings::AppSettings,
    run_immediately: bool,
) -> Result<SchedulerStatus, String> {
    if app_settings.auto_refresh_enabled {
        start_with_settings(app, state, app_settings, run_immediately)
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
    run_collection_once(app, state, None).await
}

fn start_with_settings(
    app: tauri::AppHandle,
    state: SchedulerState,
    app_settings: &settings::AppSettings,
    run_immediately: bool,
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

    let loop_state = state.clone();
    tauri::async_runtime::spawn(async move {
        if run_immediately {
            let _ = run_collection_once(app.clone(), loop_state.clone(), Some(generation)).await;
        }

        loop {
            tokio::time::sleep(Duration::from_secs(u64::from(interval_minutes) * 60)).await;
            if !is_generation_enabled(&loop_state, generation) {
                break;
            }

            let _ = run_collection_once(app.clone(), loop_state.clone(), Some(generation)).await;
            schedule_next_run(&loop_state, generation, interval_minutes);
        }
    });

    Ok(status(&state))
}

async fn run_collection_once(
    app: tauri::AppHandle,
    state: SchedulerState,
    generation: Option<u64>,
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

    {
        let mut runtime = state.inner.lock().expect("scheduler state poisoned");
        runtime.running = false;
        runtime.run_count = runtime.run_count.saturating_add(1);
        runtime.last_finished_at_ms = Some(finished_at_ms);
        runtime.last_success = Some(success);
        runtime.last_snapshot_id = snapshot_id.clone();
        runtime.last_error = error.clone();
    }

    Ok(SchedulerRunResult {
        started_at_ms,
        finished_at_ms,
        success,
        snapshot_id,
        error,
    })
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
}
