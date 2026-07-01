use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};

use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager,
};

use crate::scheduler;

pub(crate) const MAIN_WINDOW_LABEL: &str = "main";
const TRAY_ID: &str = "codex-usage-monitor";

const MENU_STATUS: &str = "status";
const MENU_NEXT_RUN: &str = "next_run";
const MENU_USAGE: &str = "usage";
const MENU_ALERTS: &str = "alerts";
const MENU_SHOW: &str = "show";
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
    refresh_now_item: MenuItem<tauri::Wry>,
    start_scheduler_item: MenuItem<tauri::Wry>,
    stop_scheduler_item: MenuItem<tauri::Wry>,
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
    let window = match app.get_webview_window(MAIN_WINDOW_LABEL) {
        Some(window) => window,
        None => {
            let Some(config) = app
                .config()
                .app
                .windows
                .iter()
                .find(|window| window.label == MAIN_WINDOW_LABEL)
                .cloned()
            else {
                return;
            };

            let Ok(builder) = tauri::WebviewWindowBuilder::from_config(app, &config) else {
                return;
            };
            let Ok(window) = builder.build() else {
                return;
            };
            window
        }
    };

    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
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
