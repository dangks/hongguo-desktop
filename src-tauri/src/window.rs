use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, WebviewWindow};

pub const WINDOW_STATE_EVENT: &str = "window-state-changed";
const MINI_WIDTH: f64 = 380.0;
const MINI_HEIGHT: f64 = 680.0;
const MINI_MIN_WIDTH: f64 = 320.0;
const MINI_MIN_HEIGHT: f64 = 540.0;
const NORMAL_MIN_WIDTH: f64 = 960.0;
const NORMAL_MIN_HEIGHT: f64 = 660.0;
const DEFAULT_WIDTH: f64 = 1280.0;
const DEFAULT_HEIGHT: f64 = 820.0;

#[derive(Debug, Clone, Copy)]
struct SavedGeometry {
    width: f64,
    height: f64,
    x: f64,
    y: f64,
}

#[derive(Debug, Default)]
struct Inner {
    mini: bool,
    always_on_top_pref: bool,
    saved: Option<SavedGeometry>,
}

#[derive(Debug, Default)]
pub struct WindowState {
    inner: Mutex<Inner>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowSnapshot {
    pub mini: bool,
    pub always_on_top: bool,
    pub maximized: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub name: String,
    pub identifier: String,
}

fn err_str<E: std::fmt::Display>(err: E) -> String {
    format!("窗口操作失败：{err}")
}

fn lock_inner(state: &WindowState) -> std::sync::MutexGuard<'_, Inner> {
    state
        .inner
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn main_window(app: &AppHandle) -> Result<WebviewWindow, String> {
    app.get_webview_window("main")
        .ok_or_else(|| "主窗口不存在".to_string())
}

fn snapshot(window: &WebviewWindow, inner: &Inner) -> WindowSnapshot {
    WindowSnapshot {
        mini: inner.mini,
        always_on_top: window
            .is_always_on_top()
            .unwrap_or(inner.always_on_top_pref),
        maximized: window.is_maximized().unwrap_or(false),
    }
}

fn emit_snapshot(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let state = app.state::<WindowState>();
    let snap = {
        let inner = lock_inner(&state);
        snapshot(&window, &inner)
    };
    let _ = app.emit(WINDOW_STATE_EVENT, snap);
}

fn logical_geometry(window: &WebviewWindow) -> Option<SavedGeometry> {
    let scale = window.scale_factor().ok()?;
    let size = window.outer_size().ok()?;
    let position = window.outer_position().ok()?;
    Some(SavedGeometry {
        width: f64::from(size.width) / scale,
        height: f64::from(size.height) / scale,
        x: f64::from(position.x) / scale,
        y: f64::from(position.y) / scale,
    })
}

fn mini_position(window: &WebviewWindow) -> Option<(f64, f64)> {
    let monitor = window.current_monitor().ok().flatten()?;
    let scale = monitor.scale_factor();
    let size = monitor.size();
    let position = monitor.position();
    let monitor_width = f64::from(size.width) / scale;
    let monitor_height = f64::from(size.height) / scale;
    let monitor_x = f64::from(position.x) / scale;
    let monitor_y = f64::from(position.y) / scale;
    let margin = 24.0;
    let taskbar_allowance = 48.0;
    Some((
        monitor_x + monitor_width - MINI_WIDTH - margin,
        monitor_y + monitor_height - MINI_HEIGHT - margin - taskbar_allowance,
    ))
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn hide_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

pub fn toggle_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let visible = window.is_visible().unwrap_or(false);
        let minimized = window.is_minimized().unwrap_or(false);
        if visible && !minimized {
            let _ = window.hide();
        } else {
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }
}

pub fn set_mini(app: &AppHandle, window: &WebviewWindow, mini: bool) -> Result<(), String> {
    let state = app.state::<WindowState>();
    let mut inner = lock_inner(&state);
    if inner.mini == mini {
        return Ok(());
    }

    if mini {
        let was_maximized = window.is_maximized().unwrap_or(false);
        if was_maximized {
            let _ = window.unmaximize();
        }
        inner.saved = if was_maximized {
            None
        } else {
            logical_geometry(window)
        };
        window
            .set_min_size(Some(LogicalSize::new(MINI_MIN_WIDTH, MINI_MIN_HEIGHT)))
            .map_err(err_str)?;
        window
            .set_size(LogicalSize::new(MINI_WIDTH, MINI_HEIGHT))
            .map_err(err_str)?;
        if let Some((x, y)) = mini_position(window) {
            window
                .set_position(LogicalPosition::new(x, y))
                .map_err(err_str)?;
        }
        inner.mini = true;
        window.set_always_on_top(true).map_err(err_str)?;
    } else {
        inner.mini = false;
        window
            .set_always_on_top(inner.always_on_top_pref)
            .map_err(err_str)?;
        window
            .set_min_size(Some(LogicalSize::new(NORMAL_MIN_WIDTH, NORMAL_MIN_HEIGHT)))
            .map_err(err_str)?;
        match inner.saved.take() {
            Some(geometry) => {
                window
                    .set_size(LogicalSize::new(geometry.width, geometry.height))
                    .map_err(err_str)?;
                window
                    .set_position(LogicalPosition::new(geometry.x, geometry.y))
                    .map_err(err_str)?;
            }
            None => {
                window
                    .set_size(LogicalSize::new(DEFAULT_WIDTH, DEFAULT_HEIGHT))
                    .map_err(err_str)?;
                window.center().map_err(err_str)?;
            }
        }
    }

    drop(inner);
    emit_snapshot(app);
    Ok(())
}

pub fn toggle_mini(app: &AppHandle) -> Result<(), String> {
    let current = {
        let state = app.state::<WindowState>();
        let inner = lock_inner(&state);
        inner.mini
    };
    let window = main_window(app)?;
    set_mini(app, &window, !current)
}

#[tauri::command]
pub fn window_state(window: WebviewWindow, state: State<'_, WindowState>) -> WindowSnapshot {
    let inner = lock_inner(&state);
    snapshot(&window, &inner)
}

#[tauri::command]
pub fn window_minimize(window: WebviewWindow) -> Result<(), String> {
    window.minimize().map_err(err_str)
}

#[tauri::command]
pub fn window_toggle_maximize(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    if window.is_maximized().unwrap_or(false) {
        window.unmaximize().map_err(err_str)?;
    } else {
        window.maximize().map_err(err_str)?;
    }
    emit_snapshot(&app);
    Ok(())
}

#[tauri::command]
pub fn window_hide(window: WebviewWindow) -> Result<(), String> {
    window.hide().map_err(err_str)
}

#[tauri::command]
pub fn window_close(window: WebviewWindow) -> Result<(), String> {
    window.hide().map_err(err_str)
}

#[tauri::command]
pub fn window_show(app: AppHandle) -> Result<(), String> {
    show_main_window(&app);
    Ok(())
}

#[tauri::command]
pub fn window_set_always_on_top(
    app: AppHandle,
    window: WebviewWindow,
    enabled: bool,
) -> Result<(), String> {
    let state = app.state::<WindowState>();
    let mut inner = lock_inner(&state);
    inner.always_on_top_pref = enabled;
    let actual = enabled || inner.mini;
    window.set_always_on_top(actual).map_err(err_str)?;
    drop(inner);
    emit_snapshot(&app);
    Ok(())
}

#[tauri::command]
pub fn window_set_mini(app: AppHandle, window: WebviewWindow, mini: bool) -> Result<(), String> {
    set_mini(&app, &window, mini)
}

#[tauri::command]
pub fn app_quit(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub fn app_info(app: AppHandle) -> AppInfo {
    let package = app.package_info();
    AppInfo {
        version: package.version.to_string(),
        name: package.name.clone(),
        identifier: app.config().identifier.clone(),
    }
}
