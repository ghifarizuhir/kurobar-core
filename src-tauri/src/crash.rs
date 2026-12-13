//! Local, opt-in crash reports.
//!
//! A panic writes a small JSON file to `<app-data>/crashes`. Reports contain
//! only the panic message, location, thread, app version, and platform; notes,
//! keys, and relay payloads are never read here. The user can copy or clear
//! them from the Hub Settings page.

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_REPORTS: usize = 20;
const MAX_AGE_SECS: u64 = 30 * 24 * 60 * 60;
const MAX_BODY_BYTES: usize = 16 * 1024;

static CRASH_DIR: OnceLock<PathBuf> = OnceLock::new();

#[derive(Debug, Clone, Serialize)]
pub struct CrashReport {
    pub file: String,
    pub created_at: i64,
    pub body: String,
}

pub fn install(config_dir: &Path) {
    let dir = config_dir.join("crashes");
    let _ = fs::create_dir_all(&dir);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    }
    let _ = CRASH_DIR.set(dir);
    prune_reports();

    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = if let Some(message) = info.payload().downcast_ref::<&str>() {
            (*message).to_string()
        } else if let Some(message) = info.payload().downcast_ref::<String>() {
            message.clone()
        } else {
            "non-string panic payload".to_string()
        };
        let location = info
            .location()
            .map(|location| {
                format!(
                    "{}:{}:{}",
                    location.file(),
                    location.line(),
                    location.column()
                )
            })
            .unwrap_or_else(|| "unknown".to_string());
        let body = serde_json::json!({
            "kind": "panic",
            "created_at": now(),
            "version": env!("CARGO_PKG_VERSION"),
            "platform": std::env::consts::OS,
            "thread": std::thread::current().name().unwrap_or("unnamed"),
            "message": truncate(&payload, 2000),
            "location": location,
        })
        .to_string();
        write_report("panic", &body);
        previous(info);
    }));
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn truncate(value: &str, max: usize) -> String {
    if value.len() <= max {
        return value.to_string();
    }
    let mut end = max;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &value[..end])
}

fn write_report(kind: &str, body: &str) {
    let Some(dir) = CRASH_DIR.get() else {
        return;
    };
    write_to(dir, kind, body);
}

fn write_to(dir: &Path, kind: &str, body: &str) {
    let name = format!("{kind}-{}-{}.json", now(), std::process::id());
    let path = dir.join(name);
    let _ = fs::write(&path, body);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    prune_in(dir);
}

fn prune_reports() {
    if let Some(dir) = CRASH_DIR.get() {
        prune_in(dir);
    }
}

fn prune_in(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let cutoff = now().saturating_sub(MAX_AGE_SECS as i64);
    let mut files: Vec<(i64, PathBuf)> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let path = entry.path();
            let meta = entry.metadata().ok()?;
            if !meta.is_file() {
                return None;
            }
            let modified = meta
                .modified()
                .ok()
                .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
                .map(|value| value.as_secs() as i64)
                .unwrap_or(0);
            Some((modified, path))
        })
        .collect();
    files.sort_by_key(|(modified, _)| *modified);
    let keep_from = files.len().saturating_sub(MAX_REPORTS);
    for (index, (modified, path)) in files.into_iter().enumerate() {
        if index < keep_from || modified < cutoff {
            let _ = fs::remove_file(path);
        }
    }
}

fn read_reports(dir: &Path) -> Vec<CrashReport> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut reports: Vec<CrashReport> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let path = entry.path();
            let meta = entry.metadata().ok()?;
            if !meta.is_file() {
                return None;
            }
            let created_at = meta
                .modified()
                .ok()
                .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
                .map(|value| value.as_secs() as i64)
                .unwrap_or(0);
            let mut body = fs::read_to_string(&path).ok()?;
            if body.len() > MAX_BODY_BYTES {
                body = truncate(&body, MAX_BODY_BYTES);
            }
            Some(CrashReport {
                file: path.file_name()?.to_string_lossy().to_string(),
                created_at,
                body,
            })
        })
        .collect();
    reports.sort_by_key(|report| std::cmp::Reverse(report.created_at));
    reports.truncate(MAX_REPORTS);
    reports
}

#[tauri::command]
pub fn crash_reports() -> Vec<CrashReport> {
    CRASH_DIR
        .get()
        .map(|dir| read_reports(dir))
        .unwrap_or_default()
}

#[tauri::command]
pub fn crash_clear() -> Result<(), String> {
    let Some(dir) = CRASH_DIR.get() else {
        return Ok(());
    };
    let entries = fs::read_dir(dir).map_err(|error| error.to_string())?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            let _ = fs::remove_file(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_reports_round_trip_and_prune() {
        let dir = std::env::temp_dir().join(format!("kurobar-crashes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        write_to(&dir, "panic", "{\"message\":\"boom\"}");
        let reports = read_reports(&dir);
        assert_eq!(reports.len(), 1);
        assert!(reports[0].body.contains("boom"));
        assert!(reports[0].file.starts_with("panic-"));
        for index in 0..(MAX_REPORTS + 5) {
            write_to(&dir, "panic", &format!("{{\"n\":{index}}}"));
        }
        assert!(read_reports(&dir).len() <= MAX_REPORTS);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn truncates_long_panic_messages_on_char_boundaries() {
        let text = "é".repeat(10);
        let cut = truncate(&text, 5);
        assert!(cut.ends_with('…'));
        assert!(cut.len() <= 8);
    }
}
