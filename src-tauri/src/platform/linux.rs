use super::{
    BatterySnapshot, BluetoothDevice, MediaSnapshot, OsSnapshot, PlatformProvider, VolumeSnapshot,
};
use base64::Engine;
use std::fs;
use std::path::Path;
use std::process::Command;

pub struct LinuxProvider;

impl LinuxProvider {
    pub fn new() -> Self {
        Self
    }
}

impl Default for LinuxProvider {
    fn default() -> Self {
        Self::new()
    }
}

fn run_cmd(bin: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(bin).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Extracts `org.mpris.MediaPlayer2.*` bus names from `gdbus call ... ListNames`.
pub fn parse_gdbus_mpris_names(raw: &str) -> Vec<String> {
    let mut names = Vec::new();
    for seg in raw.split('\'') {
        if seg.starts_with("org.mpris.MediaPlayer2.") {
            names.push(seg.to_string());
        }
    }
    names
}

fn extract_gvariant_str(raw: &str, key: &str) -> Option<String> {
    let needle = format!("'{key}': <");
    let start = raw.find(&needle)? + needle.len();
    let rest = &raw[start..];
    // Handle both `'value'` and `['value', ...]`
    let q_start = rest.find('\'')? + 1;
    let mut out = String::new();
    let chars: Vec<char> = rest[q_start..].chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() {
            out.push(chars[i + 1]);
            i += 2;
            continue;
        }
        if chars[i] == '\'' {
            return Some(out);
        }
        out.push(chars[i]);
        i += 1;
    }
    None
}

fn extract_gvariant_int(raw: &str, key: &str) -> Option<u64> {
    let needle = format!("'{key}': <");
    let start = raw.find(&needle)? + needle.len();
    let rest = &raw[start..];
    let end = rest.find('>')?;
    let inner = rest[..end].trim();
    inner
        .split_whitespace()
        .last()
        .and_then(|num| num.parse::<i64>().ok())
        .map(|n| n.max(0) as u64)
}

fn extract_gvariant_bool(raw: &str, key: &str) -> bool {
    let needle = format!("'{key}': <");
    if let Some(start) = raw.find(&needle) {
        let rest = &raw[start + needle.len()..];
        if let Some(end) = rest.find('>') {
            return rest[..end].trim() == "true";
        }
    }
    false
}

/// Parses `gdbus call ... Properties.GetAll org.mpris.MediaPlayer2.Player` output.
pub fn parse_gdbus_player_props(bus_name: &str, raw: &str) -> Option<MediaSnapshot> {
    let status = extract_gvariant_str(raw, "PlaybackStatus").unwrap_or_default();
    let title = extract_gvariant_str(raw, "xesam:title").unwrap_or_default();
    let artist = extract_gvariant_str(raw, "xesam:artist").unwrap_or_default();
    if title.is_empty() && artist.is_empty() {
        return None;
    }
    let source_app = bus_name
        .strip_prefix("org.mpris.MediaPlayer2.")
        .and_then(|s| s.split('.').next())
        .unwrap_or("media")
        .to_string();
    let pos_us = extract_gvariant_int(raw, "Position").unwrap_or(0);
    let len_us = extract_gvariant_int(raw, "mpris:length").unwrap_or(0);
    let shuffle = extract_gvariant_bool(raw, "Shuffle");
    let loop_status = extract_gvariant_str(raw, "LoopStatus").unwrap_or_default();
    let repeat = !loop_status.is_empty() && !loop_status.eq_ignore_ascii_case("none");
    let art_url = extract_gvariant_str(raw, "mpris:artUrl")
        .map(resolve_art_url)
        .unwrap_or_default();

    Some(MediaSnapshot {
        has_media: true,
        playing: status.eq_ignore_ascii_case("playing"),
        title,
        artist,
        source_app,
        art_url,
        position_secs: pos_us / 1_000_000,
        duration_secs: len_us / 1_000_000,
        shuffle,
        repeat,
    })
}

/// Parses `wpctl get-volume @DEFAULT_AUDIO_SINK@` output, e.g. `"Volume: 0.64 [MUTED]"`.
pub fn parse_wpctl_volume(raw: &str) -> Option<VolumeSnapshot> {
    let mut percent: Option<u8> = None;
    let muted = raw.contains("[MUTED]");
    for part in raw.split_whitespace() {
        if let Ok(val) = part.parse::<f32>() {
            let pct = (val * 100.0).round().clamp(0.0, 100.0) as u8;
            percent = Some(pct);
            break;
        }
    }
    percent.map(|p| VolumeSnapshot { percent: p, muted })
}

fn resolve_art_url(raw_url: String) -> String {
    let trimmed = raw_url.trim();
    let Some(path_str) = trimmed.strip_prefix("file://") else {
        return trimmed.to_string();
    };
    let decoded = path_str.replace("%20", " ");
    let Ok(bytes) = fs::read(&decoded) else {
        return String::new();
    };
    if bytes.is_empty() || bytes.len() > 2 * 1024 * 1024 {
        return String::new();
    }
    let mime = if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
        "image/png"
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "image/webp"
    } else {
        "image/jpeg"
    };
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    format!("data:{mime};base64,{b64}")
}

/// Parses `playerctl metadata --format ...` tab-separated output:
/// `status\ttitle\tartist\tplayerName\tpositionUs\tlengthUs\tshuffle\tloop`
pub fn parse_playerctl_line(raw: &str) -> Option<MediaSnapshot> {
    let parts: Vec<&str> = raw.split('\t').collect();
    if parts.len() < 4 {
        return None;
    }
    let status = parts[0].trim();
    let title = parts[1].trim().to_string();
    let artist = parts[2].trim().to_string();
    let source_app = parts[3].trim().to_string();
    if title.is_empty() && artist.is_empty() {
        return None;
    }
    let pos_us: u64 = parts.get(4).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    let len_us: u64 = parts.get(5).and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    let shuffle = parts
        .get(6)
        .map(|s| s.trim().eq_ignore_ascii_case("on") || s.trim().eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let repeat = parts
        .get(7)
        .map(|s| !s.trim().eq_ignore_ascii_case("none") && !s.trim().is_empty())
        .unwrap_or(false);
    let art_url = parts
        .get(8)
        .map(|s| resolve_art_url(s.to_string()))
        .unwrap_or_default();

    Some(MediaSnapshot {
        has_media: true,
        playing: status.eq_ignore_ascii_case("playing"),
        title,
        artist,
        source_app,
        art_url,
        position_secs: pos_us / 1_000_000,
        duration_secs: len_us / 1_000_000,
        shuffle,
        repeat,
    })
}

pub fn parse_bluetoothctl_devices(raw: &str) -> Vec<BluetoothDevice> {
    let mut devices = Vec::new();
    for line in raw.lines() {
        // Format: "Device AA:BB:CC:DD:EE:FF Headphones"
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Device ") {
            let mut parts = rest.splitn(2, ' ');
            let _mac = parts.next();
            if let Some(name) = parts.next() {
                if !name.trim().is_empty() {
                    devices.push(BluetoothDevice {
                        name: name.trim().to_string(),
                        battery_percent: None,
                        connected: true,
                    });
                }
            }
        }
    }
    devices
}

fn read_battery() -> BatterySnapshot {
    let base = Path::new("/sys/class/power_supply");
    if let Ok(entries) = fs::read_dir(base) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("BAT") {
                let cap = fs::read_to_string(entry.path().join("capacity"))
                    .ok()
                    .and_then(|s| s.trim().parse::<u8>().ok())
                    .unwrap_or(100);
                let status = fs::read_to_string(entry.path().join("status"))
                    .unwrap_or_default()
                    .trim()
                    .to_lowercase();
                return BatterySnapshot {
                    present: true,
                    percent: cap.min(100),
                    charging: status == "charging" || status == "full",
                };
            }
        }
    }
    BatterySnapshot {
        present: false,
        percent: 100,
        charging: true,
    }
}

fn read_caps_lock() -> bool {
    if let Ok(entries) = fs::read_dir("/sys/class/leds") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if name.contains("capslock") {
                if let Ok(val) = fs::read_to_string(entry.path().join("brightness")) {
                    if val.trim() == "1" {
                        return true;
                    }
                }
            }
        }
    }
    if let Some(xset) = run_cmd("xset", &["q"]) {
        if let Some(idx) = xset.find("Caps Lock:") {
            let tail = &xset[idx + 10..];
            return tail.trim_start().starts_with("on");
        }
    }
    false
}

fn read_volume() -> VolumeSnapshot {
    if let Some(raw) = run_cmd("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]) {
        if let Some(v) = parse_wpctl_volume(&raw) {
            return v;
        }
    }
    VolumeSnapshot::default()
}

fn list_mpris_bus_names() -> Vec<String> {
    run_cmd(
        "gdbus",
        &[
            "call",
            "--session",
            "--dest",
            "org.freedesktop.DBus",
            "--object-path",
            "/org/freedesktop/DBus",
            "--method",
            "org.freedesktop.DBus.ListNames",
        ],
    )
    .map(|raw| parse_gdbus_mpris_names(&raw))
    .unwrap_or_default()
}

fn active_mpris_bus_and_snapshot() -> Option<(String, MediaSnapshot)> {
    let mut fallback: Option<(String, MediaSnapshot)> = None;
    for bus in list_mpris_bus_names() {
        if let Some(raw) = run_cmd(
            "gdbus",
            &[
                "call",
                "--session",
                "--dest",
                &bus,
                "--object-path",
                "/org/mpris/MediaPlayer2",
                "--method",
                "org.freedesktop.DBus.Properties.GetAll",
                "org.mpris.MediaPlayer2.Player",
            ],
        ) {
            if let Some(snap) = parse_gdbus_player_props(&bus, &raw) {
                if snap.playing {
                    return Some((bus, snap));
                }
                if fallback.is_none() {
                    fallback = Some((bus, snap));
                }
            }
        }
    }
    fallback
}

fn read_media() -> MediaSnapshot {
    let fmt = "{{status}}\t{{title}}\t{{artist}}\t{{playerName}}\t{{position}}\t{{mpris:length}}\t{{shuffle}}\t{{loop}}\t{{mpris:artUrl}}";
    if let Some(raw) = run_cmd("playerctl", &["metadata", "--format", fmt]) {
        if let Some(m) = parse_playerctl_line(&raw) {
            return m;
        }
    }
    if let Some((_bus, snap)) = active_mpris_bus_and_snapshot() {
        return snap;
    }
    MediaSnapshot::default()
}

fn read_bluetooth() -> Vec<BluetoothDevice> {
    if let Some(raw) = run_cmd("bluetoothctl", &["devices", "Connected"]) {
        return parse_bluetoothctl_devices(&raw);
    }
    Vec::new()
}

fn is_kurobar_window_class(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    lower.contains("kurobar") || lower.contains("notch-mvp")
}

fn is_hub_window_title(title: &str) -> bool {
    title.trim() == "KuroBar"
}

fn is_ignored_kurobar_x11_window(props: &str) -> bool {
    if !is_kurobar_window_class(props) {
        return false;
    }
    // Hub window uses exact title "KuroBar"; overlay uses "kurobar" and capture uses "capture".
    !props.lines().any(|line| {
        (line.starts_with("WM_NAME") || line.starts_with("_NET_WM_NAME"))
            && line.contains("\"KuroBar\"")
    })
}

fn parse_x11_active_window_id(raw: &str) -> Option<&str> {
    raw.split_whitespace()
        .map(|part| part.trim_end_matches(','))
        .find(|part| part.starts_with("0x"))
        .filter(|id| *id != "0x0")
}

fn is_x11_window_fullscreen(props: &str) -> bool {
    props.contains("_NET_WM_STATE_FULLSCREEN") && !is_ignored_kurobar_x11_window(props)
}

fn is_x11_window_maximized(props: &str) -> bool {
    (props.contains("_NET_WM_STATE_MAXIMIZED_HORZ")
        || props.contains("_NET_WM_STATE_MAXIMIZED_VERT"))
        && !props.contains("_NET_WM_STATE_FULLSCREEN")
        && !is_ignored_kurobar_x11_window(props)
}

fn read_x11_window_state() -> (bool, bool) {
    let Some(active_raw) = run_cmd("xprop", &["-root", "_NET_ACTIVE_WINDOW"]) else {
        return (false, false);
    };
    let Some(win_id) = parse_x11_active_window_id(&active_raw) else {
        return (false, false);
    };
    let Some(props) = run_cmd(
        "xprop",
        &["-id", win_id, "_NET_WM_STATE", "WM_CLASS", "WM_NAME"],
    ) else {
        return (false, false);
    };
    (
        is_x11_window_fullscreen(&props),
        is_x11_window_maximized(&props),
    )
}

fn parse_hyprland_window_state(raw: &str) -> (bool, bool) {
    if let Ok(json) = serde_json::from_str::<serde_json::Value>(raw) {
        let class = json.get("class").and_then(|v| v.as_str()).unwrap_or("");
        let title = json.get("title").and_then(|v| v.as_str()).unwrap_or("");
        if is_kurobar_window_class(class) && !is_hub_window_title(title) {
            return (false, false);
        }
        let fs = json.get("fullscreen").and_then(|v| v.as_i64()).unwrap_or(0);
        return (fs >= 2, fs == 1);
    }
    (false, false)
}

fn read_wayland_window_state() -> (bool, bool) {
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        if let Some(raw) = run_cmd("hyprctl", &["activewindow", "-j"]) {
            return parse_hyprland_window_state(&raw);
        }
    }
    (false, false)
}

fn read_window_state() -> (bool, bool) {
    if std::env::var_os("DISPLAY").is_some() {
        let state = read_x11_window_state();
        if state.0 || state.1 {
            return state;
        }
    }
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return read_wayland_window_state();
    }
    (false, false)
}

impl PlatformProvider for LinuxProvider {
    fn get_snapshot(&self) -> OsSnapshot {
        let (fullscreen_active, maximized_active) = read_window_state();
        OsSnapshot {
            media: read_media(),
            volume: read_volume(),
            battery: read_battery(),
            bluetooth: read_bluetooth(),
            caps_lock: read_caps_lock(),
            fullscreen_active,
            maximized_active,
        }
    }

    fn get_fast_peek_snapshot(&self) -> (VolumeSnapshot, bool) {
        (read_volume(), read_caps_lock())
    }

    fn media_play_pause(&self) -> Result<(), String> {
        if run_cmd("playerctl", &["play-pause"]).is_none() {
            if let Some((bus, _)) = active_mpris_bus_and_snapshot() {
                run_cmd(
                    "gdbus",
                    &[
                        "call",
                        "--session",
                        "--dest",
                        &bus,
                        "--object-path",
                        "/org/mpris/MediaPlayer2",
                        "--method",
                        "org.mpris.MediaPlayer2.Player.PlayPause",
                    ],
                );
            }
        }
        Ok(())
    }

    fn media_next(&self) -> Result<(), String> {
        if run_cmd("playerctl", &["next"]).is_none() {
            if let Some((bus, _)) = active_mpris_bus_and_snapshot() {
                run_cmd(
                    "gdbus",
                    &[
                        "call",
                        "--session",
                        "--dest",
                        &bus,
                        "--object-path",
                        "/org/mpris/MediaPlayer2",
                        "--method",
                        "org.mpris.MediaPlayer2.Player.Next",
                    ],
                );
            }
        }
        Ok(())
    }

    fn media_prev(&self) -> Result<(), String> {
        if run_cmd("playerctl", &["previous"]).is_none() {
            if let Some((bus, _)) = active_mpris_bus_and_snapshot() {
                run_cmd(
                    "gdbus",
                    &[
                        "call",
                        "--session",
                        "--dest",
                        &bus,
                        "--object-path",
                        "/org/mpris/MediaPlayer2",
                        "--method",
                        "org.mpris.MediaPlayer2.Player.Previous",
                    ],
                );
            }
        }
        Ok(())
    }

    fn media_toggle_shuffle(&self) -> Result<(), String> {
        if run_cmd("playerctl", &["shuffle", "Toggle"]).is_none() {
            if let Some((bus, snap)) = active_mpris_bus_and_snapshot() {
                let next = if snap.shuffle { "false" } else { "true" };
                run_cmd(
                    "gdbus",
                    &[
                        "call",
                        "--session",
                        "--dest",
                        &bus,
                        "--object-path",
                        "/org/mpris/MediaPlayer2",
                        "--method",
                        "org.freedesktop.DBus.Properties.Set",
                        "org.mpris.MediaPlayer2.Player",
                        "Shuffle",
                        &format!("<{next}>"),
                    ],
                );
            }
        }
        Ok(())
    }

    fn media_toggle_repeat(&self) -> Result<(), String> {
        if let Some(cur) = run_cmd("playerctl", &["loop"]) {
            let next = if cur == "None" { "Playlist" } else { "None" };
            run_cmd("playerctl", &["loop", next]);
        } else if let Some((bus, snap)) = active_mpris_bus_and_snapshot() {
            let next = if snap.repeat { "'None'" } else { "'Playlist'" };
            run_cmd(
                "gdbus",
                &[
                    "call",
                    "--session",
                    "--dest",
                    &bus,
                    "--object-path",
                    "/org/mpris/MediaPlayer2",
                    "--method",
                    "org.freedesktop.DBus.Properties.Set",
                    "org.mpris.MediaPlayer2.Player",
                    "LoopStatus",
                    &format!("<{next}>"),
                ],
            );
        }
        Ok(())
    }

    fn media_seek(&self, position_secs: u64) -> Result<(), String> {
        let pos = position_secs.to_string();
        if run_cmd("playerctl", &["position", &pos]).is_none() {
            if let Some((bus, snap)) = active_mpris_bus_and_snapshot() {
                let delta_us = (position_secs as i64 - snap.position_secs as i64) * 1_000_000;
                run_cmd(
                    "gdbus",
                    &[
                        "call",
                        "--session",
                        "--dest",
                        &bus,
                        "--object-path",
                        "/org/mpris/MediaPlayer2",
                        "--method",
                        "org.mpris.MediaPlayer2.Player.Seek",
                        &delta_us.to_string(),
                    ],
                );
            }
        }
        Ok(())
    }

    fn set_volume(&self, percent: u8) -> Result<(), String> {
        let arg = format!("{:.2}", (percent.min(100) as f32) / 100.0);
        run_cmd("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &arg]);
        Ok(())
    }

    fn toggle_mute(&self) -> Result<(), String> {
        run_cmd("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_wpctl_volume_and_mute() {
        assert_eq!(
            parse_wpctl_volume("Volume: 0.64"),
            Some(VolumeSnapshot {
                percent: 64,
                muted: false
            })
        );
        assert_eq!(
            parse_wpctl_volume("Volume: 0.00 [MUTED]"),
            Some(VolumeSnapshot {
                percent: 0,
                muted: true
            })
        );
    }

    #[test]
    fn parses_playerctl_metadata_line() {
        let line = "Playing\tMidnight City\tM83\tspotify\t72000000\t243000000\tOn\tTrack";
        let m = parse_playerctl_line(line).unwrap();
        assert!(m.has_media);
        assert!(m.playing);
        assert_eq!(m.title, "Midnight City");
        assert_eq!(m.artist, "M83");
        assert_eq!(m.source_app, "spotify");
        assert_eq!(m.position_secs, 72);
        assert_eq!(m.duration_secs, 243);
        assert!(m.shuffle);
        assert!(m.repeat);
    }

    #[test]
    fn parses_bluetoothctl_connected_devices() {
        let raw = "Device AA:BB:CC:DD:EE:FF AirPods Pro\nDevice 11:22:33:44:55:66 Keychron K2\n";
        let devs = parse_bluetoothctl_devices(raw);
        assert_eq!(devs.len(), 2);
        assert_eq!(devs[0].name, "AirPods Pro");
        assert_eq!(devs[1].name, "Keychron K2");
    }

    #[test]
    fn parses_gdbus_mpris_names_and_player_props() {
        let names = parse_gdbus_mpris_names(
            "(['org.freedesktop.DBus', 'org.mpris.MediaPlayer2.chromium.instance123'],)",
        );
        assert_eq!(names, vec!["org.mpris.MediaPlayer2.chromium.instance123"]);

        let props = "({'PlaybackStatus': <'Playing'>, 'LoopStatus': <'None'>, 'Shuffle': <false>, 'Metadata': <{'xesam:title': <'Lo-Fi Beats'>, 'xesam:artist': <['ChilledCow']>, 'mpris:length': <int64 180000000>}>, 'Position': <int64 45000000>},)";
        let snap = parse_gdbus_player_props(&names[0], props).unwrap();
        assert!(snap.has_media);
        assert!(snap.playing);
        assert_eq!(snap.title, "Lo-Fi Beats");
        assert_eq!(snap.artist, "ChilledCow");
        assert_eq!(snap.source_app, "chromium");
        assert_eq!(snap.position_secs, 45);
        assert_eq!(snap.duration_secs, 180);
        assert!(!snap.shuffle);
        assert!(!snap.repeat);
    }

    #[test]
    fn x11_maximized_ignores_overlay_but_detects_hub() {
        let overlay = concat!(
            "_NET_WM_STATE(ATOM) = _NET_WM_STATE_MAXIMIZED_HORZ, _NET_WM_STATE_MAXIMIZED_VERT\n",
            "WM_CLASS(STRING) = \"kurobar\", \"Kurobar\"\n",
            "WM_NAME(STRING) = \"kurobar\"\n",
        );
        assert!(!is_x11_window_maximized(overlay));

        let hub = concat!(
            "_NET_WM_STATE(ATOM) = _NET_WM_STATE_MAXIMIZED_HORZ, _NET_WM_STATE_MAXIMIZED_VERT\n",
            "WM_CLASS(STRING) = \"kurobar\", \"Kurobar\"\n",
            "WM_NAME(STRING) = \"KuroBar\"\n",
        );
        assert!(is_x11_window_maximized(hub));

        let hub_fs = concat!(
            "_NET_WM_STATE(ATOM) = _NET_WM_STATE_FULLSCREEN\n",
            "WM_CLASS(STRING) = \"kurobar\", \"Kurobar\"\n",
            "WM_NAME(STRING) = \"KuroBar\"\n",
        );
        assert!(is_x11_window_fullscreen(hub_fs));
        assert!(!is_x11_window_maximized(hub_fs));
    }

    #[test]
    fn hyprland_maximized_ignores_overlay_but_detects_hub() {
        let overlay = r#"{"class":"kurobar","title":"kurobar","fullscreen":1}"#;
        assert_eq!(parse_hyprland_window_state(overlay), (false, false));

        let hub = r#"{"class":"kurobar","title":"KuroBar","fullscreen":1}"#;
        assert_eq!(parse_hyprland_window_state(hub), (false, true));
    }
}
