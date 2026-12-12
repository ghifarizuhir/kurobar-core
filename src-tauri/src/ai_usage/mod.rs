use crate::voice::load_openrouter_key;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AiToolQuota {
    pub id: String,
    pub name: String,
    pub short_mark: String,
    pub used_percent: u8,
    pub reset_label: String,
    pub working: bool,
    pub level: String,
}

pub fn classify_level(used_percent: u8) -> &'static str {
    if used_percent >= 70 {
        "critical"
    } else if used_percent >= 50 {
        "watch"
    } else {
        "ample"
    }
}

#[derive(Debug, Deserialize)]
struct RawUsageEntry {
    id: Option<String>,
    name: String,
    short_mark: Option<String>,
    used_percent: u8,
    reset_label: Option<String>,
    working: Option<bool>,
}

pub fn parse_quota_json(raw: &str) -> Vec<AiToolQuota> {
    let Ok(entries) = serde_json::from_str::<Vec<RawUsageEntry>>(raw) else {
        return Vec::new();
    };
    entries
        .into_iter()
        .map(|e| {
            let pct = e.used_percent.min(100);
            let mark = e
                .short_mark
                .unwrap_or_else(|| e.name.chars().next().unwrap_or('A').to_string());
            AiToolQuota {
                id: e.id.unwrap_or_else(|| e.name.to_lowercase().replace(' ', "-")),
                name: e.name,
                short_mark: mark,
                used_percent: pct,
                reset_label: e.reset_label.unwrap_or_else(|| "Local override".into()),
                working: e.working.unwrap_or(false),
                level: classify_level(pct).to_string(),
            }
        })
        .collect()
}

pub fn parse_openrouter_key_response(raw: &str) -> Option<AiToolQuota> {
    let val: serde_json::Value = serde_json::from_str(raw).ok()?;
    let data = val.get("data").unwrap_or(&val);
    let usage = data.get("usage").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let limit = data.get("limit").and_then(|v| v.as_f64());

    let (used_percent, reset_label) = match limit {
        Some(lim) if lim > 0.0 => {
            let pct = ((usage / lim) * 100.0).round().clamp(0.0, 100.0) as u8;
            (pct, format!("${usage:.2} / ${lim:.2} used"))
        }
        _ => (0, format!("${usage:.4} spent (pay-as-you-go)")),
    };

    Some(AiToolQuota {
        id: "openrouter".to_string(),
        name: "OpenRouter".to_string(),
        short_mark: "OR".to_string(),
        used_percent,
        reset_label,
        working: false,
        level: classify_level(used_percent).to_string(),
    })
}

async fn fetch_openrouter_quota(api_key: &str) -> Option<AiToolQuota> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .ok()?;
    let resp = client
        .get("https://openrouter.ai/api/v1/key")
        .header("Authorization", format!("Bearer {api_key}"))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body = resp.text().await.ok()?;
    parse_openrouter_key_response(&body)
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

fn is_process_running(pattern: &str) -> bool {
    #[cfg(target_os = "linux")]
    {
        Command::new("pgrep")
            .args(["-f", pattern])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pattern;
        false
    }
}

fn count_recent_entries(dir: &Path, max_age_secs: u64) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let now = SystemTime::now();
    entries
        .flatten()
        .filter(|e| {
            e.metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| now.duration_since(t).ok())
                .map(|d| d.as_secs() <= max_age_secs)
                .unwrap_or(false)
        })
        .count()
}

pub fn discover_local_ai_usage(app_data_dir: Option<&Path>) -> Vec<AiToolQuota> {
    if let Some(dir) = app_data_dir {
        let override_file = dir.join("ai-usage.json");
        if let Ok(raw) = fs::read_to_string(&override_file) {
            let parsed = parse_quota_json(&raw);
            if !parsed.is_empty() {
                return parsed;
            }
        }
    }

    let mut tools = Vec::new();
    let Some(home) = home_dir() else {
        return tools;
    };

    // Claude Code local stats / sessions (only show if active or used in last 24h)
    let claude_dir = home.join(".claude");
    if claude_dir.exists() {
        let recent = count_recent_entries(&claude_dir.join("projects"), 86_400);
        let working = is_process_running("^claude$|/claude ");
        if recent > 0 || working {
            let activity_pct = ((recent * 5).min(45)) as u8;
            tools.push(AiToolQuota {
                id: "claude".to_string(),
                name: "Claude Code".to_string(),
                short_mark: "C".to_string(),
                used_percent: activity_pct,
                reset_label: format!("{recent} projects active (24h)"),
                working,
                level: classify_level(activity_pct).to_string(),
            });
        }
    }

    // Codex CLI local sessions (only show if active or used in last 24h)
    let codex_dir = home.join(".codex");
    if codex_dir.exists() {
        let recent = count_recent_entries(&codex_dir.join("sessions"), 86_400);
        let working = is_process_running("^codex$|/codex ");
        if recent > 0 || working {
            let activity_pct = ((recent * 5).min(45)) as u8;
            tools.push(AiToolQuota {
                id: "codex".to_string(),
                name: "Codex CLI".to_string(),
                short_mark: "X".to_string(),
                used_percent: activity_pct,
                reset_label: format!("{recent} sessions today"),
                working,
                level: classify_level(activity_pct).to_string(),
            });
        }
    }

    // Gemini / Antigravity local sessions (only show if active or used in last 24h)
    let gemini_dir = home.join(".gemini");
    if gemini_dir.exists() {
        let agy_brain = gemini_dir.join("antigravity-cli").join("brain");
        let recent = count_recent_entries(&agy_brain, 86_400);
        let working = is_process_running("antigravity|gemini");
        if recent > 0 || working {
            let activity_pct = ((recent * 5).min(45)) as u8;
            tools.push(AiToolQuota {
                id: "gemini".to_string(),
                name: "Gemini / AGY".to_string(),
                short_mark: "G".to_string(),
                used_percent: activity_pct,
                reset_label: format!("{recent} conversations (24h)"),
                working,
                level: classify_level(activity_pct).to_string(),
            });
        }
    }

    tools
}

pub async fn collect_all_ai_usage(app_data_dir: Option<&Path>) -> Vec<AiToolQuota> {
    let dir_owned = app_data_dir.map(Path::to_path_buf);
    let mut items = tokio::task::spawn_blocking(move || {
        discover_local_ai_usage(dir_owned.as_deref())
    })
    .await
    .unwrap_or_default();

    if let Some(dir) = app_data_dir {
        if let Some(key) = load_openrouter_key(dir) {
            if let Some(or_quota) = fetch_openrouter_quota(&key).await {
                items.insert(0, or_quota);
            }
        }
    }
    items
}

pub fn spawn_ai_usage_watcher(app: AppHandle, app_data_dir: PathBuf) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(15));
        loop {
            interval.tick().await;
            let list = collect_all_ai_usage(Some(&app_data_dir)).await;
            let _ = app.emit("ai-usage-updated", &list);
        }
    });
}

#[tauri::command]
pub async fn get_ai_usage(app: AppHandle) -> Vec<AiToolQuota> {
    let dir = tauri::Manager::path(&app).app_data_dir().ok();
    collect_all_ai_usage(dir.as_deref()).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_quota_thresholds_correctly() {
        assert_eq!(classify_level(0), "ample");
        assert_eq!(classify_level(49), "ample");
        assert_eq!(classify_level(50), "watch");
        assert_eq!(classify_level(69), "watch");
        assert_eq!(classify_level(70), "critical");
        assert_eq!(classify_level(100), "critical");
    }

    #[test]
    fn parses_quota_json_and_clamps_percent() {
        let raw = r#"[
            {"name":"Claude","used_percent":38,"reset_label":"Resets in 2h","working":true},
            {"name":"Codex","used_percent":85}
        ]"#;
        let items = parse_quota_json(raw);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].level, "ample");
        assert!(items[0].working);
        assert_eq!(items[0].short_mark, "C");
        assert_eq!(items[1].level, "critical");
        assert_eq!(items[1].used_percent, 85);
    }

    #[test]
    fn parses_openrouter_capped_and_uncapped_key_usage() {
        let capped = r#"{"data":{"usage":3.8,"limit":10.0}}"#;
        let item = parse_openrouter_key_response(capped).unwrap();
        assert_eq!(item.name, "OpenRouter");
        assert_eq!(item.used_percent, 38);
        assert_eq!(item.reset_label, "$3.80 / $10.00 used");
        assert_eq!(item.level, "ample");

        let uncapped = r#"{"data":{"usage":1.25,"limit":null}}"#;
        let item2 = parse_openrouter_key_response(uncapped).unwrap();
        assert_eq!(item2.used_percent, 0);
        assert_eq!(item2.reset_label, "$1.2500 spent (pay-as-you-go)");
    }
}
