use chrono::DateTime;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const SUPPORTED_LEAGUES: &[(&str, &str, &str)] = &[
    ("eng.1", "PL", "Premier League"),
    ("esp.1", "LAL", "LaLiga"),
    ("uefa.champions", "UCL", "Champions League"),
    ("ita.1", "SA", "Serie A"),
    ("ger.1", "BUN", "Bundesliga"),
    ("fra.1", "L1", "Ligue 1"),
];

pub fn league_code_for(slug: &str) -> Option<&'static str> {
    SUPPORTED_LEAGUES
        .iter()
        .find(|(s, _, _)| *s == slug)
        .map(|(_, code, _)| *code)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FootballMatchView {
    pub id: String,
    pub league_code: String,
    pub status: String,
    pub minute: String,
    pub home_code: String,
    pub home_name: String,
    pub home_score: Option<u32>,
    pub away_code: String,
    pub away_name: String,
    pub away_score: Option<u32>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FootballCache {
    pub leagues_key: String,
    pub fetched_at: u64,
    pub matches: Vec<FootballMatchView>,
}

#[derive(Debug, Deserialize)]
struct EspnScoreboardResponse {
    events: Option<Vec<EspnEvent>>,
}

#[derive(Debug, Deserialize)]
struct EspnEvent {
    id: Option<String>,
    date: Option<String>,
    competitions: Option<Vec<EspnCompetition>>,
}

#[derive(Debug, Deserialize)]
struct EspnCompetition {
    competitors: Option<Vec<EspnCompetitor>>,
    status: Option<EspnStatus>,
    venue: Option<EspnVenue>,
}

#[derive(Debug, Deserialize)]
struct EspnVenue {
    #[serde(rename = "fullName")]
    full_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct EspnCompetitor {
    #[serde(rename = "homeAway")]
    home_away: Option<String>,
    score: Option<String>,
    team: Option<EspnTeam>,
}

#[derive(Debug, Deserialize)]
struct EspnTeam {
    abbreviation: Option<String>,
    #[serde(rename = "shortDisplayName")]
    short_display_name: Option<String>,
    #[serde(rename = "displayName")]
    display_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct EspnStatus {
    #[serde(rename = "displayClock")]
    display_clock: Option<String>,
    #[serde(rename = "type")]
    status_type: Option<EspnStatusType>,
}

#[derive(Debug, Deserialize)]
struct EspnStatusType {
    state: Option<String>,
    #[serde(rename = "shortDetail")]
    short_detail: Option<String>,
}

pub fn leagues_key(leagues: &[String]) -> String {
    leagues.join(",")
}

pub fn is_stale(fetched_at: u64, now_unix: u64) -> bool {
    now_unix.saturating_sub(fetched_at) >= 5 * 60
}

pub fn load_cache(path: &Path, leagues: &[String]) -> Option<FootballCache> {
    let raw = fs::read_to_string(path).ok()?;
    let cache: FootballCache = serde_json::from_str(&raw).ok()?;
    if cache.leagues_key == leagues_key(leagues) {
        Some(cache)
    } else {
        None
    }
}

pub fn save_cache(path: &Path, cache: &FootballCache) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(cache).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

fn format_kickoff(date_str: Option<&str>, tz: chrono_tz::Tz) -> String {
    let Some(raw) = date_str else {
        return "--:--".to_string();
    };
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return dt.with_timezone(&tz).format("%H:%M").to_string();
    }
    "--:--".to_string()
}

pub fn parse_espn_scoreboard(
    raw: &str,
    league_code: &str,
    tz: chrono_tz::Tz,
) -> Result<Vec<FootballMatchView>, String> {
    let parsed: EspnScoreboardResponse =
        serde_json::from_str(raw).map_err(|_| "Couldn't parse football scoreboard".to_string())?;
    let mut matches = Vec::new();
    for event in parsed.events.unwrap_or_default() {
        let Some(comp) = event.competitions.as_ref().and_then(|c| c.first()) else {
            continue;
        };
        let competitors = comp.competitors.as_deref().unwrap_or(&[]);
        let home = competitors
            .iter()
            .find(|c| c.home_away.as_deref() == Some("home"));
        let away = competitors
            .iter()
            .find(|c| c.home_away.as_deref() == Some("away"));
        let (Some(home), Some(away)) = (home, away) else {
            continue;
        };

        let home_team = home.team.as_ref();
        let away_team = away.team.as_ref();
        let home_code = home_team
            .and_then(|t| t.abbreviation.clone())
            .unwrap_or_else(|| "HOM".to_string());
        let away_code = away_team
            .and_then(|t| t.abbreviation.clone())
            .unwrap_or_else(|| "AWY".to_string());
        let home_name = home_team
            .and_then(|t| t.short_display_name.clone().or_else(|| t.display_name.clone()))
            .unwrap_or_else(|| home_code.clone());
        let away_name = away_team
            .and_then(|t| t.short_display_name.clone().or_else(|| t.display_name.clone()))
            .unwrap_or_else(|| away_code.clone());

        let state = comp
            .status
            .as_ref()
            .and_then(|s| s.status_type.as_ref())
            .and_then(|t| t.state.as_deref())
            .unwrap_or("pre");

        let (status, minute, home_score, away_score) = match state {
            "in" => {
                let clock = comp
                    .status
                    .as_ref()
                    .and_then(|s| {
                        s.status_type
                            .as_ref()
                            .and_then(|t| t.short_detail.clone())
                            .or_else(|| s.display_clock.clone())
                    })
                    .unwrap_or_else(|| "LIVE".to_string());
                (
                    "live".to_string(),
                    clock,
                    home.score.as_deref().and_then(|s| s.parse::<u32>().ok()),
                    away.score.as_deref().and_then(|s| s.parse::<u32>().ok()),
                )
            }
            "post" => (
                "finished".to_string(),
                "FT".to_string(),
                home.score.as_deref().and_then(|s| s.parse::<u32>().ok()),
                away.score.as_deref().and_then(|s| s.parse::<u32>().ok()),
            ),
            _ => (
                "upcoming".to_string(),
                format_kickoff(event.date.as_deref(), tz),
                None,
                None,
            ),
        };

        let detail = comp
            .venue
            .as_ref()
            .and_then(|v| v.full_name.clone())
            .unwrap_or_else(|| league_code.to_string());

        matches.push(FootballMatchView {
            id: event
                .id
                .unwrap_or_else(|| format!("{league_code}-{home_code}-{away_code}")),
            league_code: league_code.to_string(),
            status,
            minute,
            home_code,
            home_name,
            home_score,
            away_code,
            away_name,
            away_score,
            detail,
        });
    }
    Ok(matches)
}

pub async fn fetch_scoreboard(
    client: &reqwest::Client,
    leagues: &[String],
    tz: chrono_tz::Tz,
) -> Result<Vec<FootballMatchView>, String> {
    let mut all = Vec::new();
    let mut any_ok = false;
    for slug in leagues.iter().take(3) {
        let Some(code) = league_code_for(slug) else {
            continue;
        };
        let url = format!(
            "https://site.api.espn.com/apis/site/v2/sports/soccer/{slug}/scoreboard"
        );
        if let Ok(resp) = client.get(&url).send().await {
            if resp.status().is_success() {
                if let Ok(raw) = resp.text().await {
                    if let Ok(parsed) = parse_espn_scoreboard(&raw, code, tz) {
                        any_ok = true;
                        all.extend(parsed);
                    }
                }
            }
        }
    }
    if !any_ok {
        return Err("Couldn't load football scores".to_string());
    }
    // Live matches first, then upcoming, then finished
    all.sort_by_key(|m| match m.status.as_str() {
        "live" => 0,
        "upcoming" => 1,
        _ => 2,
    });
    all.truncate(6);
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_live_upcoming_and_finished_matches() {
        let raw = r#"{
            "events": [
                {
                    "id": "101",
                    "date": "2026-12-15T19:00:00Z",
                    "competitions": [{
                        "venue": {"fullName": "Emirates Stadium"},
                        "status": {
                            "displayClock": "67'",
                            "type": {"state": "in", "shortDetail": "67'"}
                        },
                        "competitors": [
                            {"homeAway": "home", "score": "2", "team": {"abbreviation": "ARS", "shortDisplayName": "Arsenal"}},
                            {"homeAway": "away", "score": "1", "team": {"abbreviation": "MCI", "shortDisplayName": "Man City"}}
                        ]
                    }]
                },
                {
                    "id": "102",
                    "date": "2026-12-15T20:00:00Z",
                    "competitions": [{
                        "status": {"type": {"state": "pre"}},
                        "competitors": [
                            {"homeAway": "home", "team": {"abbreviation": "LIV", "shortDisplayName": "Liverpool"}},
                            {"homeAway": "away", "team": {"abbreviation": "BAY", "shortDisplayName": "Bayern"}}
                        ]
                    }]
                },
                {
                    "id": "103",
                    "date": "2026-12-15T15:00:00Z",
                    "competitions": [{
                        "status": {"type": {"state": "post"}},
                        "competitors": [
                            {"homeAway": "home", "score": "3", "team": {"abbreviation": "CHE", "shortDisplayName": "Chelsea"}},
                            {"homeAway": "away", "score": "0", "team": {"abbreviation": "EVE", "shortDisplayName": "Everton"}}
                        ]
                    }]
                }
            ]
        }"#;

        let tz: chrono_tz::Tz = "UTC".parse().unwrap();
        let matches = parse_espn_scoreboard(raw, "PL", tz).unwrap();
        assert_eq!(matches.len(), 3);

        assert_eq!(matches[0].status, "live");
        assert_eq!(matches[0].minute, "67'");
        assert_eq!(matches[0].home_code, "ARS");
        assert_eq!(matches[0].home_score, Some(2));
        assert_eq!(matches[0].away_score, Some(1));
        assert_eq!(matches[0].detail, "Emirates Stadium");

        assert_eq!(matches[1].status, "upcoming");
        assert_eq!(matches[1].minute, "20:00");
        assert_eq!(matches[1].home_score, None);

        assert_eq!(matches[2].status, "finished");
        assert_eq!(matches[2].minute, "FT");
        assert_eq!(matches[2].home_score, Some(3));
    }
}
