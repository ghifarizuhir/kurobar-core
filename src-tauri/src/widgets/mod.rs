pub mod clock;
pub mod football;
pub mod glance;
pub mod pomodoro;
pub mod prayer;
pub mod stocks;
pub mod system;
pub mod weather;

use chrono::{DateTime, Utc};
use football::{FootballCache, FootballMatchView};
use glance::{GlanceState, WidgetGlanceEvent};
use pomodoro::{PomodoroAction, PomodoroEngine, PomodoroPhase, PomodoroSnapshot};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration as StdDuration;
use stocks::{StockQuoteView, StocksCache};
use system::{SystemMonitor, SystemSample};
use tauri::{AppHandle, Emitter, Manager};
use weather::WeatherCache;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum WidgetId {
    Prayer,
    Weather,
    Football,
    Stocks,
    Pomodoro,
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
    pub football: bool,
    pub stocks: bool,
    pub pomodoro: bool,
    pub ai_usage: bool,
    pub world_clock: bool,
    pub system: bool,
}

impl Default for EnabledWidgets {
    fn default() -> Self {
        Self {
            prayer: false,
            weather: true,
            football: false,
            stocks: false,
            pomodoro: true,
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
    pub football_leagues: Vec<String>,
    pub stock_symbols: Vec<String>,
    pub pomodoro_focus_mins: u32,
    pub pomodoro_short_break_mins: u32,
    pub pomodoro_long_break_mins: u32,
    pub pomodoro_sessions_before_long: u32,
    pub pomodoro_task_label: String,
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
            football_leagues: vec![
                "eng.1".to_string(),
                "esp.1".to_string(),
                "uefa.champions".to_string(),
            ],
            stock_symbols: vec![
                "NVDA".to_string(),
                "AAPL".to_string(),
                "TSLA".to_string(),
            ],
            pomodoro_focus_mins: pomodoro::DEFAULT_FOCUS_MINS,
            pomodoro_short_break_mins: pomodoro::DEFAULT_SHORT_BREAK_MINS,
            pomodoro_long_break_mins: pomodoro::DEFAULT_LONG_BREAK_MINS,
            pomodoro_sessions_before_long: pomodoro::DEFAULT_SESSIONS_BEFORE_LONG,
            pomodoro_task_label: pomodoro::DEFAULT_TASK_LABEL.to_string(),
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
    Football {
        available: bool,
        stale: bool,
        matches: Vec<FootballMatchView>,
        error: Option<String>,
    },
    Stocks {
        available: bool,
        stale: bool,
        quotes: Vec<StockQuoteView>,
        error: Option<String>,
    },
    Pomodoro(PomodoroSnapshot),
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

#[derive(Default)]
struct GlanceDelivery {
    ready: bool,
    queue: Vec<WidgetGlanceEvent>,
}

impl GlanceDelivery {
    fn push(&mut self, event: WidgetGlanceEvent) -> bool {
        if self.ready {
            true
        } else {
            self.queue.push(event);
            false
        }
    }

    fn mark_ready(&mut self) -> Vec<WidgetGlanceEvent> {
        self.ready = true;
        std::mem::take(&mut self.queue)
    }
}

pub struct WidgetState {
    pub config_dir: PathBuf,
    pub config: Mutex<WidgetsConfig>,
    pub snapshots: Mutex<Vec<WidgetSnapshot>>,
    pub glance: Mutex<GlanceState>,
    pub system: Mutex<SystemMonitor>,
    pub pomodoro: Mutex<PomodoroEngine>,
    delivery: Mutex<GlanceDelivery>,
    weather_fetching: AtomicBool,
    weather_failed: AtomicBool,
    weather_last_attempt: AtomicU64,
    football_fetching: AtomicBool,
    football_failed: AtomicBool,
    football_last_attempt: AtomicU64,
    stocks_fetching: AtomicBool,
    stocks_failed: AtomicBool,
    stocks_last_attempt: AtomicU64,
}

impl WidgetState {
    pub fn new(config_dir: PathBuf) -> Self {
        let config = crate::config::load_widgets_config(&config_dir);
        let glance = glance::load_glance_state(&config_dir.join("widgets-state.json"));
        let pomodoro_engine = PomodoroEngine::new(
            config.pomodoro_focus_mins,
            config.pomodoro_short_break_mins,
            config.pomodoro_long_break_mins,
            config.pomodoro_sessions_before_long,
            config.pomodoro_task_label.clone(),
        );
        Self {
            config_dir,
            config: Mutex::new(config),
            snapshots: Mutex::new(Vec::new()),
            glance: Mutex::new(glance),
            system: Mutex::new(SystemMonitor::new()),
            pomodoro: Mutex::new(pomodoro_engine),
            delivery: Mutex::new(GlanceDelivery::default()),
            weather_fetching: AtomicBool::new(false),
            weather_failed: AtomicBool::new(false),
            weather_last_attempt: AtomicU64::new(0),
            football_fetching: AtomicBool::new(false),
            football_failed: AtomicBool::new(false),
            football_last_attempt: AtomicU64::new(0),
            stocks_fetching: AtomicBool::new(false),
            stocks_failed: AtomicBool::new(false),
            stocks_last_attempt: AtomicU64::new(0),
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
    if config.football_leagues.len() > 3 {
        return Err("Up to 3 football leagues are allowed".to_string());
    }
    for slug in &config.football_leagues {
        if football::league_code_for(slug).is_none() {
            return Err(format!("Unsupported football league: {slug}"));
        }
    }
    if config.stock_symbols.len() > 5 {
        return Err("Up to 5 stock symbols are allowed".to_string());
    }
    for symbol in &config.stock_symbols {
        let trimmed = symbol.trim();
        if trimmed.is_empty()
            || trimmed.len() > 12
            || !trimmed
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '^'))
        {
            return Err(format!("Invalid stock symbol: {symbol}"));
        }
    }
    if !(5..=120).contains(&config.pomodoro_focus_mins) {
        return Err("Pomodoro focus duration must be between 5 and 120 minutes".to_string());
    }
    if !(1..=30).contains(&config.pomodoro_short_break_mins) {
        return Err("Pomodoro short break must be between 1 and 30 minutes".to_string());
    }
    if !(5..=60).contains(&config.pomodoro_long_break_mins) {
        return Err("Pomodoro long break must be between 5 and 60 minutes".to_string());
    }
    if !(2..=8).contains(&config.pomodoro_sessions_before_long) {
        return Err("Pomodoro sessions before long break must be between 2 and 8".to_string());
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

    let location_changed = previous_location.as_ref() != config.location.as_ref();
    if let Ok(mut glance_state) = state.glance.lock() {
        let _ = reset_glance_for_config(
            &state.config_dir,
            &mut glance_state,
            previous_location.as_ref(),
            &config,
        );
    }
    if location_changed {
        state.weather_last_attempt.store(0, Ordering::Relaxed);
    }
    state.weather_failed.store(false, Ordering::Relaxed);
    state.football_last_attempt.store(0, Ordering::Relaxed);
    state.football_failed.store(false, Ordering::Relaxed);
    state.stocks_last_attempt.store(0, Ordering::Relaxed);
    state.stocks_failed.store(false, Ordering::Relaxed);
    if let Ok(mut pomo) = state.pomodoro.lock() {
        pomo.apply_config(
            config.pomodoro_focus_mins,
            config.pomodoro_short_break_mins,
            config.pomodoro_long_break_mins,
            config.pomodoro_sessions_before_long,
            &config.pomodoro_task_label,
        );
    }

    recompute_now(&app);
    maybe_fetch_weather(&app);
    maybe_fetch_football(&app);
    maybe_fetch_stocks(&app);
    Ok(config)
}

fn reset_glance_for_config(
    config_dir: &Path,
    state: &mut GlanceState,
    previous_location: Option<&WidgetLocation>,
    config: &WidgetsConfig,
) -> Result<bool, String> {
    let location_changed = previous_location != config.location.as_ref();
    if glance::reset_for_config_change(
        state,
        location_changed,
        config.enabled.weather,
        config.weather_glances,
    ) {
        glance::save_glance_state(&glance_state_path(config_dir), state)?;
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
pub fn widgets_ready(state: tauri::State<WidgetState>) -> Vec<WidgetGlanceEvent> {
    state
        .delivery
        .lock()
        .map(|mut delivery| delivery.mark_ready())
        .unwrap_or_default()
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
pub fn pomodoro_action(
    app: AppHandle,
    state: tauri::State<WidgetState>,
    action: PomodoroAction,
) -> PomodoroSnapshot {
    let now = Utc::now();
    let snapshot = state
        .pomodoro
        .lock()
        .map(|mut engine| {
            engine.apply_action(action, now);
            engine.snapshot(now)
        })
        .unwrap_or_else(|_| PomodoroEngine::default().snapshot(now));
    recompute_now(&app);
    snapshot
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
    football: Option<&FootballCache>,
    football_stale: bool,
    stocks: Option<&StocksCache>,
    stocks_stale: bool,
    pomodoro: Option<PomodoroSnapshot>,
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

    if config.enabled.world_clock {
        let clocks = clock::view_clocks(
            now_utc,
            local_now.date_naive(),
            &config.world_clocks,
        );
        snapshots.push(WidgetSnapshot::WorldClock { clocks });
    }

    if config.enabled.football {
        let snapshot = match football {
            Some(cache) => WidgetSnapshot::Football {
                available: true,
                stale: football_stale,
                matches: cache.matches.clone(),
                error: None,
            },
            None => WidgetSnapshot::Football {
                available: false,
                stale: false,
                matches: Vec::new(),
                error: None,
            },
        };
        snapshots.push(snapshot);
    }

    if config.enabled.stocks {
        let snapshot = match stocks {
            Some(cache) => WidgetSnapshot::Stocks {
                available: true,
                stale: stocks_stale,
                quotes: cache.quotes.clone(),
                error: None,
            },
            None => WidgetSnapshot::Stocks {
                available: false,
                stale: false,
                quotes: Vec::new(),
                error: None,
            },
        };
        snapshots.push(snapshot);
    }

    if config.enabled.pomodoro {
        let snap = pomodoro.unwrap_or_else(|| {
            PomodoroEngine::new(
                config.pomodoro_focus_mins,
                config.pomodoro_short_break_mins,
                config.pomodoro_long_break_mins,
                config.pomodoro_sessions_before_long,
                config.pomodoro_task_label.clone(),
            )
            .snapshot(now_utc)
        });
        snapshots.push(WidgetSnapshot::Pomodoro(snap));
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

fn football_cache_path(config_dir: &Path) -> PathBuf {
    config_dir.join("widgets-football-cache.json")
}

fn stocks_cache_path(config_dir: &Path) -> PathBuf {
    config_dir.join("widgets-stocks-cache.json")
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
    let football_cache = if config.enabled.football {
        football::load_cache(&football_cache_path(&state.config_dir), &config.football_leagues)
    } else {
        None
    };
    let football_failed = state.football_failed.load(Ordering::Relaxed);
    let football_stale = football_cache.as_ref().is_some_and(|c| {
        football_failed || football::is_stale(c.fetched_at, now_unix)
    });
    let stocks_cache = if config.enabled.stocks {
        stocks::load_cache(&stocks_cache_path(&state.config_dir), &config.stock_symbols)
    } else {
        None
    };
    let stocks_failed = state.stocks_failed.load(Ordering::Relaxed);
    let stocks_stale = stocks_cache.as_ref().is_some_and(|c| {
        stocks_failed || stocks::is_stale(c.fetched_at, now_unix)
    });

    let (pomodoro_snap, pomodoro_done) = if config.enabled.pomodoro {
        state
            .pomodoro
            .lock()
            .map(|mut engine| {
                let done = engine.tick(now_utc);
                (Some(engine.snapshot(now_utc)), done)
            })
            .unwrap_or((None, None))
    } else {
        (None, None)
    };

    let snapshots = build_snapshots(
        &config,
        now_utc,
        &system,
        cache.as_ref(),
        weather_stale,
        football_cache.as_ref(),
        football_stale,
        stocks_cache.as_ref(),
        stocks_stale,
        pomodoro_snap,
    );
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
    let mut events = state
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
    if let Some(done) = pomodoro_done {
        let (title, value, accent) = match done.completed {
            PomodoroPhase::Focus => (
                "Focus complete".to_string(),
                match done.next {
                    PomodoroPhase::LongBreak => format!("{}m long break", config.pomodoro_long_break_mins),
                    _ => format!("{}m break", config.pomodoro_short_break_mins),
                },
                "#22c55e".to_string(),
            ),
            PomodoroPhase::ShortBreak | PomodoroPhase::LongBreak => (
                "Break over".to_string(),
                "Ready to focus".to_string(),
                "#ffb454".to_string(),
            ),
        };
        events.push(WidgetGlanceEvent {
            widget_id: "pomodoro".to_string(),
            icon: "clock-world".to_string(),
            label: title,
            value,
            accent,
            dedupe_key: format!("pomodoro:{}:{}", now_utc.timestamp(), match done.completed {
                PomodoroPhase::Focus => "focus",
                PomodoroPhase::ShortBreak => "short_break",
                PomodoroPhase::LongBreak => "long_break",
            }),
        });
    }
    for event in events {
        let should_emit = state
            .delivery
            .lock()
            .map(|mut delivery| delivery.push(event.clone()))
            .unwrap_or(false);
        if should_emit {
            let _ = app.emit("widgets-glance", &event);
        }
    }
}

fn fetch_result_matches_config(config: &WidgetsConfig, location_key: &str) -> bool {
    config.enabled.weather
        && config
            .location
            .as_ref()
            .is_some_and(|location| weather::location_key(location) == location_key)
}

fn weather_fetch_due(
    cache: Option<&WeatherCache>,
    location: &WidgetLocation,
    now_unix: u64,
    last_attempt_at: u64,
) -> bool {
    let attempt_due =
        last_attempt_at == 0 || now_unix.saturating_sub(last_attempt_at) >= 30 * 60;
    if !attempt_due {
        return false;
    }
    match cache {
        Some(cache) if cache.location_key == weather::location_key(location) => {
            now_unix.saturating_sub(cache.fetched_at) >= 30 * 60
        }
        _ => true,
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
    let cache = weather::load_cache(&cache_path, &location);
    let last_attempt = state.weather_last_attempt.load(Ordering::Relaxed);
    if !weather_fetch_due(cache.as_ref(), &location, now_unix, last_attempt) {
        return;
    }
    if state.weather_fetching.swap(true, Ordering::SeqCst) {
        return;
    }
    state.weather_last_attempt.store(now_unix, Ordering::Relaxed);
    let request_key = weather::location_key(&location);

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
        let current_config = state
            .config
            .lock()
            .map(|config| config.clone())
            .unwrap_or_default();
        let matches = fetch_result_matches_config(&current_config, &request_key);
        match result {
            Ok(data) => {
                if matches {
                    let cache = WeatherCache {
                        location_key: request_key,
                        fetched_at: Utc::now().timestamp().max(0) as u64,
                        data,
                    };
                    let _ = weather::save_cache(&weather_cache_path(&state.config_dir), &cache);
                    state.weather_failed.store(false, Ordering::Relaxed);
                }
            }
            Err(_) => {
                if matches {
                    state.weather_failed.store(true, Ordering::Relaxed);
                }
            }
        }
        state.weather_fetching.store(false, Ordering::SeqCst);
        recompute_now(&app_handle);
        maybe_fetch_weather(&app_handle);
    });
}

fn maybe_fetch_football(app: &AppHandle) {
    let state = app.state::<WidgetState>();
    let config = state
        .config
        .lock()
        .map(|config| config.clone())
        .unwrap_or_default();
    if !config.enabled.football || config.football_leagues.is_empty() {
        return;
    }
    let now_unix = Utc::now().timestamp().max(0) as u64;
    let last_attempt = state.football_last_attempt.load(Ordering::Relaxed);
    if last_attempt != 0 && now_unix.saturating_sub(last_attempt) < 60 {
        return;
    }
    if state.football_fetching.swap(true, Ordering::SeqCst) {
        return;
    }
    state.football_last_attempt.store(now_unix, Ordering::Relaxed);
    let leagues = config.football_leagues.clone();
    let request_key = football::leagues_key(&leagues);
    let tz = effective_tz(config.location.as_ref());
    let app_handle = app.clone();

    tauri::async_runtime::spawn(async move {
        let result = match reqwest::Client::builder()
            .timeout(StdDuration::from_secs(8))
            .build()
        {
            Ok(client) => football::fetch_scoreboard(&client, &leagues, tz).await,
            Err(_) => Err("Couldn't load football scores".to_string()),
        };
        let state = app_handle.state::<WidgetState>();
        let matches_config = state
            .config
            .lock()
            .map(|c| c.enabled.football && football::leagues_key(&c.football_leagues) == request_key)
            .unwrap_or(false);
        match result {
            Ok(matches) => {
                if matches_config {
                    let cache = FootballCache {
                        leagues_key: request_key,
                        fetched_at: Utc::now().timestamp().max(0) as u64,
                        matches,
                    };
                    let _ = football::save_cache(&football_cache_path(&state.config_dir), &cache);
                    state.football_failed.store(false, Ordering::Relaxed);
                }
            }
            Err(_) => {
                if matches_config {
                    state.football_failed.store(true, Ordering::Relaxed);
                }
            }
        }
        state.football_fetching.store(false, Ordering::SeqCst);
        recompute_now(&app_handle);
    });
}

fn maybe_fetch_stocks(app: &AppHandle) {
    let state = app.state::<WidgetState>();
    let config = state
        .config
        .lock()
        .map(|config| config.clone())
        .unwrap_or_default();
    if !config.enabled.stocks || config.stock_symbols.is_empty() {
        return;
    }
    let now_unix = Utc::now().timestamp().max(0) as u64;
    let last_attempt = state.stocks_last_attempt.load(Ordering::Relaxed);
    if last_attempt != 0 && now_unix.saturating_sub(last_attempt) < 15 {
        return;
    }
    if state.stocks_fetching.swap(true, Ordering::SeqCst) {
        return;
    }
    state.stocks_last_attempt.store(now_unix, Ordering::Relaxed);
    let symbols = config.stock_symbols.clone();
    let request_key = stocks::symbols_key(&symbols);
    let app_handle = app.clone();

    tauri::async_runtime::spawn(async move {
        let result = match reqwest::Client::builder()
            .timeout(StdDuration::from_secs(8))
            .build()
        {
            Ok(client) => stocks::fetch_quotes(&client, &symbols).await,
            Err(_) => Err("Couldn't load stock quotes".to_string()),
        };
        let state = app_handle.state::<WidgetState>();
        let matches_config = state
            .config
            .lock()
            .map(|c| c.enabled.stocks && stocks::symbols_key(&c.stock_symbols) == request_key)
            .unwrap_or(false);
        match result {
            Ok(quotes) => {
                if matches_config {
                    let cache = StocksCache {
                        symbols_key: request_key,
                        fetched_at: Utc::now().timestamp().max(0) as u64,
                        quotes,
                    };
                    let _ = stocks::save_cache(&stocks_cache_path(&state.config_dir), &cache);
                    state.stocks_failed.store(false, Ordering::Relaxed);
                }
            }
            Err(_) => {
                if matches_config {
                    state.stocks_failed.store(true, Ordering::Relaxed);
                }
            }
        }
        state.stocks_fetching.store(false, Ordering::SeqCst);
        recompute_now(&app_handle);
    });
}

pub fn spawn_widget_engine(app: AppHandle) {
    recompute_now(&app);
    maybe_fetch_weather(&app);
    maybe_fetch_football(&app);
    maybe_fetch_stocks(&app);
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(StdDuration::from_secs(1));
        let mut tick_count: u64 = 0;
        loop {
            interval.tick().await;
            tick_count = tick_count.wrapping_add(1);
            let pomo_running = app
                .state::<WidgetState>()
                .pomodoro
                .lock()
                .map(|p| p.is_running())
                .unwrap_or(false);
            if pomo_running || tick_count.is_multiple_of(5) {
                recompute_now(&app);
            }
            if tick_count.is_multiple_of(15) {
                maybe_fetch_stocks(&app);
            }
            if tick_count.is_multiple_of(30) {
                maybe_fetch_weather(&app);
            }
            if tick_count.is_multiple_of(60) {
                maybe_fetch_football(&app);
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

        let mut cfg = valid_widgets_config();
        cfg.football_leagues = vec!["unknown.league".to_string()];
        assert!(validate_widgets_config(&cfg).is_err());

        let mut cfg = valid_widgets_config();
        cfg.stock_symbols = vec!["INVALID SYMBOL!".to_string()];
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
            WidgetSnapshot::Football { .. } => "football",
            WidgetSnapshot::Stocks { .. } => "stocks",
            WidgetSnapshot::Pomodoro(_) => "pomodoro",
            WidgetSnapshot::WorldClock { .. } => "world_clock",
            WidgetSnapshot::System { .. } => "system",
        }
    }

    fn all_widgets_config() -> WidgetsConfig {
        let mut cfg = valid_widgets_config();
        cfg.enabled = EnabledWidgets {
            prayer: true,
            weather: true,
            football: true,
            stocks: true,
            pomodoro: true,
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
        let snapshots = build_snapshots(
            &config,
            now,
            &sample_system(),
            Some(&cache),
            false,
            None,
            false,
            None,
            false,
            None,
        );
        let ids: Vec<&str> = snapshots.iter().map(snapshot_id).collect();
        assert_eq!(
            ids,
            vec!["prayer", "weather", "world_clock", "football", "stocks", "pomodoro", "system"]
        );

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
            football: false,
            stocks: false,
            pomodoro: false,
            ai_usage: false,
            world_clock: false,
            system: false,
        };
        assert!(build_snapshots(
            &disabled,
            now,
            &sample_system(),
            Some(&cache),
            false,
            None,
            false,
            None,
            false,
            None,
        )
        .is_empty());
    }

    #[test]
    fn prayer_and_weather_degrade_without_location_or_cache() {
        let mut config = all_widgets_config();
        config.location = None;
        let now = chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 12, 15, 10, 0, 0)
            .single()
            .unwrap();
        let snapshots = build_snapshots(&config, now, &sample_system(), None, false, None, false, None, false, None);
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
        let without_cache = build_snapshots(&config, now, &sample_system(), None, false, None, false, None, false, None);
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
        let with_cache = build_snapshots(&config, now, &sample_system(), Some(&cache), false, None, false, None, false, None);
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
        let stale = build_snapshots(&config, now, &sample_system(), Some(&cache), true, None, false, None, false, None);
        match &stale[1] {
            WidgetSnapshot::Weather { stale, .. } => assert!(stale),
            _ => panic!("expected weather snapshot"),
        }
    }

    #[test]
    fn delivery_queues_until_frontend_ready() {
        let mut delivery = GlanceDelivery::default();
        let event = WidgetGlanceEvent {
            widget_id: "prayer".to_string(),
            icon: "prayer".to_string(),
            label: "Maghrib 18:02".to_string(),
            value: "14m".to_string(),
            accent: "var(--accent)".to_string(),
            dedupe_key: "prayer:2026-12-15:Maghrib".to_string(),
        };
        assert!(!delivery.push(event.clone()));
        let drained = delivery.mark_ready();
        assert_eq!(drained, vec![event.clone()]);
        assert!(delivery.push(event));
        assert!(delivery.mark_ready().is_empty());
    }

    #[test]
    fn persisted_glance_reset_for_location_and_weather_change() {
        let dir = std::env::temp_dir().join(format!("notch-widget-reset-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let initial = GlanceState {
            prayer_date: Some("2026-12-15".to_string()),
            prayer_name: Some("Maghrib".to_string()),
            weather_signature: Some("2026-12-15:midday:rain".to_string()),
            weather_last_glance_at: 99,
            weather_rain_key: Some("rain:2026-12-15:13:00".to_string()),
            updated_date: Some("2026-12-15".to_string()),
        };
        glance::save_glance_state(&glance_state_path(&dir), &initial).unwrap();

        let old_location = WidgetLocation {
            label: "Jakarta".to_string(),
            latitude: -6.2088,
            longitude: 106.8456,
            timezone: "Asia/Jakarta".to_string(),
        };
        let mut config = all_widgets_config();
        config.location = Some(WidgetLocation {
            label: "Bandung".to_string(),
            latitude: -6.9175,
            longitude: 107.6191,
            timezone: "Asia/Jakarta".to_string(),
        });
        let mut state = initial.clone();
        assert!(reset_glance_for_config(&dir, &mut state, Some(&old_location), &config).unwrap());
        assert_eq!(state.prayer_name, None);
        assert_eq!(state.weather_signature, None);
        let persisted = glance::load_glance_state(&glance_state_path(&dir));
        assert_eq!(persisted, state);
        assert!(!reset_glance_for_config(&dir, &mut state, config.location.as_ref(), &config).unwrap());

        let mut weather_only = initial;
        let mut same_location = config.clone();
        same_location.enabled.weather = false;
        assert!(reset_glance_for_config(
            &dir,
            &mut weather_only,
            same_location.location.as_ref(),
            &same_location
        )
        .unwrap());
        assert_eq!(weather_only.prayer_name.as_deref(), Some("Maghrib"));
        assert_eq!(weather_only.weather_signature, None);
        assert_eq!(
            glance::load_glance_state(&glance_state_path(&dir)),
            weather_only
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn weather_fetch_due_respects_retry_interval() {
        let config = all_widgets_config();
        let location = config.location.as_ref().unwrap();
        let now = 10_000;
        let fresh = WeatherCache {
            location_key: weather::location_key(location),
            fetched_at: now - 60,
            data: sample_cache(location).data,
        };
        assert!(!weather_fetch_due(Some(&fresh), location, now, 0));

        let old = WeatherCache {
            fetched_at: now - 31 * 60,
            ..fresh.clone()
        };
        assert!(weather_fetch_due(Some(&old), location, now, 0));
        assert!(!weather_fetch_due(Some(&old), location, now, now - 10 * 60));
        assert!(weather_fetch_due(Some(&old), location, now, now - 31 * 60));
        assert!(!weather_fetch_due(None, location, now, now - 10 * 60));
        assert!(weather_fetch_due(None, location, now, now - 31 * 60));
    }

    #[test]
    fn fetch_result_matches_current_config_and_location() {
        let config = all_widgets_config();
        let location = config.location.as_ref().unwrap();
        let key = weather::location_key(location);
        assert!(fetch_result_matches_config(&config, &key));
        let mut other = all_widgets_config();
        other.location.as_mut().unwrap().latitude = 1.0;
        assert!(!fetch_result_matches_config(&other, &key));
        let mut disabled = all_widgets_config();
        disabled.enabled.weather = false;
        assert!(!fetch_result_matches_config(&disabled, &key));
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
