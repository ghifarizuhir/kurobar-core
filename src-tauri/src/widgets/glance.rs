use crate::widgets::prayer::next_prayer;
use crate::widgets::weather::{self, WeatherCache, WeatherHour};
use crate::widgets::{QuietHours, WeatherBucket, WidgetsConfig};
use chrono::{DateTime, Duration, NaiveDateTime, NaiveTime, Timelike};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WidgetGlanceEvent {
    pub widget_id: String,
    pub icon: String,
    pub label: String,
    pub value: String,
    pub accent: String,
    pub dedupe_key: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct GlanceState {
    pub prayer_date: Option<String>,
    pub prayer_name: Option<String>,
    pub weather_signature: Option<String>,
    pub weather_last_glance_at: u64,
    pub weather_rain_key: Option<String>,
    pub updated_date: Option<String>,
}

impl GlanceState {
    pub fn reset_if_new_day(&mut self, date: &str) {
        if self.updated_date.as_deref() != Some(date) {
            self.prayer_date = None;
            self.prayer_name = None;
            self.weather_signature = None;
            self.weather_last_glance_at = 0;
            self.weather_rain_key = None;
            self.updated_date = Some(date.to_string());
        }
    }
}

pub fn load_glance_state(path: &Path) -> GlanceState {
    let Ok(raw) = fs::read_to_string(path) else {
        return GlanceState::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_glance_state(path: &Path, state: &GlanceState) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

pub fn reset_for_config_change(
    state: &mut GlanceState,
    location_changed: bool,
    weather_enabled: bool,
    weather_glances: bool,
) -> bool {
    let mut changed = false;
    if location_changed
        && (state.prayer_date.is_some() || state.prayer_name.is_some())
    {
        state.prayer_date = None;
        state.prayer_name = None;
        changed = true;
    }
    let reset_weather = location_changed || !weather_enabled || !weather_glances;
    if reset_weather
        && (state.weather_signature.is_some()
            || state.weather_rain_key.is_some()
            || state.weather_last_glance_at != 0)
    {
        state.weather_signature = None;
        state.weather_rain_key = None;
        state.weather_last_glance_at = 0;
        changed = true;
    }
    changed
}

pub fn is_quiet_now(now_local: NaiveTime, quiet: &QuietHours) -> bool {
    if !quiet.enabled {
        return false;
    }
    let (Ok(start), Ok(end)) = (
        NaiveTime::parse_from_str(&quiet.start, "%H:%M"),
        NaiveTime::parse_from_str(&quiet.end, "%H:%M"),
    ) else {
        return false;
    };
    if start <= end {
        now_local >= start && now_local < end
    } else {
        now_local >= start || now_local < end
    }
}

pub fn daypart_for_hour(hour: u32) -> Option<&'static str> {
    match hour {
        5..=10 => Some("morning"),
        11..=14 => Some("midday"),
        15..=17 => Some("afternoon"),
        18..=21 => Some("evening"),
        _ => None,
    }
}

pub fn evaluate_glances(
    config: &WidgetsConfig,
    now: DateTime<Tz>,
    state: &mut GlanceState,
    weather: Option<&WeatherCache>,
    weather_stale: bool,
) -> Vec<WidgetGlanceEvent> {
    let date = now.format("%Y-%m-%d").to_string();
    state.reset_if_new_day(&date);
    let now_unix = now.timestamp();
    let now_unix_u = now_unix.max(0) as u64;
    let quiet = is_quiet_now(now.time(), &config.quiet_hours);
    let mut events = Vec::new();

    if config.enabled.prayer && !quiet {
        if let Some(location) = &config.location {
            if let Some((slot, _minutes)) = next_prayer(
                now,
                location.latitude,
                location.longitude,
                config.prayer_method,
            ) {
                let remaining = slot.unix - now_unix;
                if remaining >= 0 && remaining <= config.prayer_lead_minutes as i64 * 60 {
                    let already = state.prayer_date.as_deref() == Some(date.as_str())
                        && state.prayer_name.as_deref() == Some(slot.name);
                    if !already {
                        let value = if remaining <= 30 {
                            "now".to_string()
                        } else {
                            format!("{}m", (remaining + 59) / 60)
                        };
                        events.push(WidgetGlanceEvent {
                            widget_id: "prayer".to_string(),
                            icon: "prayer".to_string(),
                            label: format!("{} {}", slot.name, slot.time),
                            value,
                            accent: "var(--accent)".to_string(),
                            dedupe_key: format!("prayer:{date}:{}", slot.name),
                        });
                        state.prayer_date = Some(date.clone());
                        state.prayer_name = Some(slot.name.to_string());
                    }
                }
            }
        }
    }

    if config.enabled.weather && config.weather_glances && !weather_stale {
        if let (Some(location), Some(cache)) = (&config.location, weather) {
            if cache.location_key == weather::location_key(location) {
                if let Some(daypart) = daypart_for_hour(now.hour()) {
                    let bucket = cache.data.bucket;
                    let new_signature = format!("{date}:{daypart}:{}", bucket.slug());
                    let previous_signature = state.weather_signature.clone();

                    if quiet {
                        state.weather_signature = Some(new_signature);
                    } else {
                        let rain = rain_onset(
                            now,
                            &cache.data.hourly,
                            bucket,
                            state.weather_rain_key.as_deref(),
                        );
                        if let Some((time_label, dedupe_key, icon)) = rain {
                            events.push(WidgetGlanceEvent {
                                widget_id: "weather".to_string(),
                                icon,
                                label: "Rain soon".to_string(),
                                value: time_label,
                                accent: "var(--status-amber)".to_string(),
                                dedupe_key: dedupe_key.clone(),
                            });
                            state.weather_rain_key = Some(dedupe_key);
                            state.weather_last_glance_at = now_unix_u;
                        } else if let Some(previous) = previous_signature {
                            let elapsed = now_unix_u.saturating_sub(state.weather_last_glance_at);
                            if previous != new_signature && elapsed >= 3 * 3600 {
                                let label = format!(
                                    "{} {}",
                                    capitalize(daypart),
                                    bucket.label().to_lowercase()
                                );
                                events.push(WidgetGlanceEvent {
                                    widget_id: "weather".to_string(),
                                    icon: bucket.icon().to_string(),
                                    label,
                                    value: format!("{}°", cache.data.temperature_c.round() as i64),
                                    accent: "var(--accent)".to_string(),
                                    dedupe_key: format!("weather:{new_signature}"),
                                });
                                state.weather_last_glance_at = now_unix_u;
                            }
                        }
                        state.weather_signature = Some(new_signature);
                    }
                }
            }
        }
    }

    events
}

fn rain_onset(
    now: DateTime<Tz>,
    hourly: &[WeatherHour],
    current: WeatherBucket,
    already_key: Option<&str>,
) -> Option<(String, String, String)> {
    if current.is_rain_like() {
        return None;
    }
    let now_local = now.naive_local();
    let until = now_local + Duration::minutes(90);
    let mut earliest: Option<(NaiveDateTime, &WeatherHour)> = None;
    for hour in hourly {
        let Ok(at) = NaiveDateTime::parse_from_str(&hour.time, "%Y-%m-%dT%H:%M") else {
            continue;
        };
        if at <= now_local || at > until {
            continue;
        }
        if !(hour.bucket.is_rain_like() || hour.precip_chance >= 60) {
            continue;
        }
        if earliest.map(|(time, _)| at < time).unwrap_or(true) {
            earliest = Some((at, hour));
        }
    }
    let (at, hour) = earliest?;
    let time_label = at.format("%H:%M").to_string();
    let dedupe_key = format!("rain:{}:{}", at.format("%Y-%m-%d"), time_label);
    if already_key == Some(dedupe_key.as_str()) {
        return None;
    }
    let icon = if hour.bucket.is_rain_like() {
        hour.bucket.icon().to_string()
    } else {
        "rain".to_string()
    };
    Some((time_label, dedupe_key, icon))
}

fn capitalize(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::weather::{WeatherData, WeatherHour};
    use crate::widgets::{
        EnabledWidgets, PrayerMethod, WeatherBucket, WidgetLocation, WidgetsConfig,
    };
    use chrono::TimeZone;
    use std::fs;

    fn tz() -> Tz {
        "Asia/Jakarta".parse().unwrap()
    }

    fn local_at(
        year: i32,
        month: u32,
        day: u32,
        hour: u32,
        minute: u32,
        second: u32,
    ) -> DateTime<Tz> {
        tz().with_ymd_and_hms(year, month, day, hour, minute, second)
            .single()
            .unwrap()
    }

    fn time(value: &str) -> NaiveTime {
        NaiveTime::parse_from_str(value, "%H:%M").unwrap()
    }

    fn jakarta_config(prayer: bool, weather: bool) -> WidgetsConfig {
        WidgetsConfig {
            enabled: EnabledWidgets {
                prayer,
                weather,
                ..EnabledWidgets::default()
            },
            location: Some(WidgetLocation {
                label: "Jakarta".to_string(),
                latitude: -6.2088,
                longitude: 106.8456,
                timezone: "Asia/Jakarta".to_string(),
            }),
            prayer_method: PrayerMethod::Kemenag,
            prayer_lead_minutes: 15,
            weather_glances: true,
            quiet_hours: QuietHours {
                enabled: false,
                start: "22:00".to_string(),
                end: "06:00".to_string(),
            },
            world_clocks: Vec::new(),
            ..WidgetsConfig::default()
        }
    }

    fn weather_cache(bucket: WeatherBucket, hourly: Vec<WeatherHour>) -> WeatherCache {
        WeatherCache {
            location_key: "dummy".to_string(),
            fetched_at: 1_000,
            data: WeatherData {
                temperature_c: 28.4,
                bucket,
                high_c: 31.0,
                low_c: 24.0,
                precip_chance: None,
                hourly,
            },
        }
    }

    fn cache_matching(location: &WidgetLocation, bucket: WeatherBucket, hourly: Vec<WeatherHour>) -> WeatherCache {
        let mut cache = weather_cache(bucket, hourly);
        cache.location_key = crate::widgets::weather::location_key(location);
        cache
    }

    #[test]
    fn detects_quiet_hours_including_wrap() {
        let night = QuietHours {
            enabled: true,
            start: "22:00".to_string(),
            end: "06:00".to_string(),
        };
        assert!(is_quiet_now(time("23:30"), &night));
        assert!(is_quiet_now(time("05:59"), &night));
        assert!(!is_quiet_now(time("06:00"), &night));
        assert!(!is_quiet_now(time("12:00"), &night));

        let disabled = QuietHours {
            enabled: false,
            ..night.clone()
        };
        assert!(!is_quiet_now(time("23:30"), &disabled));

        let daytime = QuietHours {
            enabled: true,
            start: "09:00".to_string(),
            end: "17:00".to_string(),
        };
        assert!(is_quiet_now(time("12:00"), &daytime));
        assert!(!is_quiet_now(time("18:00"), &daytime));
    }

    #[test]
    fn resets_daily_glance_state_on_new_day() {
        let mut state = GlanceState {
            prayer_date: Some("2026-12-15".to_string()),
            prayer_name: Some("Maghrib".to_string()),
            weather_signature: Some("2026-12-15:evening:clear".to_string()),
            weather_last_glance_at: 1234,
            weather_rain_key: Some("rain:2026-12-15:18:00".to_string()),
            updated_date: Some("2026-12-15".to_string()),
        };
        state.reset_if_new_day("2026-12-15");
        assert_eq!(state.prayer_name.as_deref(), Some("Maghrib"));

        state.reset_if_new_day("2026-12-16");
        assert_eq!(state.prayer_date, None);
        assert_eq!(state.prayer_name, None);
        assert_eq!(state.weather_signature, None);
        assert_eq!(state.weather_last_glance_at, 0);
        assert_eq!(state.weather_rain_key, None);
        assert_eq!(state.updated_date.as_deref(), Some("2026-12-16"));
    }

    #[test]
    fn emits_prayer_glance_once_within_lead_window() {
        let config = jakarta_config(true, false);
        let mut state = GlanceState::default();
        let events = evaluate_glances(&config, local_at(2026, 12, 15, 17, 48, 0), &mut state, None, false);
        assert_eq!(events.len(), 1);
        let event = &events[0];
        assert_eq!(event.widget_id, "prayer");
        assert_eq!(event.icon, "prayer");
        assert_eq!(event.label, "Maghrib 18:02");
        assert_eq!(event.value, "14m");
        assert_eq!(event.accent, "var(--accent)");
        assert_eq!(event.dedupe_key, "prayer:2026-12-15:Maghrib");

        let second = evaluate_glances(&config, local_at(2026, 12, 15, 17, 49, 0), &mut state, None, false);
        assert!(second.is_empty());

        let too_early = evaluate_glances(&config, local_at(2026, 12, 15, 17, 30, 0), &mut GlanceState::default(), None, false);
        assert!(too_early.is_empty());

        let five = evaluate_glances(&config, local_at(2026, 12, 15, 17, 57, 0), &mut GlanceState::default(), None, false);
        assert_eq!(five[0].value, "5m");

        let now = evaluate_glances(&config, local_at(2026, 12, 15, 18, 1, 45), &mut GlanceState::default(), None, false);
        assert_eq!(now[0].value, "now");
    }

    #[test]
    fn quiet_hours_suppress_prayer_without_marking_state() {
        let mut config = jakarta_config(true, false);
        config.quiet_hours = QuietHours {
            enabled: true,
            start: "16:00".to_string(),
            end: "18:00".to_string(),
        };
        let mut state = GlanceState::default();
        let events = evaluate_glances(&config, local_at(2026, 12, 15, 17, 48, 0), &mut state, None, false);
        assert!(events.is_empty());
        assert_eq!(state.prayer_name, None);
    }

    #[test]
    fn emits_weather_change_glance() {
        let config = jakarta_config(false, true);
        let location = config.location.as_ref().unwrap();
        let now = local_at(2026, 12, 15, 13, 0, 0);
        let cache = cache_matching(location, WeatherBucket::Rain, Vec::new());
        let mut state = GlanceState {
            weather_signature: Some("2026-12-15:morning:clear".to_string()),
            updated_date: Some("2026-12-15".to_string()),
            ..GlanceState::default()
        };

        let events = evaluate_glances(&config, now, &mut state, Some(&cache), false);
        assert_eq!(events.len(), 1);
        let event = &events[0];
        assert_eq!(event.widget_id, "weather");
        assert_eq!(event.icon, "rain");
        assert_eq!(event.label, "Midday rain");
        assert_eq!(event.value, "28°");
        assert_eq!(event.accent, "var(--accent)");
        assert_eq!(event.dedupe_key, "weather:2026-12-15:midday:rain");
        assert_eq!(state.weather_signature.as_deref(), Some("2026-12-15:midday:rain"));
        assert_eq!(state.weather_last_glance_at, now.timestamp() as u64);

        let second = evaluate_glances(&config, now, &mut state, Some(&cache), false);
        assert!(second.is_empty());

        let mut recent = GlanceState {
            weather_signature: Some("2026-12-15:morning:clear".to_string()),
            weather_last_glance_at: (now.timestamp() - 3600) as u64,
            updated_date: Some("2026-12-15".to_string()),
            ..GlanceState::default()
        };
        let suppressed = evaluate_glances(&config, now, &mut recent, Some(&cache), false);
        assert!(suppressed.is_empty());
        assert_eq!(recent.weather_signature.as_deref(), Some("2026-12-15:midday:rain"));
    }

    #[test]
    fn emits_rain_onset_glance_once() {
        let config = jakarta_config(false, true);
        let location = config.location.as_ref().unwrap();
        let now = local_at(2026, 12, 15, 12, 0, 0);
        let hourly = vec![WeatherHour {
            time: "2026-12-15T13:00".to_string(),
            bucket: WeatherBucket::Rain,
            precip_chance: 40,
        }];
        let cache = cache_matching(location, WeatherBucket::Clear, hourly.clone());
        let mut state = GlanceState {
            updated_date: Some("2026-12-15".to_string()),
            ..GlanceState::default()
        };
        let events = evaluate_glances(&config, now, &mut state, Some(&cache), false);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].label, "Rain soon");
        assert_eq!(events[0].value, "13:00");
        assert_eq!(events[0].icon, "rain");
        assert_eq!(events[0].accent, "var(--status-amber)");
        assert_eq!(events[0].dedupe_key, "rain:2026-12-15:13:00");
        assert_eq!(state.weather_rain_key.as_deref(), Some("rain:2026-12-15:13:00"));

        let mut already = GlanceState {
            updated_date: Some("2026-12-15".to_string()),
            weather_rain_key: Some("rain:2026-12-15:13:00".to_string()),
            ..GlanceState::default()
        };
        assert!(evaluate_glances(&config, now, &mut already, Some(&cache), false).is_empty());

        let prob_hourly = vec![WeatherHour {
            time: "2026-12-15T13:00".to_string(),
            bucket: WeatherBucket::PartlyCloudy,
            precip_chance: 70,
        }];
        let prob_cache = cache_matching(location, WeatherBucket::Clear, prob_hourly);
        let prob_state = &mut GlanceState {
            updated_date: Some("2026-12-15".to_string()),
            ..GlanceState::default()
        };
        assert_eq!(
            evaluate_glances(&config, now, prob_state, Some(&prob_cache), false).len(),
            1
        );

        let wet_cache = cache_matching(location, WeatherBucket::Rain, hourly.clone());
        let mut wet_state = GlanceState {
            updated_date: Some("2026-12-15".to_string()),
            ..GlanceState::default()
        };
        assert!(evaluate_glances(&config, now, &mut wet_state, Some(&wet_cache), false).is_empty());

        let far_hourly = vec![WeatherHour {
            time: "2026-12-15T14:00".to_string(),
            bucket: WeatherBucket::Rain,
            precip_chance: 90,
        }];
        let far_cache = cache_matching(location, WeatherBucket::Clear, far_hourly);
        let mut far_state = GlanceState {
            updated_date: Some("2026-12-15".to_string()),
            ..GlanceState::default()
        };
        assert!(evaluate_glances(&config, now, &mut far_state, Some(&far_cache), false).is_empty());
    }

    #[test]
    fn stale_and_quiet_hours_weather_behaviour() {
        let mut config = jakarta_config(false, true);
        let location = config.location.as_ref().unwrap();
        let now = local_at(2026, 12, 15, 13, 0, 0);
        let cache = cache_matching(location, WeatherBucket::Rain, Vec::new());
        let mut stale_state = GlanceState {
            weather_signature: Some("2026-12-15:morning:clear".to_string()),
            updated_date: Some("2026-12-15".to_string()),
            ..GlanceState::default()
        };
        assert!(evaluate_glances(&config, now, &mut stale_state, Some(&cache), true).is_empty());
        assert_eq!(
            stale_state.weather_signature.as_deref(),
            Some("2026-12-15:morning:clear")
        );

        config.quiet_hours = QuietHours {
            enabled: true,
            start: "12:00".to_string(),
            end: "14:00".to_string(),
        };
        let mut quiet_state = GlanceState {
            weather_signature: Some("2026-12-15:morning:clear".to_string()),
            updated_date: Some("2026-12-15".to_string()),
            ..GlanceState::default()
        };
        assert!(evaluate_glances(&config, now, &mut quiet_state, Some(&cache), false).is_empty());
        assert_eq!(
            quiet_state.weather_signature.as_deref(),
            Some("2026-12-15:midday:rain")
        );
    }

    #[test]
    fn rain_onset_takes_precedence_over_change_glance() {
        let config = jakarta_config(false, true);
        let location = config.location.as_ref().unwrap();
        let now = local_at(2026, 12, 15, 12, 0, 0);
        let hourly = vec![WeatherHour {
            time: "2026-12-15T13:00".to_string(),
            bucket: WeatherBucket::Rain,
            precip_chance: 40,
        }];
        let cache = cache_matching(location, WeatherBucket::Clear, hourly);
        let mut state = GlanceState {
            weather_signature: Some("2026-12-15:morning:clear".to_string()),
            updated_date: Some("2026-12-15".to_string()),
            ..GlanceState::default()
        };
        let events = evaluate_glances(&config, now, &mut state, Some(&cache), false);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].label, "Rain soon");
    }

    #[test]
    fn resets_glance_fields_for_config_changes() {
        let mut state = GlanceState {
            prayer_date: Some("2026-12-15".to_string()),
            prayer_name: Some("Maghrib".to_string()),
            weather_signature: Some("2026-12-15:midday:rain".to_string()),
            weather_last_glance_at: 99,
            weather_rain_key: Some("rain:2026-12-15:13:00".to_string()),
            updated_date: Some("2026-12-15".to_string()),
        };
        assert!(reset_for_config_change(&mut state, true, true, true));
        assert_eq!(state.prayer_date, None);
        assert_eq!(state.prayer_name, None);
        assert_eq!(state.weather_signature, None);
        assert_eq!(state.weather_last_glance_at, 0);
        assert_eq!(state.weather_rain_key, None);
        assert_eq!(state.updated_date.as_deref(), Some("2026-12-15"));
        assert!(!reset_for_config_change(&mut state, true, true, true));

        let mut prayer = GlanceState {
            prayer_date: Some("2026-12-15".to_string()),
            prayer_name: Some("Isha".to_string()),
            weather_signature: Some("2026-12-15:evening:clear".to_string()),
            weather_last_glance_at: 55,
            weather_rain_key: Some("rain:2026-12-15:18:00".to_string()),
            updated_date: Some("2026-12-15".to_string()),
        };
        assert!(reset_for_config_change(&mut prayer, false, false, true));
        assert_eq!(prayer.prayer_name.as_deref(), Some("Isha"));
        assert_eq!(prayer.weather_signature, None);
        assert_eq!(prayer.weather_rain_key, None);
        assert_eq!(prayer.weather_last_glance_at, 0);
        assert!(!reset_for_config_change(&mut prayer, false, false, true));
    }

    #[test]
    fn glance_state_roundtrips_and_handles_corruption() {
        let dir = std::env::temp_dir().join(format!("notch-glance-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("widgets-state.json");
        let state = GlanceState {
            prayer_date: Some("2026-12-15".to_string()),
            prayer_name: Some("Maghrib".to_string()),
            weather_signature: Some("2026-12-15:midday:rain".to_string()),
            weather_last_glance_at: 42,
            weather_rain_key: Some("rain:2026-12-15:13:00".to_string()),
            updated_date: Some("2026-12-15".to_string()),
        };
        save_glance_state(&path, &state).unwrap();
        assert_eq!(load_glance_state(&path), state);

        fs::write(&path, "not json").unwrap();
        assert_eq!(load_glance_state(&path), GlanceState::default());
        assert_eq!(load_glance_state(&dir.join("missing.json")), GlanceState::default());

        let _ = fs::remove_dir_all(&dir);
    }
}
