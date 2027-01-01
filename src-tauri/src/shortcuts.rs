use tauri::{AppHandle, Emitter};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::window;

pub const PLAY_PAUSE_EVENT: &str = "shortcut:play-pause";

fn register_shortcut(
    app: &AppHandle,
    shortcut: Shortcut,
    label: &str,
    handler: impl Fn(&AppHandle) + Send + Sync + 'static,
) {
    let result = app
        .global_shortcut()
        .on_shortcut(shortcut, move |app, _, event| {
            if event.state == ShortcutState::Pressed {
                handler(app);
            }
        });
    if let Err(err) = result {
        eprintln!("注册快捷键 {label} 失败：{err}");
    }
}

pub fn register(app: &AppHandle) {
    let toggle_window = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyH);
    register_shortcut(app, toggle_window, "Ctrl+Alt+H", |app| {
        window::toggle_main_window(app);
    });

    let toggle_mini = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyM);
    register_shortcut(app, toggle_mini, "Ctrl+Alt+M", |app| {
        window::show_main_window(app);
        let _ = window::toggle_mini(app);
    });

    let toggle_play = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyP);
    register_shortcut(app, toggle_play, "Ctrl+Alt+P", |app| {
        let _ = app.emit(PLAY_PAUSE_EVENT, ());
    });
}
