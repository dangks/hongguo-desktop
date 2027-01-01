#![recursion_limit = "256"]

mod account;
mod commands;
mod cover;
mod hongguo;
mod instance;
mod media;
mod shortcuts;
mod store;
mod tray;
mod window;

pub fn run() {
    let context = tauri::generate_context!();
    instance::replace_old_instance(&context.config().identifier);
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            window::show_main_window(app);
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_opener::init())
        .manage(window::WindowState::default())
        .invoke_handler(tauri::generate_handler![
            window::window_state,
            window::window_minimize,
            window::window_toggle_maximize,
            window::window_hide,
            window::window_close,
            window::window_show,
            window::window_set_always_on_top,
            window::window_set_mini,
            window::app_quit,
            window::app_info,
            commands::hg_search,
            commands::hg_detail,
            commands::hg_play,
            commands::hg_qualities,
            commands::hg_series_seasons,
            commands::hg_series_recommendations,
            commands::hg_danmaku,
            commands::hg_reviews,
            commands::hg_reviews_replies,
            commands::hg_review_add,
            commands::hg_reply_add,
            commands::hg_comment_like,
            commands::hg_home,
            commands::hg_home_filters,
            commands::hg_rankings,
            commands::hg_prepare_stream,
            commands::hg_prefetch_stream,
            commands::hg_favorites_list,
            commands::hg_favorite_save,
            commands::hg_favorite_remove,
            commands::hg_favorite_folders_list,
            commands::hg_favorite_folder_create,
            commands::hg_favorite_folder_rename,
            commands::hg_favorite_folder_remove,
            commands::hg_favorite_move,
            commands::hg_history_list,
            commands::hg_history_save,
            commands::hg_history_remove,
            commands::hg_history_clear,
            commands::hg_watched_list,
            commands::hg_watched_mark,
            commands::hg_watch_later_list,
            commands::hg_watch_later_save,
            commands::hg_watch_later_remove,
            commands::hg_watch_later_clear,
            commands::hg_search_history_list,
            commands::hg_search_history_add,
            commands::hg_search_history_remove,
            commands::hg_search_history_clear,
            commands::account_status,
            commands::account_qr_start,
            commands::account_qr_poll,
            commands::account_qr_cancel,
            commands::account_sync,
            commands::account_sync_history,
            commands::account_cloud_library,
            commands::account_logout,
        ])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(|app| {
            use tauri::Manager;
            let handle = app.handle().clone();
            let data_dir = app.path().app_data_dir()?;
            let state = commands::AppState::new(&data_dir)
                .map_err(|e| std::io::Error::other(format!("初始化数据层失败: {}", e)))?;
            app.manage(state);
            tray::build_tray(&handle)?;
            shortcuts::register(&handle);
            window::show_main_window(&handle);
            Ok(())
        })
        .run(context)
        .expect("启动红果短剧桌面端失败");
}
