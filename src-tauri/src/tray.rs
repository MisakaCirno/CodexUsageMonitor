use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex,
};
use std::{thread, time::Duration};

use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Emitter, LogicalSize, Manager, PhysicalPosition,
};

use crate::{metrics::QuotaWindowEstimate, scheduler, settings, SETTINGS_UPDATED_EVENT};

pub(crate) const MAIN_WINDOW_LABEL: &str = "main";
pub(crate) const MINI_WINDOW_LABEL: &str = "mini";
const TRAY_ID: &str = "codex-usage-monitor";
const WINDOW_GEOMETRY_SAVE_DELAY: Duration = Duration::from_millis(500);
const MINI_POSITION_MIN_VISIBLE_PX: i32 = 24;
const MAIN_POSITION_MIN_VISIBLE_PX: i32 = 80;

const MENU_STATUS: &str = "status";
const MENU_NEXT_RUN: &str = "next_run";
const MENU_USAGE: &str = "usage";
const MENU_ALERTS: &str = "alerts";
const MENU_SHOW: &str = "show";
const MENU_MINI: &str = "mini";
const MENU_REFRESH_NOW: &str = "refresh_now";
const MENU_START_SCHEDULER: &str = "start_scheduler";
const MENU_STOP_SCHEDULER: &str = "stop_scheduler";
const MENU_QUIT: &str = "quit";

#[derive(Clone, Default)]
pub struct AppExitState {
    should_exit: Arc<AtomicBool>,
}

pub struct TrayIconState {
    icon: tauri::tray::TrayIcon,
    status_item: MenuItem<tauri::Wry>,
    next_run_item: MenuItem<tauri::Wry>,
    usage_item: MenuItem<tauri::Wry>,
    alerts_item: MenuItem<tauri::Wry>,
    mini_item: MenuItem<tauri::Wry>,
    refresh_now_item: MenuItem<tauri::Wry>,
    start_scheduler_item: MenuItem<tauri::Wry>,
    stop_scheduler_item: MenuItem<tauri::Wry>,
}

#[derive(Clone, Default)]
pub struct MiniWindowGeometryState {
    generation: Arc<AtomicU64>,
    worker_running: Arc<AtomicBool>,
    pending: Arc<Mutex<MiniWindowGeometryUpdate>>,
}

#[derive(Clone, Default)]
pub struct MainWindowGeometryState {
    generation: Arc<AtomicU64>,
    worker_running: Arc<AtomicBool>,
    pending: Arc<Mutex<MainWindowGeometryUpdate>>,
}

#[derive(Clone, Default)]
struct MiniWindowGeometryUpdate {
    position: Option<PhysicalPosition<i32>>,
    size: Option<(u32, u32)>,
}

#[derive(Clone, Default)]
struct MainWindowGeometryUpdate {
    position: Option<PhysicalPosition<i32>>,
    size: Option<(u32, u32)>,
    maximized: Option<bool>,
}

#[derive(Clone, Default)]
pub struct TrayUsageState {
    inner: Arc<Mutex<Option<UsageSummary>>>,
}

#[derive(Debug, Clone)]
pub struct UsageSummary {
    pub queried_at_ms: i64,
    pub success: bool,
    pub primary_remaining_percent: Option<f64>,
    pub secondary_remaining_percent: Option<f64>,
    pub alert_count: usize,
    pub confidence: String,
    pub windows: Vec<QuotaWindowEstimate>,
    pub error: Option<String>,
}

impl AppExitState {
    pub fn request_exit(&self) {
        self.should_exit.store(true, Ordering::SeqCst);
    }

    pub fn should_exit(&self) -> bool {
        self.should_exit.load(Ordering::SeqCst)
    }
}

pub fn setup(app: &mut tauri::App) -> tauri::Result<()> {
    let status_item = MenuItem::with_id(app, MENU_STATUS, "状态：等待采集", false, None::<&str>)?;
    let next_run_item =
        MenuItem::with_id(app, MENU_NEXT_RUN, "下次采集：未启用", false, None::<&str>)?;
    let usage_item = MenuItem::with_id(app, MENU_USAGE, "额度：暂无数据", false, None::<&str>)?;
    let alerts_item = MenuItem::with_id(app, MENU_ALERTS, "提醒：暂无数据", false, None::<&str>)?;
    let show = MenuItem::with_id(app, MENU_SHOW, "打开窗口", true, None::<&str>)?;
    let mini_item = MenuItem::with_id(app, MENU_MINI, "显示迷你窗", true, None::<&str>)?;
    let refresh_now_item =
        MenuItem::with_id(app, MENU_REFRESH_NOW, "立即采集", true, None::<&str>)?;
    let start_scheduler_item = MenuItem::with_id(
        app,
        MENU_START_SCHEDULER,
        "启动自动采集",
        true,
        None::<&str>,
    )?;
    let stop_scheduler_item =
        MenuItem::with_id(app, MENU_STOP_SCHEDULER, "停止自动采集", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "退出", true, None::<&str>)?;
    let separator_a = PredefinedMenuItem::separator(app)?;
    let separator_b = PredefinedMenuItem::separator(app)?;

    let menu = Menu::with_items(
        app,
        &[
            &show,
            &mini_item,
            &separator_a,
            &status_item,
            &next_run_item,
            &usage_item,
            &alerts_item,
            &separator_b,
            &refresh_now_item,
            &start_scheduler_item,
            &stop_scheduler_item,
            &quit,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Codex Usage Monitor")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_SHOW => show_main_window(app),
            MENU_MINI => toggle_mini_window(app),
            MENU_REFRESH_NOW => run_scheduler_now(app),
            MENU_START_SCHEDULER => start_scheduler(app),
            MENU_STOP_SCHEDULER => stop_scheduler(app),
            MENU_QUIT => quit_app(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
            | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => show_main_window(tray.app_handle()),
            _ => {}
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    let icon = builder.build(app)?;
    app.manage(TrayIconState {
        icon,
        status_item,
        next_run_item,
        usage_item,
        alerts_item,
        mini_item,
        refresh_now_item,
        start_scheduler_item,
        stop_scheduler_item,
    });
    Ok(())
}

pub fn record_usage_summary(app: &tauri::AppHandle, summary: UsageSummary) {
    let Some(usage_state) = app.try_state::<TrayUsageState>() else {
        return;
    };

    let mut usage = usage_state.inner.lock().expect("tray usage state poisoned");
    *usage = Some(summary);
}

pub fn usage_summary(app: &tauri::AppHandle) -> Option<UsageSummary> {
    app.try_state::<TrayUsageState>()
        .and_then(|state| state.inner.lock().ok().and_then(|usage| usage.clone()))
}

pub fn refresh_status(app: &tauri::AppHandle) {
    let Some(tray_state) = app.try_state::<TrayIconState>() else {
        return;
    };
    let Some(scheduler_state) = app.try_state::<scheduler::SchedulerState>() else {
        return;
    };

    let scheduler_status = scheduler::status(scheduler_state.inner());
    let usage_summary = app
        .try_state::<TrayUsageState>()
        .and_then(|state| state.inner.lock().ok().and_then(|usage| usage.clone()));
    let status_text = scheduler_status_text(&scheduler_status);
    let next_run_text = next_run_text(&scheduler_status);
    let usage_text = usage_text(usage_summary.as_ref());
    let alerts_text = alerts_text(usage_summary.as_ref());
    let tooltip = tooltip_text(
        &status_text,
        &next_run_text,
        &usage_text,
        &alerts_text,
        error_text(
            scheduler_status.last_error.as_deref(),
            usage_summary
                .as_ref()
                .and_then(|summary| summary.error.as_deref()),
        ),
    );

    let _ = tray_state.status_item.set_text(&status_text);
    let _ = tray_state.next_run_item.set_text(&next_run_text);
    let _ = tray_state.usage_item.set_text(&usage_text);
    let _ = tray_state.alerts_item.set_text(&alerts_text);
    let mini_visible = app
        .get_webview_window(MINI_WINDOW_LABEL)
        .and_then(|window| window.is_visible().ok())
        .unwrap_or(false);
    let _ = tray_state.mini_item.set_text(if mini_visible {
        "隐藏迷你窗"
    } else {
        "显示迷你窗"
    });
    let _ = tray_state
        .refresh_now_item
        .set_enabled(!scheduler_status.running);
    let _ = tray_state
        .start_scheduler_item
        .set_enabled(!scheduler_status.enabled && !scheduler_status.running);
    let _ = tray_state
        .stop_scheduler_item
        .set_enabled(scheduler_status.enabled);
    let _ = tray_state.icon.set_tooltip(Some(tooltip));
}

pub fn handle_window_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    if window.label() == MINI_WINDOW_LABEL {
        match event {
            tauri::WindowEvent::Moved(position) => {
                schedule_mini_window_geometry_save(window, Some(*position), None);
            }
            tauri::WindowEvent::Resized(size) => {
                let scale_factor = window.scale_factor().unwrap_or(1.0).max(f64::EPSILON);
                let width = (f64::from(size.width) / scale_factor).round().max(1.0) as u32;
                let height = (f64::from(size.height) / scale_factor).round().max(1.0) as u32;
                schedule_mini_window_geometry_save(window, None, Some((width, height)));
            }
            tauri::WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                let _ = hide_mini_window(window.app_handle());
            }
            _ => {}
        }
        return;
    }

    if window.label() == MAIN_WINDOW_LABEL {
        match event {
            tauri::WindowEvent::Moved(position) => {
                if !window.is_maximized().unwrap_or(false) {
                    schedule_main_window_geometry_save(window, Some(*position), None, Some(false));
                }
            }
            tauri::WindowEvent::Resized(size) => {
                let maximized = window.is_maximized().unwrap_or(false);
                if maximized {
                    schedule_main_window_geometry_save(window, None, None, Some(true));
                } else {
                    let scale_factor = window.scale_factor().unwrap_or(1.0).max(f64::EPSILON);
                    let width = (f64::from(size.width) / scale_factor).round().max(1.0) as u32;
                    let height = (f64::from(size.height) / scale_factor).round().max(1.0) as u32;
                    schedule_main_window_geometry_save(
                        window,
                        None,
                        Some((width, height)),
                        Some(false),
                    );
                }
            }
            _ => {}
        }
    }

    let tauri::WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };

    if window.label() != MAIN_WINDOW_LABEL {
        return;
    }

    if debug_close_exits_process() {
        if let Some(state) = window.try_state::<AppExitState>() {
            state.request_exit();
        }
        return;
    }

    if window
        .try_state::<AppExitState>()
        .is_some_and(|state| state.should_exit())
    {
        return;
    }

    api.prevent_close();
    let _ = window.hide();
}

pub fn restore_main_window_geometry(app: &tauri::AppHandle, app_settings: &settings::AppSettings) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return;
    };
    if let (Some(width), Some(height)) = (
        app_settings.main_window.width,
        app_settings.main_window.height,
    ) {
        let _ = window.set_size(LogicalSize::new(f64::from(width), f64::from(height)));
    }

    if let (Some(position_x), Some(position_y)) = (
        app_settings.main_window.position_x,
        app_settings.main_window.position_y,
    ) {
        restore_window_position(
            &window,
            PhysicalPosition::new(position_x, position_y),
            MAIN_POSITION_MIN_VISIBLE_PX,
        );
    }

    if app_settings.main_window.maximized {
        let _ = window.maximize();
    }
}

pub fn restore_mini_window_geometry(app: &tauri::AppHandle, app_settings: &settings::AppSettings) {
    let Some(window) = app.get_webview_window(MINI_WINDOW_LABEL) else {
        return;
    };
    if let (Some(width), Some(height)) = (
        app_settings.mini_window.width,
        app_settings.mini_window.height,
    ) {
        let _ = window.set_size(LogicalSize::new(f64::from(width), f64::from(height)));
    }

    let (Some(position_x), Some(position_y)) = (
        app_settings.mini_window.position_x,
        app_settings.mini_window.position_y,
    ) else {
        return;
    };
    restore_window_position(
        &window,
        PhysicalPosition::new(position_x, position_y),
        MINI_POSITION_MIN_VISIBLE_PX,
    );
}

pub fn center_mini_window(app: &tauri::AppHandle) -> Result<PhysicalPosition<i32>, String> {
    let window = get_or_create_window(app, MINI_WINDOW_LABEL)
        .ok_or_else(|| "Mini window configuration is unavailable.".to_string())?;
    window
        .center()
        .map_err(|error| format!("Failed to center mini window: {error}"))?;
    window
        .outer_position()
        .map_err(|error| format!("Failed to read mini window position: {error}"))
}

fn schedule_mini_window_geometry_save(
    window: &tauri::Window,
    position: Option<PhysicalPosition<i32>>,
    size: Option<(u32, u32)>,
) {
    let Some(state) = window.try_state::<MiniWindowGeometryState>() else {
        return;
    };
    if let Ok(mut pending) = state.pending.lock() {
        if let Some(position) = position {
            pending.position = Some(position);
        }
        if let Some(size) = size {
            pending.size = Some(size);
        }
    }
    state.generation.fetch_add(1, Ordering::SeqCst);
    if state.worker_running.swap(true, Ordering::SeqCst) {
        return;
    }

    let app = window.app_handle().clone();
    let state = state.inner().clone();
    thread::spawn(move || persist_mini_window_geometry_after_idle(app, state));
}

fn persist_mini_window_geometry_after_idle(app: tauri::AppHandle, state: MiniWindowGeometryState) {
    let mut observed_generation = state.generation.load(Ordering::SeqCst);
    loop {
        thread::sleep(WINDOW_GEOMETRY_SAVE_DELAY);
        let current_generation = state.generation.load(Ordering::SeqCst);
        if current_generation != observed_generation {
            observed_generation = current_generation;
            continue;
        }

        let update = state
            .pending
            .lock()
            .map(|mut pending| std::mem::take(&mut *pending))
            .unwrap_or_default();
        if update.position.is_some() || update.size.is_some() {
            let position = update.position.map(|position| (position.x, position.y));
            if let Ok(app_settings) =
                settings::save_mini_window_geometry(&app, position, update.size)
            {
                let _ = app.emit(SETTINGS_UPDATED_EVENT, app_settings);
            }
        }

        state.worker_running.store(false, Ordering::SeqCst);
        if state.generation.load(Ordering::SeqCst) != observed_generation
            && state
                .worker_running
                .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
        {
            observed_generation = state.generation.load(Ordering::SeqCst);
            continue;
        }
        return;
    }
}

fn schedule_main_window_geometry_save(
    window: &tauri::Window,
    position: Option<PhysicalPosition<i32>>,
    size: Option<(u32, u32)>,
    maximized: Option<bool>,
) {
    let Some(state) = window.try_state::<MainWindowGeometryState>() else {
        return;
    };
    if let Ok(mut pending) = state.pending.lock() {
        if let Some(position) = position {
            pending.position = Some(position);
        }
        if let Some(size) = size {
            pending.size = Some(size);
        }
        if let Some(maximized) = maximized {
            pending.maximized = Some(maximized);
        }
    }
    state.generation.fetch_add(1, Ordering::SeqCst);
    if state.worker_running.swap(true, Ordering::SeqCst) {
        return;
    }

    let app = window.app_handle().clone();
    let state = state.inner().clone();
    thread::spawn(move || persist_main_window_geometry_after_idle(app, state));
}

fn persist_main_window_geometry_after_idle(app: tauri::AppHandle, state: MainWindowGeometryState) {
    let mut observed_generation = state.generation.load(Ordering::SeqCst);
    loop {
        thread::sleep(WINDOW_GEOMETRY_SAVE_DELAY);
        let current_generation = state.generation.load(Ordering::SeqCst);
        if current_generation != observed_generation {
            observed_generation = current_generation;
            continue;
        }

        let update = state
            .pending
            .lock()
            .map(|mut pending| std::mem::take(&mut *pending))
            .unwrap_or_default();
        if update.position.is_some() || update.size.is_some() || update.maximized.is_some() {
            let position = update.position.map(|position| (position.x, position.y));
            let _ =
                settings::save_main_window_geometry(&app, position, update.size, update.maximized);
        }

        state.worker_running.store(false, Ordering::SeqCst);
        if state.generation.load(Ordering::SeqCst) != observed_generation
            && state
                .worker_running
                .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
        {
            observed_generation = state.generation.load(Ordering::SeqCst);
            continue;
        }
        return;
    }
}

fn restore_window_position(
    window: &tauri::WebviewWindow,
    position: PhysicalPosition<i32>,
    min_visible_px: i32,
) {
    let size = match window.outer_size() {
        Ok(size) => size,
        Err(_) => return,
    };
    let monitors = match window.available_monitors() {
        Ok(monitors) => monitors,
        Err(_) => return,
    };

    if window_position_is_visible(position, size, &monitors, min_visible_px) {
        let _ = window.set_position(position);
    } else {
        let _ = window.center();
    }
}

fn window_position_is_visible(
    position: PhysicalPosition<i32>,
    size: tauri::PhysicalSize<u32>,
    monitors: &[tauri::Monitor],
    min_visible_px: i32,
) -> bool {
    let right = position.x.saturating_add(size.width as i32);
    let bottom = position.y.saturating_add(size.height as i32);

    monitors.iter().any(|monitor| {
        let area = monitor.work_area();
        let area_right = area.position.x.saturating_add(area.size.width as i32);
        let area_bottom = area.position.y.saturating_add(area.size.height as i32);
        let visible_width = right.min(area_right) - position.x.max(area.position.x);
        let visible_height = bottom.min(area_bottom) - position.y.max(area.position.y);
        visible_width >= min_visible_px && visible_height >= min_visible_px
    })
}

pub fn handle_run_event(app: &tauri::AppHandle, event: &tauri::RunEvent) {
    let tauri::RunEvent::ExitRequested { api, .. } = event else {
        return;
    };

    if app
        .try_state::<AppExitState>()
        .is_some_and(|state| state.should_exit())
    {
        return;
    }

    api.prevent_exit();
}

pub fn show_main_window(app: &tauri::AppHandle) {
    let app_handle = app.clone();
    let window_app = app_handle.clone();
    let _ = app_handle.run_on_main_thread(move || {
        show_or_create_main_window(&window_app);
    });
}

fn show_or_create_main_window(app: &tauri::AppHandle) {
    let Some(window) = get_or_create_window(app, MAIN_WINDOW_LABEL) else {
        return;
    };

    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

pub fn show_mini_window(app: &tauri::AppHandle) -> Result<(), String> {
    set_mini_window_visible(app, true, true, true)
}

pub fn hide_mini_window(app: &tauri::AppHandle) -> Result<(), String> {
    set_mini_window_visible(app, false, true, false)
}

pub fn apply_mini_window_visibility(app: &tauri::AppHandle, visible: bool) {
    let _ = set_mini_window_visible(app, visible, false, false);
}

fn toggle_mini_window(app: &tauri::AppHandle) {
    let visible = app
        .get_webview_window(MINI_WINDOW_LABEL)
        .and_then(|window| window.is_visible().ok())
        .unwrap_or(false);
    let _ = set_mini_window_visible(app, !visible, true, true);
}

fn set_mini_window_visible(
    app: &tauri::AppHandle,
    visible: bool,
    persist: bool,
    focus: bool,
) -> Result<(), String> {
    let window = get_or_create_window(app, MINI_WINDOW_LABEL)
        .ok_or_else(|| "Mini window configuration is unavailable.".to_string())?;
    if visible {
        window
            .show()
            .map_err(|error| format!("Failed to show mini window: {error}"))?;
        let _ = window.unminimize();
        if focus {
            let _ = window.set_focus();
        }
    } else {
        window
            .hide()
            .map_err(|error| format!("Failed to hide mini window: {error}"))?;
    }
    if persist {
        let app_settings = settings::save_mini_window_enabled(app, visible)?;
        let _ = app.emit(SETTINGS_UPDATED_EVENT, app_settings);
    }
    refresh_status(app);
    Ok(())
}

fn get_or_create_window(app: &tauri::AppHandle, label: &str) -> Option<tauri::WebviewWindow> {
    if let Some(window) = app.get_webview_window(label) {
        return Some(window);
    }

    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|window| window.label == label)
        .cloned()?;
    tauri::WebviewWindowBuilder::from_config(app, &config)
        .ok()?
        .build()
        .ok()
}

fn run_scheduler_now(app: &tauri::AppHandle) {
    let app = app.clone();
    let state = app.state::<scheduler::SchedulerState>().inner().clone();
    tauri::async_runtime::spawn(async move {
        let _ = scheduler::run_now(app, state).await;
    });
}

fn start_scheduler(app: &tauri::AppHandle) {
    let state = app.state::<scheduler::SchedulerState>().inner().clone();
    let _ = scheduler::start(app.clone(), state);
    refresh_status(app);
}

fn stop_scheduler(app: &tauri::AppHandle) {
    let state = app.state::<scheduler::SchedulerState>();
    let _ = scheduler::stop(state.inner());
    refresh_status(app);
}

fn quit_app(app: &tauri::AppHandle) {
    app.state::<AppExitState>().request_exit();
    app.exit(0);
}

fn debug_close_exits_process() -> bool {
    cfg!(debug_assertions)
}

fn scheduler_status_text(status: &scheduler::SchedulerStatus) -> String {
    if status.running {
        return "状态：正在采集".to_string();
    }

    if status.consecutive_failure_count > 1 {
        return format!("状态：连续失败 {} 次", status.consecutive_failure_count);
    }

    match status.last_success {
        Some(true) => "状态：上次采集成功".to_string(),
        Some(false) => "状态：上次采集失败".to_string(),
        None if status.enabled => "状态：自动采集已启用".to_string(),
        None => "状态：等待采集".to_string(),
    }
}

fn next_run_text(status: &scheduler::SchedulerStatus) -> String {
    if !status.enabled {
        return "下次采集：未启用".to_string();
    }

    match status.next_run_at_ms {
        Some(next_run_at_ms) => format!("下次采集：{}", relative_time_text(next_run_at_ms)),
        None => "下次采集：未计划".to_string(),
    }
}

fn usage_text(summary: Option<&UsageSummary>) -> String {
    let Some(summary) = summary else {
        return "额度：暂无数据".to_string();
    };

    format!(
        "额度：5h {} · 周 {}",
        percent_text(summary.primary_remaining_percent),
        percent_text(summary.secondary_remaining_percent)
    )
}

fn alerts_text(summary: Option<&UsageSummary>) -> String {
    let Some(summary) = summary else {
        return "提醒：暂无数据".to_string();
    };

    let alert_text = if summary.alert_count == 0 {
        "无".to_string()
    } else {
        format!("{} 条", summary.alert_count)
    };

    format!(
        "提醒：{alert_text} · {} · {} · {}",
        if summary.success { "ok" } else { "failed" },
        summary.confidence,
        sample_age_text(summary.queried_at_ms)
    )
}

fn percent_text(value: Option<f64>) -> String {
    match value {
        Some(value) => format!("{:.1}%", value.clamp(0.0, 100.0)),
        None => "-".to_string(),
    }
}

fn relative_time_text(timestamp_ms: i64) -> String {
    let delta_ms = timestamp_ms - crate::now_ms();
    if delta_ms.abs() < 60_000 {
        return "即将开始".to_string();
    }

    if delta_ms < 0 {
        let elapsed_minutes = ((-delta_ms) + 59_999) / 60_000;
        if elapsed_minutes < 60 {
            return format!("{elapsed_minutes} 分钟前");
        }

        let hours = elapsed_minutes / 60;
        let minutes = elapsed_minutes % 60;
        if minutes == 0 {
            return format!("{hours} 小时前");
        }
        return format!("{hours} 小时 {minutes} 分钟前");
    }

    let total_minutes = (delta_ms + 59_999) / 60_000;
    if total_minutes < 60 {
        return format!("{total_minutes} 分钟后");
    }

    let hours = total_minutes / 60;
    let minutes = total_minutes % 60;
    if minutes == 0 {
        format!("{hours} 小时后")
    } else {
        format!("{hours} 小时 {minutes} 分钟后")
    }
}

fn sample_age_text(timestamp_ms: i64) -> String {
    let delta_ms = crate::now_ms() - timestamp_ms;
    if delta_ms < 60_000 {
        return "刚刚".to_string();
    }

    let elapsed_minutes = (delta_ms + 59_999) / 60_000;
    if elapsed_minutes < 60 {
        return format!("{elapsed_minutes} 分钟前");
    }

    let hours = elapsed_minutes / 60;
    let minutes = elapsed_minutes % 60;
    if minutes == 0 {
        format!("{hours} 小时前")
    } else {
        format!("{hours} 小时 {minutes} 分钟前")
    }
}

fn tooltip_text(
    status_text: &str,
    next_run_text: &str,
    usage_text: &str,
    alerts_text: &str,
    error: Option<&str>,
) -> String {
    let mut tooltip =
        format!("Codex Usage Monitor\n{status_text}\n{next_run_text}\n{usage_text}\n{alerts_text}");
    if let Some(error) = error.filter(|error| !error.is_empty()) {
        tooltip.push('\n');
        tooltip.push_str(&truncate_tooltip_error(error));
    }
    tooltip
}

fn error_text<'a>(
    scheduler_error: Option<&'a str>,
    usage_error: Option<&'a str>,
) -> Option<&'a str> {
    scheduler_error.or(usage_error)
}

fn truncate_tooltip_error(error: &str) -> String {
    const MAX_ERROR_CHARS: usize = 96;
    let mut truncated = error.chars().take(MAX_ERROR_CHARS).collect::<String>();
    if error.chars().count() > MAX_ERROR_CHARS {
        truncated.push_str("...");
    }
    format!("错误：{truncated}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_text_formats_remaining_windows() {
        let summary = UsageSummary {
            queried_at_ms: crate::now_ms(),
            success: true,
            primary_remaining_percent: Some(75.25),
            secondary_remaining_percent: None,
            alert_count: 0,
            confidence: "medium".to_string(),
            windows: Vec::new(),
            error: None,
        };

        assert_eq!(usage_text(Some(&summary)), "额度：5h 75.2% · 周 -");
    }

    #[test]
    fn alerts_text_includes_alert_count_and_confidence() {
        let summary = UsageSummary {
            queried_at_ms: crate::now_ms(),
            success: false,
            primary_remaining_percent: None,
            secondary_remaining_percent: None,
            alert_count: 2,
            confidence: "low".to_string(),
            windows: Vec::new(),
            error: Some("network".to_string()),
        };

        let text = alerts_text(Some(&summary));

        assert!(text.contains("提醒：2 条"));
        assert!(text.contains("low"));
    }

    #[test]
    fn debug_build_closes_window_to_exit_process() {
        assert_eq!(debug_close_exits_process(), cfg!(debug_assertions));
    }
}
