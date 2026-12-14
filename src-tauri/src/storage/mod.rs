use rusqlite::Connection;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

// Pure storage lives in `kurobar-store` so the Android app can use the same
// schema, migrations, parser, and outbox. This module is only the Tauri
// adapter: shared state, commands, and the reminder scheduler.
pub use kurobar_store::{
    add_note_item_db, add_reminder_db, add_shelf_items_db, clear_shelf_items_db,
    collect_due_reminders_db, delete_note_item_db, dismiss_reminder_db, get_note_db,
    init_connection, list_notes_db, list_reminders_db, list_shelf_items_db, now_unix,
    parse_reminder_input, remove_shelf_item_db, restore_reminder_db, save_note_db,
    shelf_item_by_uuid_db, shelf_stats_db, snooze_reminder_db, update_note_item_db, NewShelfItem,
    NoteData, NoteItem, ParsedReminder, ReminderItem, ShelfItem, ShelfStats,
};

pub struct StorageState {
    pub conn: Arc<Mutex<Connection>>,
}

pub fn spawn_reminder_scheduler(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(5));
        loop {
            interval.tick().await;
            let state = app.state::<StorageState>();
            let due_items = {
                let guard = state.conn.lock();
                match guard {
                    Ok(conn) => collect_due_reminders_db(&conn, now_unix()).unwrap_or_default(),
                    Err(_) => Vec::new(),
                }
            };
            for item in due_items {
                let _ = app.emit("reminder-due", item);
            }
        }
    });
}

#[tauri::command]
pub fn get_note(state: tauri::State<StorageState>) -> Result<NoteData, String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    get_note_db(&conn)
}

#[tauri::command]
pub fn save_note(state: tauri::State<StorageState>, content: String) -> Result<NoteData, String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    save_note_db(&conn, &content, now_unix())
}

#[tauri::command]
pub fn list_notes(state: tauri::State<StorageState>) -> Result<Vec<NoteItem>, String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    list_notes_db(&conn)
}

#[tauri::command]
pub fn add_note_item(
    state: tauri::State<StorageState>,
    content: String,
) -> Result<NoteItem, String> {
    let mut conn = state.conn.lock().map_err(|e| e.to_string())?;
    add_note_item_db(&mut conn, &content, now_unix())
}

#[tauri::command]
pub fn update_note_item(
    state: tauri::State<StorageState>,
    id: i64,
    content: String,
) -> Result<NoteItem, String> {
    let mut conn = state.conn.lock().map_err(|e| e.to_string())?;
    update_note_item_db(&mut conn, id, &content, now_unix())
}

#[tauri::command]
pub fn delete_note_item(state: tauri::State<StorageState>, id: i64) -> Result<(), String> {
    let mut conn = state.conn.lock().map_err(|e| e.to_string())?;
    delete_note_item_db(&mut conn, id, now_unix())
}

#[tauri::command]
pub fn list_reminders(state: tauri::State<StorageState>) -> Result<Vec<ReminderItem>, String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    list_reminders_db(&conn, now_unix())
}

#[tauri::command]
pub fn parse_reminder_preview(input: String) -> Result<ParsedReminder, String> {
    parse_reminder_input(&input, now_unix())
}

#[tauri::command]
pub fn add_reminder(
    state: tauri::State<StorageState>,
    input: String,
) -> Result<ReminderItem, String> {
    let mut conn = state.conn.lock().map_err(|e| e.to_string())?;
    add_reminder_db(&mut conn, &input, now_unix())
}

#[tauri::command]
pub fn snooze_reminder(state: tauri::State<StorageState>, id: i64) -> Result<(), String> {
    let mut conn = state.conn.lock().map_err(|e| e.to_string())?;
    snooze_reminder_db(&mut conn, id, 10, now_unix())
}

#[tauri::command]
pub fn dismiss_reminder(state: tauri::State<StorageState>, id: i64) -> Result<(), String> {
    let mut conn = state.conn.lock().map_err(|e| e.to_string())?;
    dismiss_reminder_db(&mut conn, id, now_unix())
}

#[tauri::command]
pub fn restore_reminder(state: tauri::State<StorageState>, id: i64) -> Result<(), String> {
    let mut conn = state.conn.lock().map_err(|e| e.to_string())?;
    restore_reminder_db(&mut conn, id, now_unix())
}
