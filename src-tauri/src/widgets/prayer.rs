use crate::widgets::PrayerMethod;
use chrono::{
    DateTime, Datelike, Duration, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, Offset,
    TimeZone,
};
use chrono_tz::Tz;
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PrayerSlot {
    pub name: &'static str,
    pub time: String,
    pub unix: i64,
}

impl PrayerMethod {
    pub fn angles(self) -> (f64, f64) {
        match self {
            Self::Kemenag => (20.0, 18.0),
            Self::Mwl => (18.0, 17.0),
            Self::Isna => (15.0, 15.0),
            Self::UmmAlQura => (18.5, 18.5),
        }
    }

    pub fn isha_interval_minutes(self) -> Option<u32> {
        match self {
            Self::UmmAlQura => Some(90),
            _ => None,
        }
    }
}

pub fn day_slots(
    date: NaiveDate,
    latitude: f64,
    longitude: f64,
    tz: Tz,
    method: PrayerMethod,
) -> Option<Vec<PrayerSlot>> {
    if !latitude.is_finite() || !longitude.is_finite() {
        return None;
    }
    let (decl, eqtime) = solar_terms(date);
    let offset_minutes = local_offset_minutes(date, tz)?;
    let noon = 720.0 - 4.0 * longitude - eqtime + offset_minutes as f64;
    let (fajr_angle, isha_angle) = method.angles();
    let maghrib_zenith = 90.833;

    let fajr = noon - 4.0 * hour_angle(90.0 + fajr_angle, latitude, decl)?;
    let asr_altitude = (1.0 / (1.0 + (latitude - decl).abs().to_radians().tan()))
        .atan()
        .to_degrees();
    let asr = noon + 4.0 * hour_angle(90.0 - asr_altitude, latitude, decl)?;
    let maghrib = noon + 4.0 * hour_angle(maghrib_zenith, latitude, decl)?;
    let isha = match method.isha_interval_minutes() {
        Some(interval) => maghrib + interval as f64,
        None => noon + 4.0 * hour_angle(90.0 + isha_angle, latitude, decl)?,
    };

    let raw = [
        ("Fajr", fajr),
        ("Dhuhr", noon),
        ("Asr", asr),
        ("Maghrib", maghrib),
        ("Isha", isha),
    ];
    let mut slots = Vec::with_capacity(raw.len());
    for (name, minutes) in raw {
        if !minutes.is_finite() {
            return None;
        }
        let total_minutes = minutes.round() as i64;
        let naive = NaiveDateTime::new(date, NaiveTime::MIN) + Duration::minutes(total_minutes);
        let localized = match tz.from_local_datetime(&naive) {
            LocalResult::Single(dt) => dt,
            LocalResult::Ambiguous(earliest, _) => earliest,
            LocalResult::None => return None,
        };
        slots.push(PrayerSlot {
            name,
            time: naive.format("%H:%M").to_string(),
            unix: localized.timestamp(),
        });
    }
    Some(slots)
}

pub fn next_prayer(
    now: DateTime<Tz>,
    latitude: f64,
    longitude: f64,
    method: PrayerMethod,
) -> Option<(PrayerSlot, i64)> {
    let tz = now.timezone();
    let date = now.date_naive();
    let now_unix = now.timestamp();

    if let Some(slots) = day_slots(date, latitude, longitude, tz, method) {
        if let Some(slot) = slots.into_iter().find(|slot| slot.unix > now_unix) {
            let minutes = ((slot.unix - now_unix + 59) / 60).max(0);
            return Some((slot, minutes));
        }
    }

    let tomorrow = date.succ_opt()?;
    let slots = day_slots(tomorrow, latitude, longitude, tz, method)?;
    let slot = slots.into_iter().next()?;
    let minutes = ((slot.unix - now_unix + 59) / 60).max(0);
    Some((slot, minutes))
}

fn local_offset_minutes(date: NaiveDate, tz: Tz) -> Option<i32> {
    let local = tz
        .with_ymd_and_hms(date.year(), date.month(), date.day(), 12, 0, 0)
        .single()?;
    Some(local.offset().fix().local_minus_utc() / 60)
}

fn solar_terms(date: NaiveDate) -> (f64, f64) {
    let year = date.year() as f64;
    let month = date.month() as f64;
    let day = date.day() as f64;
    let jd = 367.0 * year
        - ((7.0 * (year + ((month + 9.0) / 12.0).floor())) / 4.0).floor()
        + ((275.0 * month) / 9.0).floor()
        + day
        + 1721013.5;
    let t = (jd - 2451545.0) / 36525.0;
    let l0 = (280.46646 + t * (36000.76983 + t * 0.0003032)).rem_euclid(360.0);
    let m = 357.52911 + t * (35999.05029 - t * 0.0001537);
    let e = 0.016708634 - t * (0.000042037 + t * 0.0000001267);
    let m_rad = m.to_radians();
    let c = m_rad.sin() * (1.914602 - t * (0.004817 + t * 0.000014))
        + (2.0 * m_rad).sin() * (0.019993 - t * 0.000101)
        + (3.0 * m_rad).sin() * 0.000289;
    let true_long = l0 + c;
    let omega = 125.04 - 1934.136 * t;
    let app_long = true_long - 0.00569 - 0.00478 * omega.to_radians().sin();
    let eps0 =
        23.0 + (26.0 + (21.448 - t * (46.815 + t * (0.00059 - t * 0.001813))) / 60.0) / 60.0;
    let eps = eps0 + 0.00256 * omega.to_radians().cos();
    let decl = (eps.to_radians().sin() * app_long.to_radians().sin())
        .asin()
        .to_degrees();
    let l0_rad = l0.to_radians();
    let y = (eps.to_radians() / 2.0).tan().powi(2);
    let eqtime = 4.0
        * (y * (2.0 * l0_rad).sin()
            - 2.0 * e * m_rad.sin()
            + 4.0 * e * y * m_rad.sin() * (2.0 * l0_rad).cos()
            - 0.5 * y * y * (4.0 * l0_rad).sin()
            - 1.25 * e * e * (2.0 * m_rad).sin())
        .to_degrees();
    (decl, eqtime)
}

fn hour_angle(zenith: f64, latitude: f64, declination: f64) -> Option<f64> {
    let lat = latitude.to_radians();
    let decl = declination.to_radians();
    let denominator = lat.cos() * decl.cos();
    if denominator.abs() < 1e-9 {
        return None;
    }
    let cos_ha = (zenith.to_radians().cos() - lat.sin() * decl.sin()) / denominator;
    if !cos_ha.is_finite() || !(-1.0..=1.0).contains(&cos_ha) {
        return None;
    }
    Some(cos_ha.acos().to_degrees())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::PrayerMethod;
    use chrono::TimeZone;

    const JAKARTA_LAT: f64 = -6.2088;
    const JAKARTA_LON: f64 = 106.8456;

    fn minutes(value: &str) -> i64 {
        let mut parts = value.split(':');
        let hour: i64 = parts.next().unwrap().parse().unwrap();
        let minute: i64 = parts.next().unwrap().parse().unwrap();
        hour * 60 + minute
    }

    fn assert_near(actual: &str, expected: &str) {
        let diff = (minutes(actual) - minutes(expected)).abs();
        assert!(
            diff <= 1,
            "expected {expected} (+/-1 min), got {actual}"
        );
    }

    fn jakarta_tz() -> Tz {
        "Asia/Jakarta".parse().unwrap()
    }

    fn local_at(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> DateTime<Tz> {
        jakarta_tz()
            .with_ymd_and_hms(year, month, day, hour, minute, 0)
            .single()
            .unwrap()
    }

    #[test]
    fn computes_kemenag_times_for_jakarta() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let slots = day_slots(date, JAKARTA_LAT, JAKARTA_LON, jakarta_tz(), PrayerMethod::Kemenag)
            .expect("slots");
        let names: Vec<&str> = slots.iter().map(|slot| slot.name).collect();
        assert_eq!(names, vec!["Fajr", "Dhuhr", "Asr", "Maghrib", "Isha"]);
        assert_near(&slots[0].time, "04:08");
        assert_near(&slots[1].time, "11:48");
        assert_near(&slots[2].time, "15:15");
        assert_near(&slots[3].time, "18:02");
        assert_near(&slots[4].time, "19:18");
    }

    #[test]
    fn computes_mwl_angles() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let slots = day_slots(date, JAKARTA_LAT, JAKARTA_LON, jakarta_tz(), PrayerMethod::Mwl)
            .expect("slots");
        assert_near(&slots[0].time, "04:17");
        assert_near(&slots[4].time, "19:14");
    }

    #[test]
    fn umm_al_qura_uses_ninety_minute_isha_interval() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let slots = day_slots(
            date,
            JAKARTA_LAT,
            JAKARTA_LON,
            jakarta_tz(),
            PrayerMethod::UmmAlQura,
        )
        .expect("slots");
        let maghrib = minutes(&slots[3].time);
        let isha = minutes(&slots[4].time);
        assert_eq!(isha - maghrib, 90);
    }

    #[test]
    fn next_prayer_handles_evening_and_rollover() {
        let (slot, in_minutes) = next_prayer(
            local_at(2026, 12, 15, 17, 48),
            JAKARTA_LAT,
            JAKARTA_LON,
            PrayerMethod::Kemenag,
        )
        .unwrap();
        assert_eq!(slot.name, "Maghrib");
        assert_near(&slot.time, "18:02");
        assert_eq!(in_minutes, 14);

        let (slot, in_minutes) = next_prayer(
            local_at(2026, 12, 15, 20, 0),
            JAKARTA_LAT,
            JAKARTA_LON,
            PrayerMethod::Kemenag,
        )
        .unwrap();
        assert_eq!(slot.name, "Fajr");
        assert!(slot.time.starts_with("04:0"), "got {}", slot.time);
        assert!((485..=491).contains(&in_minutes), "got {in_minutes}");

        let (slot, in_minutes) = next_prayer(
            local_at(2026, 12, 15, 3, 0),
            JAKARTA_LAT,
            JAKARTA_LON,
            PrayerMethod::Kemenag,
        )
        .unwrap();
        assert_eq!(slot.name, "Fajr");
        assert!((65..=71).contains(&in_minutes), "got {in_minutes}");
    }

    #[test]
    fn polar_latitude_returns_none() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        let tz: Tz = "Europe/Oslo".parse().unwrap();
        let result = day_slots(date, 69.6492, 18.9553, tz, PrayerMethod::Kemenag);
        assert!(result.is_none());
    }
}
