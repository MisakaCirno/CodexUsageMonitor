use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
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
    refresh_now_item: MenuItem<tauri::Wry>,
    start_scheduler_item: MenuItem<tauri::Wry>,
    stop_scheduler_item: MenuItem<tauri::Wry>,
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
        refresh_now_item,
        start_scheduler_item,
        stop_scheduler_item,
    });
    Ok(())
}

pub fn refresh_status(app: &tauri::AppHandle) {
    let Some(tray_state) = app.try_state::<TrayIconState>() else {
        return;
    };
    let Some(scheduler_state) = app.try_state::<scheduler::SchedulerState>() else {
        return;
    };

    let scheduler_status = scheduler::status(scheduler_state.inner());
    let status_text = scheduler_status_text(&scheduler_status);
    let next_run_text = next_run_text(&scheduler_status);
    let tooltip = tooltip_text(
        &status_text,
        &next_run_text,
        scheduler_status.last_error.as_deref(),
    );

    let _ = tray_state.status_item.set_text(&status_text);
    let _ = tray_state.next_run_item.set_text(&next_run_text);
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

fn scheduler_status_text(status: &scheduler::SchedulerStatus) -> String {
    if status.running {
        return "状态：正在采集".to_string();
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

fn relative_time_text(timestamp_ms: i64) -> String {
    let delta_ms = timestamp_ms - crate::now_ms();
    if delta_ms <= 0 {
        return "即将开始".to_string();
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

fn tooltip_text(status_text: &str, next_run_text: &str, error: Option<&str>) -> String {
    let mut tooltip = format!("Codex Usage Monitor\n{status_text}\n{next_run_text}");
    if let Some(error) = error.filter(|error| !error.is_empty()) {
        tooltip.push('\n');
        tooltip.push_str(&truncate_tooltip_error(error));
    }
    tooltip
}

fn truncate_tooltip_error(error: &str) -> String {
    const MAX_ERROR_CHARS: usize = 96;
    let mut truncated = error.chars().take(MAX_ERROR_CHARS).collect::<String>();
    if error.chars().count() > MAX_ERROR_CHARS {
        truncated.push_str("...");
    }
    format!("错误：{truncated}")
}
