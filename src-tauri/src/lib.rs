pub mod ai_usage;
pub mod config;
pub mod hub;
pub mod platform;
pub mod storage;
pub mod voice;
pub mod window;

use std::sync::{Arc, Mutex};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let app_data = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("notch-mvp"));
            let db_path = app_data.join("notch.db");
            let conn = storage::init_connection(&db_path)
                .expect("failed to initialize SQLite storage");
            app.manage(storage::StorageState {
                conn: Arc::new(Mutex::new(conn)),
            });
            storage::spawn_reminder_scheduler(app.handle().clone());

            app.manage(platform::PlatformState {
                provider: platform::create_provider(),
            });
            platform::spawn_platform_watcher(app.handle().clone());
            ai_usage::spawn_ai_usage_watcher(app.handle().clone(), app_data.clone());
            app.manage(config::ConfigState {
                config_dir: app_data.clone(),
            });
            app.manage(voice::VoiceRuntime::new(app_data));

            if let Some(main_win) = app.get_webview_window("main") {
                let _ = main_win.set_ignore_cursor_events(false);
                let _ = main_win.set_focusable(false);
                let _ = window::position_top_center(&main_win);
                let _ = window::apply_input_region(&main_win, 150.0, 30.0);
            }
            window::spawn_monitor_watcher(app.handle().clone());
            window::spawn_cursor_look_watcher(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            window::set_click_through,
            window::set_notch_bounds,
            window::set_notch_focusable,
            window::perf_log,
            storage::get_note,
            storage::save_note,
            storage::list_notes,
            storage::add_note_item,
            storage::update_note_item,
            storage::delete_note_item,
            storage::list_reminders,
            storage::parse_reminder_preview,
            storage::add_reminder,
            storage::snooze_reminder,
            storage::dismiss_reminder,
            platform::get_os_snapshot,
            platform::media_action,
            platform::set_volume,
            platform::toggle_mute,
            ai_usage::get_ai_usage,
            voice::voice_start_listening,
            voice::voice_stop_barge_in,
            voice::voice_stop_and_send,
            voice::voice_submit_prompt,
            config::get_settings,
            config::save_settings,
            hub::open_hub,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
