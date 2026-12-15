use crate::widgets::{LocationResult, WeatherBucket, WidgetLocation};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WeatherHour {
    pub time: String,
    pub bucket: WeatherBucket,
    pub precip_chance: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WeatherData {
    pub temperature_c: f64,
    pub bucket: WeatherBucket,
    pub high_c: f64,
    pub low_c: f64,
    pub precip_chance: Option<u8>,
    pub hourly: Vec<WeatherHour>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WeatherCache {
    pub location_key: String,
    pub fetched_at: u64,
    pub data: WeatherData,
}

#[derive(Debug, Deserialize)]
struct ForecastResponse {
    current: CurrentWeather,
    hourly: HourlyWeather,
    daily: DailyWeather,
}

#[derive(Debug, Deserialize)]
struct CurrentWeather {
    temperature_2m: f64,
    weather_code: u32,
}

#[derive(Debug, Deserialize)]
struct HourlyWeather {
    time: Vec<String>,
    weather_code: Vec<u32>,
    precipitation_probability: Vec<Option<f64>>,
}

#[derive(Debug, Deserialize)]
struct DailyWeather {
    temperature_2m_max: Vec<Option<f64>>,
    temperature_2m_min: Vec<Option<f64>>,
    precipitation_probability_max: Vec<Option<f64>>,
}

#[derive(Debug, Deserialize)]
struct GeocodingResponse {
    results: Option<Vec<GeocodingItem>>,
}

#[derive(Debug, Deserialize)]
struct GeocodingItem {
    name: Option<String>,
    admin1: Option<String>,
    country: Option<String>,
    latitude: Option<f64>,
    longitude: Option<f64>,
    timezone: Option<String>,
}

pub fn bucket_from_wmo(code: u32) -> WeatherBucket {
    match code {
        0 => WeatherBucket::Clear,
        1 | 2 => WeatherBucket::PartlyCloudy,
        3 => WeatherBucket::Cloudy,
        45 | 48 => WeatherBucket::Fog,
        51 | 53 | 55 | 56 | 57 => WeatherBucket::Drizzle,
        61 | 63 | 65 | 66 | 67 | 80 | 81 | 82 => WeatherBucket::Rain,
        71 | 73 | 75 | 77 | 85 | 86 => WeatherBucket::Snow,
        95 | 96 | 99 => WeatherBucket::Thunderstorm,
        _ => WeatherBucket::Cloudy,
    }
}

pub fn parse_forecast(raw: &str) -> Result<WeatherData, String> {
    let parsed: ForecastResponse =
        serde_json::from_str(raw).map_err(|_| "Couldn't parse weather data".to_string())?;
    let high_c = parsed
        .daily
        .temperature_2m_max
        .first()
        .copied()
        .flatten()
        .ok_or_else(|| "Missing daily forecast".to_string())?;
    let low_c = parsed
        .daily
        .temperature_2m_min
        .first()
        .copied()
        .flatten()
        .ok_or_else(|| "Missing daily forecast".to_string())?;
    let precip_chance = parsed
        .daily
        .precipitation_probability_max
        .first()
        .copied()
        .flatten()
        .map(|value| value.clamp(0.0, 100.0) as u8);

    let mut hourly = Vec::with_capacity(parsed.hourly.time.len());
    for (index, time) in parsed.hourly.time.iter().enumerate() {
        let code = parsed
            .hourly
            .weather_code
            .get(index)
            .copied()
            .unwrap_or(3);
        let precip = parsed
            .hourly
            .precipitation_probability
            .get(index)
            .copied()
            .flatten()
            .unwrap_or(0.0)
            .clamp(0.0, 100.0) as u8;
        hourly.push(WeatherHour {
            time: time.clone(),
            bucket: bucket_from_wmo(code),
            precip_chance: precip,
        });
    }

    Ok(WeatherData {
        temperature_c: parsed.current.temperature_2m,
        bucket: bucket_from_wmo(parsed.current.weather_code),
        high_c,
        low_c,
        precip_chance,
        hourly,
    })
}

pub fn parse_geocoding(raw: &str) -> Vec<LocationResult> {
    let Ok(parsed) = serde_json::from_str::<GeocodingResponse>(raw) else {
        return Vec::new();
    };
    parsed
        .results
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| {
            let name = item.name?;
            let latitude = item.latitude?;
            let longitude = item.longitude?;
            let admin = item.admin1.filter(|value| !value.trim().is_empty());
            let country = item.country.filter(|value| !value.trim().is_empty());
            let label = match admin {
                Some(admin) if !admin.eq_ignore_ascii_case(&name) => format!("{name}, {admin}"),
                _ => match country {
                    Some(country) => format!("{name}, {country}"),
                    None => name,
                },
            };
            Some(LocationResult {
                label,
                latitude,
                longitude,
                timezone: item.timezone.unwrap_or_default(),
            })
        })
        .collect()
}

pub fn location_key(location: &WidgetLocation) -> String {
    format!(
        "{:.2},{:.2}",
        location.latitude, location.longitude
    )
}

pub fn load_cache(path: &Path, location: &WidgetLocation) -> Option<WeatherCache> {
    let raw = fs::read_to_string(path).ok()?;
    let cache: WeatherCache = serde_json::from_str(&raw).ok()?;
    if cache.location_key != location_key(location) {
        return None;
    }
    Some(cache)
}

pub fn save_cache(path: &Path, cache: &WeatherCache) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(cache).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

pub async fn fetch_forecast(
    client: &reqwest::Client,
    location: &WidgetLocation,
) -> Result<WeatherData, String> {
    let response = client
        .get("https://api.open-meteo.com/v1/forecast")
        .query(&[
            ("latitude", location.latitude.to_string()),
            ("longitude", location.longitude.to_string()),
            (
                "current",
                "temperature_2m,weather_code".to_string(),
            ),
            (
                "hourly",
                "temperature_2m,weather_code,precipitation_probability".to_string(),
            ),
            (
                "daily",
                "temperature_2m_max,temperature_2m_min,precipitation_probability_max".to_string(),
            ),
            ("timezone", "auto".to_string()),
            ("forecast_days", "1".to_string()),
        ])
        .send()
        .await
        .map_err(|_| "Couldn't load weather data".to_string())?;
    if !response.status().is_success() {
        return Err("Couldn't load weather data".to_string());
    }
    let body = response
        .text()
        .await
        .map_err(|_| "Couldn't load weather data".to_string())?;
    parse_forecast(&body)
}

pub async fn search_locations(query: &str) -> Result<Vec<LocationResult>, String> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
        .map_err(|_| "Couldn't search locations".to_string())?;
    let response = client
        .get("https://geocoding-api.open-meteo.com/v1/search")
        .query(&[
            ("name", trimmed.to_string()),
            ("count", "6".to_string()),
            ("language", "en".to_string()),
            ("format", "json".to_string()),
        ])
        .send()
        .await
        .map_err(|_| "Couldn't search locations".to_string())?;
    if !response.status().is_success() {
        return Err("Couldn't search locations".to_string());
    }
    let body = response
        .text()
        .await
        .map_err(|_| "Couldn't search locations".to_string())?;
    Ok(parse_geocoding(&body))
}

pub fn is_stale(fetched_at: u64, now_unix: u64) -> bool {
    now_unix.saturating_sub(fetched_at) > 45 * 60
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const FIXTURE: &str = r#"{
        "current": {"temperature_2m": 28.4, "weather_code": 2},
        "hourly": {
            "time": ["2026-12-15T13:00", "2026-12-15T14:00"],
            "weather_code": [2, 61],
            "precipitation_probability": [40, 80]
        },
        "daily": {
            "temperature_2m_max": [31.2],
            "temperature_2m_min": [24.1],
            "precipitation_probability_max": [80]
        }
    }"#;

    fn sample_location() -> WidgetLocation {
        WidgetLocation {
            label: "Jakarta".to_string(),
            latitude: -6.2088,
            longitude: 106.8456,
            timezone: "Asia/Jakarta".to_string(),
        }
    }

    #[test]
    fn maps_wmo_codes_to_buckets() {
        let cases = [
            (0, WeatherBucket::Clear),
            (1, WeatherBucket::PartlyCloudy),
            (2, WeatherBucket::PartlyCloudy),
            (3, WeatherBucket::Cloudy),
            (45, WeatherBucket::Fog),
            (48, WeatherBucket::Fog),
            (53, WeatherBucket::Drizzle),
            (63, WeatherBucket::Rain),
            (81, WeatherBucket::Rain),
            (75, WeatherBucket::Snow),
            (86, WeatherBucket::Snow),
            (95, WeatherBucket::Thunderstorm),
            (99, WeatherBucket::Thunderstorm),
        ];
        for (code, expected) in cases {
            assert_eq!(bucket_from_wmo(code), expected, "code {code}");
        }
    }

    #[test]
    fn parses_forecast_and_rejects_malformed() {
        let data = parse_forecast(FIXTURE).unwrap();
        assert_eq!(data.temperature_c, 28.4);
        assert_eq!(data.bucket, WeatherBucket::PartlyCloudy);
        assert_eq!(data.high_c, 31.2);
        assert_eq!(data.low_c, 24.1);
        assert_eq!(data.precip_chance, Some(80));
        assert_eq!(data.hourly.len(), 2);
        assert_eq!(data.hourly[1].time, "2026-12-15T14:00");
        assert_eq!(data.hourly[1].bucket, WeatherBucket::Rain);
        assert_eq!(data.hourly[1].precip_chance, 80);

        assert!(parse_forecast("not json").is_err());
        assert!(parse_forecast("{}").is_err());
    }

    #[test]
    fn parses_geocoding_results() {
        let raw = r#"{
            "results": [
                {"name":"Jakarta","admin1":"Jakarta","country":"Indonesia","latitude":-6.2088,"longitude":106.8456,"timezone":"Asia/Jakarta"},
                {"name":"Bandung","admin1":"West Java","country":"Indonesia","latitude":-6.9175,"longitude":107.6191,"timezone":"Asia/Jakarta"}
            ]
        }"#;
        let results = parse_geocoding(raw);
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].label, "Jakarta, Indonesia");
        assert_eq!(results[0].latitude, -6.2088);
        assert_eq!(results[0].longitude, 106.8456);
        assert_eq!(results[0].timezone, "Asia/Jakarta");
        assert_eq!(results[1].label, "Bandung, West Java");

        assert!(parse_geocoding("{}").is_empty());
        assert!(parse_geocoding("not json").is_empty());
    }

    #[test]
    fn cache_roundtrips_and_rejects_other_locations_or_corruption() {
        let dir = std::env::temp_dir().join(format!("notch-weather-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("weather-cache.json");
        let location = sample_location();
        let cache = WeatherCache {
            location_key: location_key(&location),
            fetched_at: 1000,
            data: parse_forecast(FIXTURE).unwrap(),
        };

        save_cache(&path, &cache).unwrap();
        assert_eq!(load_cache(&path, &location), Some(cache));

        let mut other = location.clone();
        other.latitude = 1.0;
        assert!(load_cache(&path, &other).is_none());

        fs::write(&path, "not json").unwrap();
        assert!(load_cache(&path, &location).is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_stale_cache() {
        assert!(!is_stale(1000, 1000 + 45 * 60));
        assert!(is_stale(1000, 1000 + 45 * 60 + 1));
    }
}
