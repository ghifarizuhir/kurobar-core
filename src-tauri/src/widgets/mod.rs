pub mod clock;
pub mod glance;
pub mod hijri;
pub mod prayer;
pub mod system;
pub mod weather;

use chrono::{DateTime, Utc};
use glance::GlanceState;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration as StdDuration;
use system::{SystemMonitor, SystemSample};
use tauri::{AppHandle, Emitter, Manager};
use weather::WeatherCache;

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
    pub system: Mutex<SystemMonitor>,
    weather_fetching: AtomicBool,
    weather_failed: AtomicBool,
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
            system: Mutex::new(SystemMonitor::new()),
            weather_fetching: AtomicBool::new(false),
            weather_failed: AtomicBool::new(false),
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
    app: AppHandle,
    config: WidgetsConfig,
) -> Result<WidgetsConfig, String> {
    validate_widgets_config(&config)?;
    let state = app.state::<WidgetState>();
    let previous_location = state
        .config
        .lock()
        .ok()
        .and_then(|current| current.location.clone());
    crate::config::persist_widgets_config(&state.config_dir, &config)?;
    if let Ok(mut current) = state.config.lock() {
        *current = config.clone();
    }
    let _ = app.emit("widgets-config-updated", &config);

    let location_changed = previous_location != config.location;
    if location_changed || !config.enabled.weather || !config.weather_glances {
        if let Ok(mut glance) = state.glance.lock() {
            glance.weather_signature = None;
            glance.weather_rain_key = None;
            glance.weather_last_glance_at = 0;
        }
    }
    state.weather_failed.store(false, Ordering::Relaxed);

    recompute_now(&app);
    maybe_fetch_weather(&app);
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

#[tauri::command]
pub async fn search_location(query: String) -> Result<Vec<LocationResult>, String> {
    weather::search_locations(&query).await
}

pub fn effective_tz(location: Option<&WidgetLocation>) -> chrono_tz::Tz {
    if let Some(location) = location {
        if let Ok(tz) = location.timezone.parse::<chrono_tz::Tz>() {
            return tz;
        }
    }
    iana_time_zone::get_timezone()
        .ok()
        .and_then(|name| name.parse::<chrono_tz::Tz>().ok())
        .unwrap_or(chrono_tz::UTC)
}

pub fn build_snapshots(
    config: &WidgetsConfig,
    now_utc: DateTime<Utc>,
    system: &SystemSample,
    weather: Option<&WeatherCache>,
    weather_stale: bool,
) -> Vec<WidgetSnapshot> {
    let location = config.location.as_ref();
    let tz = effective_tz(location);
    let local_now = now_utc.with_timezone(&tz);
    let mut snapshots = Vec::new();

    if config.enabled.prayer {
        let date = local_now.date_naive();
        let date_label = date.format("%a, %d %b").to_string();
        let snapshot = if let Some(location) = location {
            match prayer::day_slots(
                date,
                location.latitude,
                location.longitude,
                tz,
                config.prayer_method,
            ) {
                Some(slots) => {
                    let times = slots
                        .iter()
                        .map(|slot| PrayerTime {
                            name: slot.name.to_string(),
                            time: slot.time.clone(),
                        })
                        .collect();
                    let next = prayer::next_prayer(
                        local_now,
                        location.latitude,
                        location.longitude,
                        config.prayer_method,
                    )
                    .map(|(slot, in_minutes)| NextPrayer {
                        name: slot.name.to_string(),
                        time: slot.time,
                        in_minutes,
                    });
                    let available = next.is_some();
                    WidgetSnapshot::Prayer {
                        available,
                        location_label: Some(location.label.clone()),
                        date_label: Some(date_label),
                        next,
                        times,
                    }
                }
                None => WidgetSnapshot::Prayer {
                    available: false,
                    location_label: Some(location.label.clone()),
                    date_label: Some(date_label),
                    next: None,
                    times: Vec::new(),
                },
            }
        } else {
            WidgetSnapshot::Prayer {
                available: false,
                location_label: None,
                date_label: None,
                next: None,
                times: Vec::new(),
            }
        };
        snapshots.push(snapshot);
    }

    if config.enabled.weather {
        let snapshot = match (location, weather) {
            (Some(location), Some(cache))
                if cache.location_key == weather::location_key(location) =>
            {
                WidgetSnapshot::Weather {
                    available: true,
                    stale: weather_stale,
                    location_label: Some(location.label.clone()),
                    temperature_c: Some(cache.data.temperature_c),
                    bucket: Some(cache.data.bucket),
                    icon: Some(cache.data.bucket.icon().to_string()),
                    high_c: Some(cache.data.high_c),
                    low_c: Some(cache.data.low_c),
                    precip_chance: cache.data.precip_chance,
                    updated_at: Some(cache.fetched_at),
                    error: None,
                }
            }
            (location, _) => WidgetSnapshot::Weather {
                available: false,
                stale: false,
                location_label: location.map(|loc| loc.label.clone()),
                temperature_c: None,
                bucket: None,
                icon: None,
                high_c: None,
                low_c: None,
                precip_chance: None,
                updated_at: None,
                error: None,
            },
        };
        snapshots.push(snapshot);
    }

    if config.enabled.hijri {
        let hijri = hijri::to_hijri(local_now.date_naive());
        snapshots.push(WidgetSnapshot::Hijri {
            weekday: hijri.weekday,
            day: hijri.day,
            month: hijri.month,
            year: hijri.year,
        });
    }

    if config.enabled.world_clock {
        let clocks = clock::view_clocks(
            now_utc,
            local_now.date_naive(),
            &config.world_clocks,
        );
        snapshots.push(WidgetSnapshot::WorldClock { clocks });
    }

    if config.enabled.system {
        snapshots.push(WidgetSnapshot::System {
            cpu_percent: system.cpu_percent,
            memory_percent: system.memory_percent,
            memory_used_mb: system.memory_used_mb,
            memory_total_mb: system.memory_total_mb,
        });
    }

    snapshots
}

fn weather_cache_path(config_dir: &Path) -> PathBuf {
    config_dir.join("widgets-weather-cache.json")
}

fn glance_state_path(config_dir: &Path) -> PathBuf {
    config_dir.join("widgets-state.json")
}

fn recompute_now(app: &AppHandle) {
    let state = app.state::<WidgetState>();
    let config = state
        .config
        .lock()
        .map(|config| config.clone())
        .unwrap_or_default();
    let system = if config.enabled.system {
        state
            .system
            .lock()
            .map(|mut monitor| monitor.sample())
            .unwrap_or(SystemSample {
                cpu_percent: 0,
                memory_percent: 0,
                memory_used_mb: 0,
                memory_total_mb: 0,
            })
    } else {
        SystemSample {
            cpu_percent: 0,
            memory_percent: 0,
            memory_used_mb: 0,
            memory_total_mb: 0,
        }
    };

    let now_utc = Utc::now();
    let now_unix = now_utc.timestamp().max(0) as u64;
    let cache = config.location.as_ref().and_then(|location| {
        weather::load_cache(&weather_cache_path(&state.config_dir), location)
    });
    let weather_failed = state.weather_failed.load(Ordering::Relaxed);
    let weather_stale = cache.as_ref().is_some_and(|cache| {
        weather_failed || weather::is_stale(cache.fetched_at, now_unix)
    });

    let snapshots = build_snapshots(&config, now_utc, &system, cache.as_ref(), weather_stale);
    let changed = state
        .snapshots
        .lock()
        .map(|mut current| {
            if *current == snapshots {
                false
            } else {
                *current = snapshots.clone();
                true
            }
        })
        .unwrap_or(false);
    if changed {
        let _ = app.emit("widgets-updated", &snapshots);
    }

    let tz = effective_tz(config.location.as_ref());
    let now_local = now_utc.with_timezone(&tz);
    let events = state
        .glance
        .lock()
        .map(|mut glance_state| {
            let previous = glance_state.clone();
            let events = glance::evaluate_glances(
                &config,
                now_local,
                &mut glance_state,
                cache.as_ref(),
                weather_stale,
            );
            if *glance_state != previous {
                let _ = glance::save_glance_state(
                    &glance_state_path(&state.config_dir),
                    &glance_state,
                );
            }
            events
        })
        .unwrap_or_default();
    for event in events {
        let _ = app.emit("widgets-glance", &event);
    }
}

fn maybe_fetch_weather(app: &AppHandle) {
    let state = app.state::<WidgetState>();
    let config = state
        .config
        .lock()
        .map(|config| config.clone())
        .unwrap_or_default();
    if !config.enabled.weather {
        return;
    }
    let Some(location) = config.location.clone() else {
        return;
    };
    let cache_path = weather_cache_path(&state.config_dir);
    let now_unix = Utc::now().timestamp().max(0) as u64;
    let needs_fetch = match weather::load_cache(&cache_path, &location) {
        Some(cache) => now_unix.saturating_sub(cache.fetched_at) >= 30 * 60,
        None => true,
    };
    if !needs_fetch || state.weather_fetching.swap(true, Ordering::SeqCst) {
        return;
    }

    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let result = match reqwest::Client::builder()
            .timeout(StdDuration::from_secs(8))
            .build()
        {
            Ok(client) => weather::fetch_forecast(&client, &location).await,
            Err(_) => Err("Couldn't load weather data".to_string()),
        };
        let state = app_handle.state::<WidgetState>();
        match result {
            Ok(data) => {
                let cache = WeatherCache {
                    location_key: weather::location_key(&location),
                    fetched_at: Utc::now().timestamp().max(0) as u64,
                    data,
                };
                let _ = weather::save_cache(&weather_cache_path(&state.config_dir), &cache);
                state.weather_failed.store(false, Ordering::Relaxed);
            }
            Err(_) => {
                state.weather_failed.store(true, Ordering::Relaxed);
            }
        }
        state.weather_fetching.store(false, Ordering::SeqCst);
        recompute_now(&app_handle);
    });
}

pub fn spawn_widget_engine(app: AppHandle) {
    recompute_now(&app);
    maybe_fetch_weather(&app);
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(StdDuration::from_secs(5));
        let mut tick_count: u64 = 0;
        loop {
            interval.tick().await;
            tick_count = tick_count.wrapping_add(1);
            recompute_now(&app);
            if tick_count.is_multiple_of(6) {
                maybe_fetch_weather(&app);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::weather::WeatherData;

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

    fn snapshot_id(snapshot: &WidgetSnapshot) -> &'static str {
        match snapshot {
            WidgetSnapshot::Prayer { .. } => "prayer",
            WidgetSnapshot::Weather { .. } => "weather",
            WidgetSnapshot::Hijri { .. } => "hijri",
            WidgetSnapshot::WorldClock { .. } => "world_clock",
            WidgetSnapshot::System { .. } => "system",
        }
    }

    fn all_widgets_config() -> WidgetsConfig {
        let mut cfg = valid_widgets_config();
        cfg.enabled = EnabledWidgets {
            prayer: true,
            weather: true,
            hijri: true,
            ai_usage: true,
            world_clock: true,
            system: true,
        };
        cfg.world_clocks = vec![WorldClockEntry {
            label: "Tokyo".to_string(),
            timezone: "Asia/Tokyo".to_string(),
        }];
        cfg
    }

    fn sample_system() -> SystemSample {
        SystemSample {
            cpu_percent: 23,
            memory_percent: 48,
            memory_used_mb: 4096,
            memory_total_mb: 8192,
        }
    }

    fn sample_cache(location: &WidgetLocation) -> WeatherCache {
        WeatherCache {
            location_key: weather::location_key(location),
            fetched_at: 1_700_000_000,
            data: WeatherData {
                temperature_c: 28.4,
                bucket: WeatherBucket::PartlyCloudy,
                high_c: 31.0,
                low_c: 24.0,
                precip_chance: Some(40),
                hourly: Vec::new(),
            },
        }
    }

    #[test]
    fn builds_ordered_snapshots_for_enabled_widgets() {
        let config = all_widgets_config();
        let location = config.location.as_ref().unwrap();
        let cache = sample_cache(location);
        let now = chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 12, 15, 10, 0, 0)
            .single()
            .unwrap();
        let snapshots = build_snapshots(&config, now, &sample_system(), Some(&cache), false);
        let ids: Vec<&str> = snapshots.iter().map(snapshot_id).collect();
        assert_eq!(ids, vec!["prayer", "weather", "hijri", "world_clock", "system"]);

        match &snapshots[0] {
            WidgetSnapshot::Prayer {
                available,
                times,
                next,
                ..
            } => {
                assert!(available);
                assert_eq!(times.len(), 5);
                assert!(next.as_ref().is_some_and(|next| !next.name.is_empty()));
            }
            _ => panic!("expected prayer snapshot"),
        }

        let mut disabled = all_widgets_config();
        disabled.enabled = EnabledWidgets {
            prayer: false,
            weather: false,
            hijri: false,
            ai_usage: false,
            world_clock: false,
            system: false,
        };
        assert!(build_snapshots(&disabled, now, &sample_system(), Some(&cache), false).is_empty());
    }

    #[test]
    fn prayer_and_weather_degrade_without_location_or_cache() {
        let mut config = all_widgets_config();
        config.location = None;
        let now = chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 12, 15, 10, 0, 0)
            .single()
            .unwrap();
        let snapshots = build_snapshots(&config, now, &sample_system(), None, false);
        match &snapshots[0] {
            WidgetSnapshot::Prayer {
                available,
                location_label,
                times,
                next,
                ..
            } => {
                assert!(!available);
                assert_eq!(*location_label, None);
                assert!(times.is_empty());
                assert!(next.is_none());
            }
            _ => panic!("expected prayer snapshot"),
        }
        match &snapshots[1] {
            WidgetSnapshot::Weather {
                available,
                location_label,
                ..
            } => {
                assert!(!available);
                assert_eq!(*location_label, None);
            }
            _ => panic!("expected weather snapshot"),
        }

        let config = all_widgets_config();
        let location = config.location.as_ref().unwrap();
        let cache = sample_cache(location);
        let without_cache = build_snapshots(&config, now, &sample_system(), None, false);
        match &without_cache[1] {
            WidgetSnapshot::Weather {
                available,
                location_label,
                ..
            } => {
                assert!(!available);
                assert_eq!(location_label.as_deref(), Some("Jakarta"));
            }
            _ => panic!("expected weather snapshot"),
        }
        let with_cache = build_snapshots(&config, now, &sample_system(), Some(&cache), false);
        match &with_cache[1] {
            WidgetSnapshot::Weather {
                available,
                stale,
                temperature_c,
                bucket,
                icon,
                high_c,
                low_c,
                precip_chance,
                updated_at,
                ..
            } => {
                assert!(available);
                assert!(!stale);
                assert_eq!(*temperature_c, Some(28.4));
                assert_eq!(*bucket, Some(WeatherBucket::PartlyCloudy));
                assert_eq!(icon.as_deref(), Some("cloud-sun"));
                assert_eq!(*high_c, Some(31.0));
                assert_eq!(*low_c, Some(24.0));
                assert_eq!(*precip_chance, Some(40));
                assert_eq!(*updated_at, Some(1_700_000_000));
            }
            _ => panic!("expected weather snapshot"),
        }
        let stale = build_snapshots(&config, now, &sample_system(), Some(&cache), true);
        match &stale[1] {
            WidgetSnapshot::Weather { stale, .. } => assert!(stale),
            _ => panic!("expected weather snapshot"),
        }
    }

    #[test]
    fn hijri_uses_location_timezone_date() {
        let mut config = WidgetsConfig::default();
        config.enabled.weather = false;
        config.enabled.ai_usage = false;
        config.enabled.hijri = true;
        config.location = Some(WidgetLocation {
            label: "Jakarta".to_string(),
            latitude: -6.2088,
            longitude: 106.8456,
            timezone: "Asia/Jakarta".to_string(),
        });
        let now = chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 12, 15, 20, 0, 0)
            .single()
            .unwrap();
        let snapshots = build_snapshots(&config, now, &sample_system(), None, false);
        match &snapshots[0] {
            WidgetSnapshot::Hijri { day, month, year, .. } => {
                assert_eq!(*day, 6);
                assert_eq!(month, "Rajab");
                assert_eq!(*year, 1448);
            }
            _ => panic!("expected hijri snapshot"),
        }
    }

    #[test]
    fn resolves_effective_timezone_with_fallback() {
        let location = WidgetLocation {
            label: "Jakarta".to_string(),
            latitude: -6.2088,
            longitude: 106.8456,
            timezone: "Asia/Jakarta".to_string(),
        };
        assert_eq!(effective_tz(Some(&location)).to_string(), "Asia/Jakarta");
        let invalid = WidgetLocation {
            timezone: "Mars/Olympus".to_string(),
            ..location
        };
        let _ = effective_tz(Some(&invalid));
        let _ = effective_tz(None);
    }
}
