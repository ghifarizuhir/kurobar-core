#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "windows")]
pub mod windows;

use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MediaSnapshot {
    pub has_media: bool,
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub source_app: String,
    pub art_url: String,
    pub position_secs: u64,
    pub duration_secs: u64,
    pub shuffle: bool,
    pub repeat: bool,
}

impl Default for MediaSnapshot {
    fn default() -> Self {
        Self {
            has_media: false,
            playing: false,
            title: String::new(),
            artist: String::new(),
            source_app: String::new(),
            art_url: String::new(),
            position_secs: 0,
            duration_secs: 0,
            shuffle: false,
            repeat: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VolumeSnapshot {
    pub percent: u8,
    pub muted: bool,
}

impl Default for VolumeSnapshot {
    fn default() -> Self {
        Self {
            percent: 64,
            muted: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BatterySnapshot {
    pub present: bool,
    pub percent: u8,
    pub charging: bool,
}

impl Default for BatterySnapshot {
    fn default() -> Self {
        Self {
            present: true,
            percent: 84,
            charging: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BluetoothDevice {
    pub name: String,
    pub battery_percent: Option<u8>,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct OsSnapshot {
    pub media: MediaSnapshot,
    pub volume: VolumeSnapshot,
    pub battery: BatterySnapshot,
    pub bluetooth: Vec<BluetoothDevice>,
    pub caps_lock: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OsPeekEvent {
    Volume { percent: u8, muted: bool },
    CapsLock { enabled: bool },
    Battery { percent: u8, charging: bool },
    Bluetooth { name: String, battery_percent: Option<u8> },
}

pub trait PlatformProvider: Send + Sync {
    fn get_snapshot(&self) -> OsSnapshot;
    fn get_fast_peek_snapshot(&self) -> (VolumeSnapshot, bool) {
        let snap = self.get_snapshot();
        (snap.volume, snap.caps_lock)
    }
    fn media_play_pause(&self) -> Result<(), String>;
    fn media_next(&self) -> Result<(), String>;
    fn media_prev(&self) -> Result<(), String>;
    fn media_toggle_shuffle(&self) -> Result<(), String>;
    fn media_toggle_repeat(&self) -> Result<(), String>;
    fn media_seek(&self, position_secs: u64) -> Result<(), String>;
    fn set_volume(&self, percent: u8) -> Result<(), String>;
    fn toggle_mute(&self) -> Result<(), String>;
}

pub struct PlatformState {
    pub provider: Arc<dyn PlatformProvider>,
    latest: Mutex<OsSnapshot>,
}

impl PlatformState {
    pub fn new(provider: Arc<dyn PlatformProvider>) -> Self {
        Self {
            provider,
            latest: Mutex::new(OsSnapshot::default()),
        }
    }

    /// Last snapshot observed by the platform watcher. Cheap to clone; the
    /// presence loop uses it instead of polling the OS a second time.
    pub fn latest(&self) -> OsSnapshot {
        self.latest
            .lock()
            .map(|value| value.clone())
            .unwrap_or_default()
    }

    pub fn update_latest(&self, snapshot: OsSnapshot) {
        if let Ok(mut latest) = self.latest.lock() {
            *latest = snapshot;
        }
    }
}

pub fn create_provider() -> Arc<dyn PlatformProvider> {
    #[cfg(target_os = "linux")]
    {
        Arc::new(linux::LinuxProvider::new())
    }
    #[cfg(target_os = "windows")]
    {
        Arc::new(windows::WindowsProvider::new())
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        Arc::new(FallbackProvider)
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
struct FallbackProvider;

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
impl PlatformProvider for FallbackProvider {
    fn get_snapshot(&self) -> OsSnapshot {
        OsSnapshot::default()
    }
    fn media_play_pause(&self) -> Result<(), String> { Ok(()) }
    fn media_next(&self) -> Result<(), String> { Ok(()) }
    fn media_prev(&self) -> Result<(), String> { Ok(()) }
    fn media_toggle_shuffle(&self) -> Result<(), String> { Ok(()) }
    fn media_toggle_repeat(&self) -> Result<(), String> { Ok(()) }
    fn media_seek(&self, _position_secs: u64) -> Result<(), String> { Ok(()) }
    fn set_volume(&self, _percent: u8) -> Result<(), String> { Ok(()) }
    fn toggle_mute(&self) -> Result<(), String> { Ok(()) }
}

pub fn spawn_platform_watcher(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(150));
        let mut prev: Option<OsSnapshot> = None;
        let mut tick_count: u64 = 0;

        loop {
            interval.tick().await;
            let state = app.state::<PlatformState>();
            let provider = Arc::clone(&state.provider);

            // Full snapshot on initial tick and every 8th tick (1200ms) for media/battery/bluetooth
            if prev.is_none() || tick_count % 8 == 0 {
                let current = tokio::task::spawn_blocking(move || provider.get_snapshot())
                    .await
                    .unwrap_or_default();
                state.update_latest(current.clone());

                if let Some(ref last) = prev {
                    if current.volume != last.volume {
                        let _ = app.emit(
                            "os-peek",
                            OsPeekEvent::Volume {
                                percent: current.volume.percent,
                                muted: current.volume.muted,
                            },
                        );
                    }
                    if current.caps_lock != last.caps_lock {
                        let _ = app.emit(
                            "os-peek",
                            OsPeekEvent::CapsLock {
                                enabled: current.caps_lock,
                            },
                        );
                    }
                    if (current.battery.charging && !last.battery.charging)
                        || (!current.battery.charging
                            && current.battery.percent <= 20
                            && last.battery.percent > 20)
                    {
                        let _ = app.emit(
                            "os-peek",
                            OsPeekEvent::Battery {
                                percent: current.battery.percent,
                                charging: current.battery.charging,
                            },
                        );
                    }
                    if current != *last {
                        let _ = app.emit("os-snapshot", &current);
                    }
                } else {
                    let _ = app.emit("os-snapshot", &current);
                }

                prev = Some(current);
            } else {
                // Fast-path 150ms poll for instant volume & CapsLock shortcut responsiveness
                let (vol, caps) =
                    tokio::task::spawn_blocking(move || provider.get_fast_peek_snapshot())
                        .await
                        .unwrap_or_default();

                if let Some(ref mut last) = prev {
                    let mut changed = false;
                    if vol != last.volume {
                        last.volume = vol.clone();
                        changed = true;
                        let _ = app.emit(
                            "os-peek",
                            OsPeekEvent::Volume {
                                percent: vol.percent,
                                muted: vol.muted,
                            },
                        );
                    }
                    if caps != last.caps_lock {
                        last.caps_lock = caps;
                        changed = true;
                        let _ = app.emit("os-peek", OsPeekEvent::CapsLock { enabled: caps });
                    }
                    if changed {
                        state.update_latest((*last).clone());
                        let _ = app.emit("os-snapshot", &*last);
                    }
                }
            }

            tick_count = tick_count.wrapping_add(1);
        }
    });
}

#[tauri::command]
pub fn get_os_snapshot(state: tauri::State<PlatformState>) -> OsSnapshot {
    state.provider.get_snapshot()
}

#[tauri::command]
pub fn media_action(
    state: tauri::State<PlatformState>,
    action: String,
    position_secs: Option<u64>,
) -> Result<OsSnapshot, String> {
    match action.as_str() {
        "play_pause" => state.provider.media_play_pause()?,
        "next" => state.provider.media_next()?,
        "prev" => state.provider.media_prev()?,
        "shuffle" => state.provider.media_toggle_shuffle()?,
        "repeat" => state.provider.media_toggle_repeat()?,
        "seek" => state.provider.media_seek(position_secs.unwrap_or(0))?,
        other => return Err(format!("Unknown media action: {other}")),
    }
    Ok(state.provider.get_snapshot())
}

#[tauri::command]
pub fn set_volume(state: tauri::State<PlatformState>, percent: u8) -> Result<OsSnapshot, String> {
    state.provider.set_volume(percent.min(100))?;
    Ok(state.provider.get_snapshot())
}

#[tauri::command]
pub fn toggle_mute(state: tauri::State<PlatformState>) -> Result<OsSnapshot, String> {
    state.provider.toggle_mute()?;
    Ok(state.provider.get_snapshot())
}
