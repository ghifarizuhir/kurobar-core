use crate::widgets::WidgetsConfig;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{Emitter, Manager};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StoredConfig {
    pub theme: Option<String>,
    pub autostart: Option<bool>,
    pub minimize_fullscreen: Option<bool>,
    pub ai_quota_alerts: Option<bool>,
    pub openrouter_api_key: Option<String>,
    #[serde(default)]
    pub widgets: Option<WidgetsConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettingsView {
    pub theme: String,
    pub autostart: bool,
    pub minimize_fullscreen: bool,
    pub ai_quota_alerts: bool,
    pub has_openrouter_key: bool,
    pub openrouter_key_masked: Option<String>,
}

pub struct ConfigState {
    pub config_dir: PathBuf,
}

pub fn mask_secret(secret: &str) -> String {
    let trimmed = secret.trim();
    if trimmed.len() <= 8 {
        return "••••••••".to_string();
    }
    let prefix = &trimmed[..4];
    let suffix = &trimmed[trimmed.len() - 4..];
    format!("{prefix}••••{suffix}")
}

pub fn load_stored_config(config_dir: &Path) -> StoredConfig {
    let path = config_dir.join("config.json");
    let Ok(raw) = fs::read_to_string(path) else {
        return StoredConfig::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn load_widgets_config(config_dir: &Path) -> WidgetsConfig {
    load_stored_config(config_dir).widgets.unwrap_or_default()
}

fn write_stored_config(config_dir: &Path, cfg: &StoredConfig) -> Result<(), String> {
    fs::create_dir_all(config_dir).map_err(|e| e.to_string())?;
    let path = config_dir.join("config.json");
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }

    Ok(())
}

pub fn persist_widgets_config(config_dir: &Path, widgets: &WidgetsConfig) -> Result<(), String> {
    let mut cfg = load_stored_config(config_dir);
    cfg.widgets = Some(widgets.clone());
    write_stored_config(config_dir, &cfg)
}

pub fn to_settings_view(cfg: &StoredConfig) -> AppSettingsView {
    let env_key = std::env::var("OPENROUTER_API_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let active_key = env_key.or_else(|| {
        cfg.openrouter_api_key
            .as_ref()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    });

    AppSettingsView {
        theme: cfg
            .theme
            .clone()
            .filter(|t| t == "classic" || t == "instrument")
            .unwrap_or_else(|| "classic".to_string()),
        autostart: cfg.autostart.unwrap_or(false),
        minimize_fullscreen: cfg.minimize_fullscreen.unwrap_or(false),
        ai_quota_alerts: cfg.ai_quota_alerts.unwrap_or(true),
        has_openrouter_key: active_key.is_some(),
        openrouter_key_masked: active_key.as_deref().map(mask_secret),
    }
}

pub fn save_stored_config(
    config_dir: &Path,
    theme: String,
    autostart: bool,
    minimize_fullscreen: bool,
    ai_quota_alerts: bool,
    new_api_key: Option<String>,
) -> Result<AppSettingsView, String> {
    fs::create_dir_all(config_dir).map_err(|e| e.to_string())?;
    let mut cfg = load_stored_config(config_dir);
    cfg.theme = Some(if theme == "instrument" {
        "instrument".to_string()
    } else {
        "classic".to_string()
    });
    cfg.autostart = Some(autostart);
    cfg.minimize_fullscreen = Some(minimize_fullscreen);
    cfg.ai_quota_alerts = Some(ai_quota_alerts);

    if let Some(key) = new_api_key {
        let trimmed = key.trim().to_string();
        if !trimmed.is_empty() {
            cfg.openrouter_api_key = Some(trimmed);
        }
    }

    write_stored_config(config_dir, &cfg)?;

    sync_os_autostart(autostart);
    Ok(to_settings_view(&cfg))
}

#[cfg(target_os = "linux")]
fn sync_os_autostart(enabled: bool) {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return;
    };
    let desktop_path = home.join(".config/autostart/notch-mvp.desktop");
    if enabled {
        if let Some(parent) = desktop_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "notch-mvp".to_string());
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=Notch MVP\nExec={exe}\nX-GNOME-Autostart-enabled=true\n"
        );
        let _ = fs::write(desktop_path, entry);
    } else if desktop_path.exists() {
        let _ = fs::remove_file(desktop_path);
    }
}

#[cfg(not(target_os = "linux"))]
fn sync_os_autostart(_enabled: bool) {
    // Windows Run-key registration handled by installer/autostart plugin on Windows
}

#[tauri::command]
pub fn get_settings(state: tauri::State<ConfigState>) -> AppSettingsView {
    let cfg = load_stored_config(&state.config_dir);
    to_settings_view(&cfg)
}

#[tauri::command(rename_all = "snake_case")]
pub fn save_settings(
    app: tauri::AppHandle,
    theme: String,
    autostart: bool,
    minimize_fullscreen: Option<bool>,
    ai_quota_alerts: Option<bool>,
    openrouter_api_key: Option<String>,
) -> Result<AppSettingsView, String> {
    let state = app.state::<ConfigState>();
    let view = save_stored_config(
        &state.config_dir,
        theme,
        autostart,
        minimize_fullscreen.unwrap_or(false),
        ai_quota_alerts.unwrap_or(true),
        openrouter_api_key,
    )?;
    let _ = app.emit("settings-changed", &view);
    Ok(view)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_masks_openrouter_key_without_leaking_secret() {
        let dir = std::env::temp_dir().join(format!("notch-cfg-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        let view = save_stored_config(
            &dir,
            "instrument".to_string(),
            true,
            true,
            false,
            Some("sk-or-v1-secret1234".to_string()),
        )
        .unwrap();

        assert_eq!(view.theme, "instrument");
        assert!(view.autostart);
        assert!(view.minimize_fullscreen);
        assert!(!view.ai_quota_alerts);
        assert!(view.has_openrouter_key);
        let masked = view.openrouter_key_masked.unwrap();
        assert!(!masked.contains("secret"));
        assert!(masked.starts_with("sk-o"));
        assert!(masked.ends_with("1234"));

        let _ = fs::remove_dir_all(&dir);
    }

    fn temp_config_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "notch-cfg-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn widgets_defaults_match_spec() {
        use crate::widgets::{PrayerMethod, WidgetsConfig};

        let cfg = WidgetsConfig::default();
        assert!(!cfg.enabled.prayer);
        assert!(cfg.enabled.weather);
        assert!(!cfg.enabled.hijri);
        assert!(cfg.enabled.ai_usage);
        assert!(!cfg.enabled.world_clock);
        assert!(!cfg.enabled.system);
        assert_eq!(cfg.prayer_method, PrayerMethod::Kemenag);
        assert_eq!(cfg.prayer_lead_minutes, 15);
        assert!(cfg.weather_glances);
        assert!(cfg.quiet_hours.enabled);
        assert_eq!(cfg.quiet_hours.start, "22:00");
        assert_eq!(cfg.quiet_hours.end, "06:00");
        assert!(cfg.location.is_none());
        assert!(cfg.world_clocks.is_empty());
    }

    #[test]
    fn loads_legacy_config_without_widgets() {
        use crate::widgets::WidgetsConfig;

        let dir = temp_config_dir("legacy");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("config.json"), r#"{"theme":"instrument"}"#).unwrap();

        let stored = load_stored_config(&dir);
        assert_eq!(stored.theme.as_deref(), Some("instrument"));
        assert_eq!(load_widgets_config(&dir), WidgetsConfig::default());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn saving_settings_preserves_widgets() {
        use crate::widgets::{WidgetLocation, WidgetsConfig};

        let dir = temp_config_dir("preserve");
        let mut widgets = WidgetsConfig::default();
        widgets.enabled.prayer = true;
        widgets.location = Some(WidgetLocation {
            label: "Jakarta".to_string(),
            latitude: -6.2088,
            longitude: 106.8456,
            timezone: "Asia/Jakarta".to_string(),
        });
        persist_widgets_config(&dir, &widgets).unwrap();

        save_stored_config(&dir, "classic".to_string(), false, false, true, None).unwrap();
        assert_eq!(load_widgets_config(&dir), widgets);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(dir.join("config.json")).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn widgets_roundtrip_preserves_secret_and_theme() {
        use crate::widgets::WidgetsConfig;

        let dir = temp_config_dir("roundtrip");
        save_stored_config(
            &dir,
            "instrument".to_string(),
            false,
            false,
            true,
            Some("sk-or-v1-secret9999".to_string()),
        )
        .unwrap();

        let mut widgets = WidgetsConfig::default();
        widgets.enabled.hijri = true;
        widgets.enabled.world_clock = true;

        persist_widgets_config(&dir, &widgets).unwrap();
        let stored = load_stored_config(&dir);
        assert_eq!(stored.theme.as_deref(), Some("instrument"));
        assert_eq!(stored.openrouter_api_key.as_deref(), Some("sk-or-v1-secret9999"));
        assert_eq!(load_widgets_config(&dir), widgets);

        let _ = fs::remove_dir_all(&dir);
    }
}
