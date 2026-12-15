use crate::widgets::{WorldClockEntry, WorldClockView};
use chrono::{DateTime, NaiveDate, Utc};
use chrono_tz::Tz;
use std::str::FromStr;

pub fn view_clocks(
    now_utc: DateTime<Utc>,
    reference_date: NaiveDate,
    entries: &[WorldClockEntry],
) -> Vec<WorldClockView> {
    entries
        .iter()
        .filter_map(|entry| {
            let tz = Tz::from_str(&entry.timezone).ok()?;
            let local = now_utc.with_timezone(&tz);
            let day_offset = (local.date_naive() - reference_date).num_days() as i8;
            Some(WorldClockView {
                label: entry.label.clone(),
                time: local.format("%H:%M").to_string(),
                day_offset,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn entry(label: &str, timezone: &str) -> WorldClockEntry {
        WorldClockEntry {
            label: label.to_string(),
            timezone: timezone.to_string(),
        }
    }

    #[test]
    fn renders_times_and_day_offsets() {
        let now = Utc.with_ymd_and_hms(2026, 12, 15, 12, 0, 0).unwrap();
        let reference = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let views = view_clocks(
            now,
            reference,
            &[
                entry("Jakarta", "Asia/Jakarta"),
                entry("Tokyo", "Asia/Tokyo"),
                entry("Auckland", "Pacific/Auckland"),
            ],
        );
        assert_eq!(
            views,
            vec![
                WorldClockView {
                    label: "Jakarta".to_string(),
                    time: "19:00".to_string(),
                    day_offset: 0,
                },
                WorldClockView {
                    label: "Tokyo".to_string(),
                    time: "21:00".to_string(),
                    day_offset: 0,
                },
                WorldClockView {
                    label: "Auckland".to_string(),
                    time: "01:00".to_string(),
                    day_offset: 1,
                },
            ]
        );
    }

    #[test]
    fn renders_negative_day_offsets_and_skips_invalid_zones() {
        let now = Utc.with_ymd_and_hms(2026, 12, 15, 2, 0, 0).unwrap();
        let reference = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let views = view_clocks(
            now,
            reference,
            &[
                entry("Honolulu", "Pacific/Honolulu"),
                entry("Mars", "Mars/Olympus"),
                entry("Jakarta", "Asia/Jakarta"),
            ],
        );
        assert_eq!(
            views,
            vec![
                WorldClockView {
                    label: "Honolulu".to_string(),
                    time: "16:00".to_string(),
                    day_offset: -1,
                },
                WorldClockView {
                    label: "Jakarta".to_string(),
                    time: "09:00".to_string(),
                    day_offset: 0,
                },
            ]
        );
    }
}
