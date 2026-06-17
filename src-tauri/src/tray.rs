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
    _icon: tauri::tray::TrayIcon,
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
    let show = MenuItem::with_id(app, MENU_SHOW, "打开窗口", true, None::<&str>)?;
    let refresh_now = MenuItem::with_id(app, MENU_REFRESH_NOW, "立即采集", true, None::<&str>)?;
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
            &refresh_now,
            &start_scheduler_item,
            &stop_scheduler_item,
            &separator_b,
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
    app.manage(TrayIconState { _icon: icon });
    Ok(())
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
}

fn stop_scheduler(app: &tauri::AppHandle) {
    let state = app.state::<scheduler::SchedulerState>();
    let _ = scheduler::stop(state.inner());
}

fn quit_app(app: &tauri::AppHandle) {
    app.state::<AppExitState>().request_exit();
    app.exit(0);
}
