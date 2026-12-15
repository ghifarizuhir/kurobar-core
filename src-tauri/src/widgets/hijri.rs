use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HijriDate {
    pub weekday: String,
    pub day: u32,
    pub month: String,
    pub year: u32,
}

pub fn to_hijri(date: NaiveDate) -> HijriDate {
    let jdn = gregorian_to_jdn(date);
    let (year, month, day) = jdn_to_islamic(jdn);
    HijriDate {
        weekday: date.format("%A").to_string(),
        day,
        month: month_name(month).to_string(),
        year,
    }
}

fn gregorian_to_jdn(date: NaiveDate) -> i64 {
    use chrono::Datelike;

    let year = date.year() as i64;
    let month = date.month() as i64;
    let day = date.day() as i64;
    let a = (14 - month) / 12;
    let y = year + 4800 - a;
    let m = month + 12 * a - 3;
    day + (153 * m + 2) / 5 + 365 * y + y / 4 - y / 100 + y / 400 - 32045
}

fn jdn_to_islamic(jdn: i64) -> (u32, u32, u32) {
    let l = jdn - 1948440 + 10632;
    let n = (l - 1) / 10631;
    let mut l = l - 10631 * n + 354;
    let j = ((10985 - l) / 5316) * ((50 * l) / 17719)
        + (l / 5670) * ((43 * l) / 15238);
    l = l - ((30 - j) / 15) * ((17719 * j) / 50) - (j / 16) * ((15238 * j) / 43) + 29;
    let month = (24 * l) / 709;
    let day = l - (709 * month) / 24;
    let year = 30 * n + j - 30;
    (year as u32, month as u32, day as u32)
}

fn month_name(month: u32) -> &'static str {
    const MONTHS: [&str; 12] = [
        "Muharram",
        "Safar",
        "Rabi al-Awwal",
        "Rabi al-Thani",
        "Jumada al-Awwal",
        "Jumada al-Thani",
        "Rajab",
        "Sha'ban",
        "Ramadan",
        "Shawwal",
        "Dhu al-Qi'dah",
        "Dhu al-Hijjah",
    ];
    MONTHS
        .get(month.saturating_sub(1) as usize)
        .copied()
        .unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_known_dates() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        assert_eq!(
            to_hijri(date),
            HijriDate {
                weekday: "Tuesday".to_string(),
                day: 5,
                month: "Rajab".to_string(),
                year: 1448,
            }
        );

        let eid = NaiveDate::from_ymd_opt(2024, 4, 10).unwrap();
        assert_eq!(
            to_hijri(eid),
            HijriDate {
                weekday: "Wednesday".to_string(),
                day: 1,
                month: "Shawwal".to_string(),
                year: 1445,
            }
        );

        let ramadan = NaiveDate::from_ymd_opt(2025, 3, 1).unwrap();
        assert_eq!(
            to_hijri(ramadan),
            HijriDate {
                weekday: "Saturday".to_string(),
                day: 1,
                month: "Ramadan".to_string(),
                year: 1446,
            }
        );
    }
}
