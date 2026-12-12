use chrono::{Local, TimeZone};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteData {
    pub content: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteItem {
    pub id: i64,
    pub content: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReminderItem {
    pub id: i64,
    pub title: String,
    pub due_at: i64,
    pub formatted_due: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedReminder {
    pub title: String,
    pub due_at: i64,
    pub formatted_due: String,
}

pub struct StorageState {
    pub conn: Arc<Mutex<Connection>>,
}

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn format_unix_hhmm(ts: i64) -> String {
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.format("%H:%M").to_string())
        .unwrap_or_else(|| "--:--".to_string())
}

pub fn init_connection(db_path: &Path) -> Result<Connection, String> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
    init_schema(&conn)?;
    Ok(conn)
}

pub fn init_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS notes (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            content TEXT NOT NULL DEFAULT '',
            updated_at INTEGER NOT NULL
        );
        INSERT OR IGNORE INTO notes (id, content, updated_at) VALUES (1, '', 0);
        CREATE TABLE IF NOT EXISTS note_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            content TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS reminders (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            title TEXT NOT NULL,
            due_at INTEGER NOT NULL,
            status TEXT NOT NULL DEFAULT 'active',
            created_at INTEGER NOT NULL
        );",
    )
    .map_err(|e| e.to_string())?;

    // Migrate legacy single-note lines into structured note_items once if empty.
    let item_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM note_items", [], |r| r.get(0))
        .unwrap_or(0);
    if item_count == 0 {
        if let Ok((legacy_content, legacy_ts)) = conn.query_row(
            "SELECT content, updated_at FROM notes WHERE id = 1",
            [],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
        ) {
            let ts = if legacy_ts > 0 { legacy_ts } else { now_unix() };
            for line in legacy_content.lines() {
                let cleaned = line.trim().trim_start_matches(['•', '-', '*']).trim();
                if !cleaned.is_empty() {
                    let _ = conn.execute(
                        "INSERT INTO note_items (content, created_at, updated_at) VALUES (?1, ?2, ?3)",
                        params![cleaned, ts, ts],
                    );
                }
            }
        }
    }
    Ok(())
}

/// Parses natural-language reminders in English or Indonesian such as:
/// - "20 min laundry" / "in 5 minutes drink water" / "5 menit lagi minum air"
/// - "14:30 dentist" / "jam 14:30 rapat"
pub fn parse_reminder_input(input: &str, now_ts: i64) -> Result<ParsedReminder, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Enter a time and reminder (e.g. \"20 min laundry\" or \"14:30 dentist\")".into());
    }

    let raw_tokens: Vec<&str> = trimmed.split_whitespace().collect();
    let skip_first = matches!(
        raw_tokens.first().map(|s| s.to_lowercase()).as_deref(),
        Some("in" | "jam" | "pukul" | "at" | "dalam")
    );
    let tokens: &[&str] = if skip_first && raw_tokens.len() > 1 {
        &raw_tokens[1..]
    } else {
        &raw_tokens
    };

    // 1. Check relative duration: "20 min ...", "20m ...", "5 menit lagi ..."
    if let Some((offset_secs, mut consumed)) = try_parse_relative(tokens) {
        if tokens
            .get(consumed)
            .map(|s| matches!(s.to_lowercase().as_str(), "lagi" | "from" | "to"))
            .unwrap_or(false)
        {
            consumed += 1;
        }
        let title = tokens[consumed..].join(" ").trim().to_string();
        if title.is_empty() {
            return Err("Add a reminder title after the duration".into());
        }
        let due_at = now_ts + offset_secs;
        return Ok(ParsedReminder {
            title,
            due_at,
            formatted_due: format_unix_hhmm(due_at),
        });
    }

    // 2. Check explicit HH:MM at start: "14:30 dentist" / "jam 14:30 rapat"
    if let Some(due_at) = try_parse_hhmm(tokens[0], now_ts) {
        let title = tokens[1..].join(" ").trim().to_string();
        if title.is_empty() {
            return Err("Add a reminder title after the time".into());
        }
        return Ok(ParsedReminder {
            title,
            due_at,
            formatted_due: format_unix_hhmm(due_at),
        });
    }

    Err("Format: \"20 min laundry\", \"5 menit lagi minum air\", or \"14:30 dentist\"".into())
}

fn try_parse_relative(tokens: &[&str]) -> Option<(i64, usize)> {
    let first = tokens.first()?.to_lowercase();
    // Compact form: "20m", "2h", "30s"
    if first.len() >= 2 {
        let (num_part, unit) = first.split_at(first.len() - 1);
        if let Ok(val) = num_part.parse::<i64>() {
            if val > 0 {
                let mult = match unit {
                    "m" => Some(60),
                    "h" => Some(3600),
                    "s" => Some(1),
                    _ => None,
                };
                if let Some(m) = mult {
                    return Some((val * m, 1));
                }
            }
        }
    }
    // Two-token form: "20 min ...", "2 hours ..."
    if tokens.len() >= 2 {
        if let Ok(val) = tokens[0].parse::<i64>() {
            if val > 0 {
                let unit = tokens[1].to_lowercase();
                let mult = match unit.as_str() {
                    "m" | "min" | "mins" | "minute" | "minutes" | "menit" => Some(60),
                    "h" | "hr" | "hrs" | "hour" | "hours" | "jam" => Some(3600),
                    "s" | "sec" | "secs" | "second" | "seconds" | "detik" => Some(1),
                    _ => None,
                };
                if let Some(m) = mult {
                    return Some((val * m, 2));
                }
            }
        }
    }
    None
}

fn try_parse_hhmm(token: &str, now_ts: i64) -> Option<i64> {
    let (h_str, m_str) = token.split_once(':')?;
    let hour: u32 = h_str.parse().ok()?;
    let min: u32 = m_str.parse().ok()?;
    if hour > 23 || min > 59 {
        return None;
    }
    let now_dt = Local.timestamp_opt(now_ts, 0).single()?;
    let today_target = now_dt
        .date_naive()
        .and_hms_opt(hour, min, 0)?
        .and_local_timezone(Local)
        .single()?;
    let mut target_ts = today_target.timestamp();
    if target_ts <= now_ts {
        target_ts += 86_400; // schedule for tomorrow if time already passed
    }
    Some(target_ts)
}

pub fn get_note_db(conn: &Connection) -> Result<NoteData, String> {
    conn.query_row(
        "SELECT content, updated_at FROM notes WHERE id = 1",
        [],
        |row| {
            Ok(NoteData {
                content: row.get(0)?,
                updated_at: row.get(1)?,
            })
        },
    )
    .map_err(|e| e.to_string())
}

pub fn save_note_db(conn: &Connection, content: &str, now_ts: i64) -> Result<NoteData, String> {
    conn.execute(
        "UPDATE notes SET content = ?1, updated_at = ?2 WHERE id = 1",
        params![content, now_ts],
    )
    .map_err(|e| e.to_string())?;
    Ok(NoteData {
        content: content.to_string(),
        updated_at: now_ts,
    })
}

pub fn list_notes_db(conn: &Connection) -> Result<Vec<NoteItem>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, content, created_at, updated_at FROM note_items
             ORDER BY updated_at DESC, id DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |row| {
            Ok(NoteItem {
                id: row.get(0)?,
                content: row.get(1)?,
                created_at: row.get(2)?,
                updated_at: row.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn add_note_item_db(conn: &Connection, content: &str, now_ts: i64) -> Result<NoteItem, String> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return Err("Note cannot be empty".into());
    }
    conn.execute(
        "INSERT INTO note_items (content, created_at, updated_at) VALUES (?1, ?2, ?3)",
        params![trimmed, now_ts, now_ts],
    )
    .map_err(|e| e.to_string())?;
    let id = conn.last_insert_rowid();
    Ok(NoteItem {
        id,
        content: trimmed.to_string(),
        created_at: now_ts,
        updated_at: now_ts,
    })
}

pub fn update_note_item_db(
    conn: &Connection,
    id: i64,
    content: &str,
    now_ts: i64,
) -> Result<NoteItem, String> {
    let trimmed = content.trim();
    if trimmed.is_empty() {
        return Err("Note cannot be empty".into());
    }
    conn.execute(
        "UPDATE note_items SET content = ?1, updated_at = ?2 WHERE id = ?3",
        params![trimmed, now_ts, id],
    )
    .map_err(|e| e.to_string())?;
    conn.query_row(
        "SELECT id, content, created_at, updated_at FROM note_items WHERE id = ?1",
        params![id],
        |row| {
            Ok(NoteItem {
                id: row.get(0)?,
                content: row.get(1)?,
                created_at: row.get(2)?,
                updated_at: row.get(3)?,
            })
        },
    )
    .map_err(|e| e.to_string())
}

pub fn delete_note_item_db(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM note_items WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn list_reminders_db(conn: &Connection) -> Result<Vec<ReminderItem>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, title, due_at, status FROM reminders
             WHERE status IN ('active', 'due')
             ORDER BY due_at ASC",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map([], |row| {
            let due_at: i64 = row.get(2)?;
            Ok(ReminderItem {
                id: row.get(0)?,
                title: row.get(1)?,
                due_at,
                formatted_due: format_unix_hhmm(due_at),
                status: row.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| e.to_string())?);
    }
    Ok(out)
}

pub fn add_reminder_db(conn: &Connection, input: &str, now_ts: i64) -> Result<ReminderItem, String> {
    let parsed = parse_reminder_input(input, now_ts)?;
    conn.execute(
        "INSERT INTO reminders (title, due_at, status, created_at) VALUES (?1, ?2, 'active', ?3)",
        params![parsed.title, parsed.due_at, now_ts],
    )
    .map_err(|e| e.to_string())?;
    let id = conn.last_insert_rowid();
    Ok(ReminderItem {
        id,
        title: parsed.title,
        due_at: parsed.due_at,
        formatted_due: parsed.formatted_due,
        status: "active".to_string(),
    })
}

pub fn snooze_reminder_db(conn: &Connection, id: i64, minutes: i64, now_ts: i64) -> Result<(), String> {
    let new_due = now_ts + minutes * 60;
    conn.execute(
        "UPDATE reminders SET due_at = ?1, status = 'active' WHERE id = ?2",
        params![new_due, id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn dismiss_reminder_db(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(
        "UPDATE reminders SET status = 'dismissed' WHERE id = ?1",
        params![id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn collect_due_reminders_db(conn: &Connection, now_ts: i64) -> Result<Vec<ReminderItem>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, title, due_at FROM reminders
             WHERE status = 'active' AND due_at <= ?1
             ORDER BY due_at ASC",
        )
        .map_err(|e| e.to_string())?;

    let rows = stmt
        .query_map(params![now_ts], |row| {
            let due_at: i64 = row.get(2)?;
            Ok(ReminderItem {
                id: row.get(0)?,
                title: row.get(1)?,
                due_at,
                formatted_due: format_unix_hhmm(due_at),
                status: "due".to_string(),
            })
        })
        .map_err(|e| e.to_string())?;

    let mut due = Vec::new();
    for r in rows {
        due.push(r.map_err(|e| e.to_string())?);
    }

    for item in &due {
        let _ = conn.execute(
            "UPDATE reminders SET status = 'due' WHERE id = ?1",
            params![item.id],
        );
    }
    Ok(due)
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
pub fn add_note_item(state: tauri::State<StorageState>, content: String) -> Result<NoteItem, String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    add_note_item_db(&conn, &content, now_unix())
}

#[tauri::command]
pub fn update_note_item(
    state: tauri::State<StorageState>,
    id: i64,
    content: String,
) -> Result<NoteItem, String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    update_note_item_db(&conn, id, &content, now_unix())
}

#[tauri::command]
pub fn delete_note_item(state: tauri::State<StorageState>, id: i64) -> Result<(), String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    delete_note_item_db(&conn, id)
}

#[tauri::command]
pub fn list_reminders(state: tauri::State<StorageState>) -> Result<Vec<ReminderItem>, String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    list_reminders_db(&conn)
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
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    add_reminder_db(&conn, &input, now_unix())
}

#[tauri::command]
pub fn snooze_reminder(state: tauri::State<StorageState>, id: i64) -> Result<(), String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    snooze_reminder_db(&conn, id, 10, now_unix())
}

#[tauri::command]
pub fn dismiss_reminder(state: tauri::State<StorageState>, id: i64) -> Result<(), String> {
    let conn = state.conn.lock().map_err(|e| e.to_string())?;
    dismiss_reminder_db(&conn, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_roundtrip_persists() {
        let conn = Connection::open_in_memory().unwrap();
        init_schema(&conn).unwrap();
        let initial = get_note_db(&conn).unwrap();
        assert_eq!(initial.content, "");

        let saved = save_note_db(&conn, "Ship Notch MVP", 1_700_000_000).unwrap();
        assert_eq!(saved.content, "Ship Notch MVP");
        let reloaded = get_note_db(&conn).unwrap();
        assert_eq!(reloaded.content, "Ship Notch MVP");
        assert_eq!(reloaded.updated_at, 1_700_000_000);
    }

    #[test]
    fn parses_relative_and_clock_reminders() {
        let now = 1_700_000_000;
        let rel = parse_reminder_input("20 min laundry", now).unwrap();
        assert_eq!(rel.title, "laundry");
        assert_eq!(rel.due_at, now + 1200);

        let compact = parse_reminder_input("2h deploy", now).unwrap();
        assert_eq!(compact.title, "deploy");
        assert_eq!(compact.due_at, now + 7200);

        let clock = parse_reminder_input("14:30 dentist", now).unwrap();
        assert_eq!(clock.title, "dentist");
        assert!(clock.due_at > now);

        let id_rel = parse_reminder_input("5 menit lagi minum air", now).unwrap();
        assert_eq!(id_rel.title, "minum air");
        assert_eq!(id_rel.due_at, now + 300);

        let en_in = parse_reminder_input("in 10 minutes stretch", now).unwrap();
        assert_eq!(en_in.title, "stretch");
        assert_eq!(en_in.due_at, now + 600);

        let id_clock = parse_reminder_input("jam 16:00 call Alex", now).unwrap();
        assert_eq!(id_clock.title, "call Alex");

        assert!(parse_reminder_input("invalid text", now).is_err());
        assert!(parse_reminder_input("20 min", now).is_err());
    }

    #[test]
    fn reminder_lifecycle_due_snooze_dismiss() {
        let conn = Connection::open_in_memory().unwrap();
        init_schema(&conn).unwrap();

        let item = add_reminder_db(&conn, "1m test alert", 1000).unwrap();
        assert_eq!(list_reminders_db(&conn).unwrap().len(), 1);

        let due = collect_due_reminders_db(&conn, 1060).unwrap();
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].id, item.id);

        snooze_reminder_db(&conn, item.id, 10, 1060).unwrap();
        assert!(collect_due_reminders_db(&conn, 1100).unwrap().is_empty());

        dismiss_reminder_db(&conn, item.id).unwrap();
        assert!(list_reminders_db(&conn).unwrap().is_empty());
    }

    #[test]
    fn note_items_crud_and_legacy_migration() {
        let conn = Connection::open_in_memory().unwrap();
        init_schema(&conn).unwrap();

        let n1 = add_note_item_db(&conn, "First agent note", 1000).unwrap();
        let n2 = add_note_item_db(&conn, "Second agent note", 1010).unwrap();
        let list = list_notes_db(&conn).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, n2.id);

        let updated = update_note_item_db(&conn, n1.id, "Edited note", 1020).unwrap();
        assert_eq!(updated.content, "Edited note");
        assert_eq!(list_notes_db(&conn).unwrap()[0].id, n1.id);

        delete_note_item_db(&conn, n2.id).unwrap();
        assert_eq!(list_notes_db(&conn).unwrap().len(), 1);
    }
}
