pub mod clock;
pub mod glance;
pub mod hijri;
pub mod prayer;
pub mod system;
pub mod weather;

use glance::GlanceState;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{Emitter, Manager};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum WidgetId {
    Prayer,
    Weather,
    Hijri,
    AiUsage,
    WorldClock,
    System,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum PrayerMethod {
    #[default]
    Kemenag,
    Mwl,
    Isna,
    UmmAlQura,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct EnabledWidgets {
    pub prayer: bool,
    pub weather: bool,
    pub hijri: bool,
    pub ai_usage: bool,
    pub world_clock: bool,
    pub system: bool,
}

impl Default for EnabledWidgets {
    fn default() -> Self {
        Self {
            prayer: false,
            weather: true,
            hijri: false,
            ai_usage: true,
            world_clock: false,
            system: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct QuietHours {
    pub enabled: bool,
    pub start: String,
    pub end: String,
}

impl Default for QuietHours {
    fn default() -> Self {
        Self {
            enabled: true,
            start: "22:00".to_string(),
            end: "06:00".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WidgetLocation {
    pub label: String,
    pub latitude: f64,
    pub longitude: f64,
    pub timezone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LocationResult {
    pub label: String,
    pub latitude: f64,
    pub longitude: f64,
    pub timezone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorldClockEntry {
    pub label: String,
    pub timezone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorldClockView {
    pub label: String,
    pub time: String,
    pub day_offset: i8,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WeatherBucket {
    Clear,
    PartlyCloudy,
    Cloudy,
    Fog,
    Drizzle,
    Rain,
    Snow,
    Thunderstorm,
}

impl WeatherBucket {
    pub fn slug(&self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::PartlyCloudy => "partly_cloudy",
            Self::Cloudy => "cloudy",
            Self::Fog => "fog",
            Self::Drizzle => "drizzle",
            Self::Rain => "rain",
            Self::Snow => "snow",
            Self::Thunderstorm => "thunderstorm",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Clear => "Clear",
            Self::PartlyCloudy => "Partly cloudy",
            Self::Cloudy => "Cloudy",
            Self::Fog => "Fog",
            Self::Drizzle => "Drizzle",
            Self::Rain => "Rain",
            Self::Snow => "Snow",
            Self::Thunderstorm => "Thunderstorm",
        }
    }

    pub fn icon(&self) -> &'static str {
        match self {
            Self::Clear => "sun",
            Self::PartlyCloudy => "cloud-sun",
            Self::Cloudy | Self::Fog => "cloud",
            Self::Drizzle | Self::Rain => "rain",
            Self::Snow => "snow",
            Self::Thunderstorm => "storm",
        }
    }

    pub fn is_rain_like(&self) -> bool {
        matches!(self, Self::Drizzle | Self::Rain | Self::Thunderstorm)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct WidgetsConfig {
    pub enabled: EnabledWidgets,
    pub location: Option<WidgetLocation>,
    pub prayer_method: PrayerMethod,
    pub prayer_lead_minutes: u32,
    pub weather_glances: bool,
    pub quiet_hours: QuietHours,
    pub world_clocks: Vec<WorldClockEntry>,
}

impl Default for WidgetsConfig {
    fn default() -> Self {
        Self {
            enabled: EnabledWidgets::default(),
            location: None,
            prayer_method: PrayerMethod::default(),
            prayer_lead_minutes: 15,
            weather_glances: true,
            quiet_hours: QuietHours::default(),
            world_clocks: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PrayerTime {
    pub name: String,
    pub time: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NextPrayer {
    pub name: String,
    pub time: String,
    pub in_minutes: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "id", rename_all = "snake_case")]
pub enum WidgetSnapshot {
    Prayer {
        available: bool,
        location_label: Option<String>,
        date_label: Option<String>,
        next: Option<NextPrayer>,
        times: Vec<PrayerTime>,
    },
    Weather {
        available: bool,
        stale: bool,
        location_label: Option<String>,
        temperature_c: Option<f64>,
        bucket: Option<WeatherBucket>,
        icon: Option<String>,
        high_c: Option<f64>,
        low_c: Option<f64>,
        precip_chance: Option<u8>,
        updated_at: Option<u64>,
        error: Option<String>,
    },
    Hijri {
        weekday: String,
        day: u32,
        month: String,
        year: u32,
    },
    WorldClock {
        clocks: Vec<WorldClockView>,
    },
    System {
        cpu_percent: u8,
        memory_percent: u8,
        memory_used_mb: u64,
        memory_total_mb: u64,
    },
}

pub struct WidgetState {
    pub config_dir: PathBuf,
    pub config: Mutex<WidgetsConfig>,
    pub snapshots: Mutex<Vec<WidgetSnapshot>>,
    pub glance: Mutex<GlanceState>,
}

impl WidgetState {
    pub fn new(config_dir: PathBuf) -> Self {
        let config = crate::config::load_widgets_config(&config_dir);
        let glance = glance::load_glance_state(&config_dir.join("widgets-state.json"));
        Self {
            config_dir,
            config: Mutex::new(config),
            snapshots: Mutex::new(Vec::new()),
            glance: Mutex::new(glance),
        }
    }
}

pub fn validate_widgets_config(config: &WidgetsConfig) -> Result<(), String> {
    if !matches!(config.prayer_lead_minutes, 5 | 10 | 15 | 30) {
        return Err("Prayer lead time must be 5, 10, 15, or 30 minutes".to_string());
    }
    validate_time(&config.quiet_hours.start, "Quiet hours start")?;
    validate_time(&config.quiet_hours.end, "Quiet hours end")?;
    if config.world_clocks.len() > 3 {
        return Err("Up to 3 world clocks are allowed".to_string());
    }
    for entry in &config.world_clocks {
        validate_timezone(&entry.timezone)?;
    }
    if let Some(location) = &config.location {
        if !location.latitude.is_finite() || !(-90.0..=90.0).contains(&location.latitude) {
            return Err("Latitude must be between -90 and 90".to_string());
        }
        if !location.longitude.is_finite() || !(-180.0..=180.0).contains(&location.longitude) {
            return Err("Longitude must be between -180 and 180".to_string());
        }
        validate_timezone(&location.timezone)?;
    }
    Ok(())
}

fn validate_time(raw: &str, field: &str) -> Result<(), String> {
    chrono::NaiveTime::parse_from_str(raw, "%H:%M")
        .map(|_| ())
        .map_err(|_| format!("{field} must use HH:MM"))
}

fn validate_timezone(timezone: &str) -> Result<(), String> {
    timezone
        .parse::<chrono_tz::Tz>()
        .map(|_| ())
        .map_err(|_| format!("Unknown timezone: {timezone}"))
}

#[tauri::command]
pub fn get_widgets_config(state: tauri::State<WidgetState>) -> WidgetsConfig {
    state
        .config
        .lock()
        .map(|config| config.clone())
        .unwrap_or_default()
}

#[tauri::command]
pub fn save_widgets_config(
    app: tauri::AppHandle,
    config: WidgetsConfig,
) -> Result<WidgetsConfig, String> {
    validate_widgets_config(&config)?;
    let state = app.state::<WidgetState>();
    crate::config::persist_widgets_config(&state.config_dir, &config)?;
    if let Ok(mut current) = state.config.lock() {
        *current = config.clone();
    }
    let _ = app.emit("widgets-config-updated", &config);
    Ok(config)
}

#[tauri::command]
pub fn get_widgets_snapshot(state: tauri::State<WidgetState>) -> Vec<WidgetSnapshot> {
    state
        .snapshots
        .lock()
        .map(|snapshots| snapshots.clone())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_widgets_config() -> WidgetsConfig {
        let mut cfg = WidgetsConfig::default();
        cfg.enabled.prayer = true;
        cfg.location = Some(WidgetLocation {
            label: "Jakarta".to_string(),
            latitude: -6.2088,
            longitude: 106.8456,
            timezone: "Asia/Jakarta".to_string(),
        });
        cfg.world_clocks.push(WorldClockEntry {
            label: "Tokyo".to_string(),
            timezone: "Asia/Tokyo".to_string(),
        });
        cfg
    }

    #[test]
    fn validates_widget_config() {
        assert!(validate_widgets_config(&valid_widgets_config()).is_ok());

        let mut cfg = valid_widgets_config();
        cfg.prayer_lead_minutes = 12;
        assert!(validate_widgets_config(&cfg).is_err());

        let mut cfg = valid_widgets_config();
        cfg.quiet_hours.start = "25:00".to_string();
        assert!(validate_widgets_config(&cfg).is_err());

        let mut cfg = valid_widgets_config();
        for i in 0..4 {
            cfg.world_clocks.push(WorldClockEntry {
                label: format!("City {i}"),
                timezone: "Asia/Tokyo".to_string(),
            });
        }
        assert!(validate_widgets_config(&cfg).is_err());

        let mut cfg = valid_widgets_config();
        cfg.world_clocks[0].timezone = "Mars/Olympus".to_string();
        assert!(validate_widgets_config(&cfg).is_err());

        let mut cfg = valid_widgets_config();
        cfg.location.as_mut().unwrap().timezone = "Mars/Olympus".to_string();
        assert!(validate_widgets_config(&cfg).is_err());

        let mut cfg = valid_widgets_config();
        cfg.location.as_mut().unwrap().latitude = 91.0;
        assert!(validate_widgets_config(&cfg).is_err());

        let mut cfg = valid_widgets_config();
        cfg.location.as_mut().unwrap().longitude = -181.0;
        assert!(validate_widgets_config(&cfg).is_err());
    }

    #[test]
    fn validates_only_present_values() {
        assert!(validate_widgets_config(&WidgetsConfig::default()).is_ok());
    }
}
