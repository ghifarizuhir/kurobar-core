pub mod ai_usage;
pub mod capture;
pub mod config;
pub mod crash;
pub mod hub;
pub mod platform;
pub mod shelf;
pub mod shortcuts;
pub mod storage;
pub mod sync;
pub mod voice;
pub mod widgets;
pub mod window;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager};

/// Resolve the writable app-data directory.
///
/// `KUROBAR_DATA_DIR` is a development/testing override so two desktop
/// instances can run against separate SQLite databases on the same machine.
fn resolve_data_dir(app: &tauri::AppHandle) -> PathBuf {
    if let Some(dir) = std::env::var_os("KUROBAR_DATA_DIR") {
        return PathBuf::from(dir);
    }
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("notch-mvp"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_data = resolve_data_dir(app.handle());
            let _ = std::fs::create_dir_all(&app_data);
            crash::install(&app_data);
            sync::secure::install(&app_data);
            let db_path = app_data.join("notch.db");
            let conn =
                storage::init_connection(&db_path).expect("failed to initialize SQLite storage");
            app.manage(storage::StorageState {
                conn: Arc::new(Mutex::new(conn)),
            });
            storage::spawn_reminder_scheduler(app.handle().clone());

            app.manage(shelf::ShelfState::new(app_data.clone()));
            app.manage(capture::CaptureState::new(app_data.clone()));
            if let Err(err) = shelf::ensure_dirs(&app_data) {
                eprintln!("[PERF][SHELF] ensure dirs failed: {err}");
            }
            let _ = app
                .asset_protocol_scope()
                .allow_directory(shelf::shelf_dir(&app_data), true);
            let _ = app
                .asset_protocol_scope()
                .allow_directory(shelf::thumbs_dir(&app_data), true);
            let _ = app
                .asset_protocol_scope()
                .allow_directory(shelf::capture_dir(&app_data), true);
            {
                let storage = app.state::<storage::StorageState>();
                let shelf = app.state::<shelf::ShelfState>();
                if let Ok(mut conn) = storage.conn.lock() {
                    if let Err(err) = shelf::reconcile(&mut conn, &shelf) {
                        eprintln!("[PERF][SHELF] reconcile failed: {err}");
                    }
                };
            }

            app.manage(sync::SyncState::new(app_data.clone()));
            sync::spawn_sync_loop(app.handle().clone());
            sync::presence::spawn_presence_loop(app.handle().clone());

            app.manage(platform::PlatformState::new(platform::create_provider()));
            platform::spawn_platform_watcher(app.handle().clone());
            ai_usage::spawn_ai_usage_watcher(app.handle().clone(), app_data.clone());
            app.manage(config::ConfigState {
                config_dir: app_data.clone(),
            });
            app.manage(widgets::WidgetState::new(app_data.clone()));
            widgets::spawn_widget_engine(app.handle().clone());
            app.manage(voice::VoiceRuntime::new(app_data));

            if let Some(main_win) = app.get_webview_window("main") {
                let _ = main_win.set_ignore_cursor_events(false);
                let _ = main_win.set_focusable(false);
                let _ = window::position_top_center(&main_win);
                let _ = window::apply_input_region(&main_win, 150.0, 30.0);
            }
            window::spawn_monitor_watcher(app.handle().clone());
            window::spawn_cursor_look_watcher(app.handle().clone());

            #[cfg(desktop)]
            {
                use tauri_plugin_global_shortcut::{
                    Code, GlobalShortcutExt, Modifiers, ShortcutState,
                };

                app.handle().plugin(
                    tauri_plugin_global_shortcut::Builder::new()
                        .with_handler(|app, shortcut, event| {
                            if event.state != ShortcutState::Pressed {
                                return;
                            }
                            if app.get_webview_window("capture-overlay").is_some() {
                                return;
                            }
                            if let Some(state) = app.try_state::<capture::CaptureState>() {
                                if state.is_starting() {
                                    return;
                                }
                            }
                            if shortcut.matches(
                                Modifiers::CONTROL | Modifiers::ALT,
                                Code::KeyS,
                            ) {
                                let _ = app.emit("capture-hotkey", ());
                                return;
                            }
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.set_focusable(true);
                                let _ = window.show();
                                let _ = window.set_focus();
                                let _ = window.as_ref().set_focus();
                            }
                            let _ = app.emit("notch-hotkey", ());
                        })
                        .build(),
                )?;

                let notch_ok = match app.global_shortcut().register("ctrl+alt+space") {
                    Ok(()) => true,
                    Err(err) => {
                        eprintln!("[PERF][HOTKEY] register failed: {err}");
                        false
                    }
                };
                let screenshot_ok = match app.global_shortcut().register("ctrl+alt+s") {
                    Ok(()) => true,
                    Err(err) => {
                        eprintln!("[PERF][HOTKEY] register failed: {err}");
                        false
                    }
                };
                app.manage(shortcuts::ShortcutState::new(notch_ok, screenshot_ok));
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            window::set_click_through,
            window::set_notch_bounds,
            window::set_notch_focusable,
            window::release_notch_focus,
            window::perf_log,
            crash::crash_reports,
            crash::crash_clear,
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
            storage::restore_reminder,
            shortcuts::shortcut_status,
            shelf::shelf_list,
            shelf::shelf_stats,
            shelf::shelf_save_capture,
            shelf::shelf_discard_capture,
            shelf::shelf_validate_drop,
            shelf::shelf_add_files,
            shelf::shelf_export_item,
            shelf::shelf_remove_item,
            shelf::shelf_clear,
            capture::capture_start,
            capture::capture_overlay_info,
            capture::overlay_ready,
            capture::capture_finish,
            capture::capture_cancel,
            sync::sync_status,
            sync::sync_pair_start,
            sync::sync_pair_status,
            sync::sync_pair_approve,
            sync::sync_join_start,
            sync::sync_now,
            sync::sync_devices,
            sync::sync_revoke_device,
            platform::get_os_snapshot,
            platform::media_action,
            platform::set_volume,
            platform::toggle_mute,
            ai_usage::get_ai_usage,
            voice::voice_start_listening,
            voice::voice_cancel,
            voice::voice_stop_barge_in,
            voice::voice_stop_and_send,
            voice::voice_submit_prompt,
            config::get_settings,
            config::save_settings,
            widgets::get_widgets_config,
            widgets::save_widgets_config,
            widgets::get_widgets_snapshot,
            widgets::pomodoro_action,
            widgets::widgets_ready,
            widgets::search_location,
            hub::open_hub,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
