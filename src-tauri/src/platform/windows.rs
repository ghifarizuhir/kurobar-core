use super::{BatterySnapshot, MediaSnapshot, OsSnapshot, PlatformProvider, VolumeSnapshot};
use base64::Engine;
use std::ptr;
use windows::core::Interface;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession,
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Media::MediaPlaybackAutoRepeatMode;
use windows::Storage::Streams::{DataReader, IRandomAccessStreamWithContentType};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CAPITAL};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
    IsZoomed,
};

pub struct WindowsProvider;

impl WindowsProvider {
    pub fn new() -> Self {
        Self
    }
}

struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    fn new() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Self {
            should_uninit: hr.is_ok(),
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe { CoUninitialize() };
        }
    }
}

fn read_battery() -> BatterySnapshot {
    let mut status = SYSTEM_POWER_STATUS::default();
    let ok = unsafe { GetSystemPowerStatus(&mut status) }.is_ok();
    if !ok || status.BatteryFlag == 128 {
        return BatterySnapshot {
            present: false,
            percent: 100,
            charging: false,
        };
    }
    let percent = if status.BatteryLifePercent <= 100 {
        status.BatteryLifePercent
    } else {
        100
    };
    let charging = status.ACLineStatus == 1 || (status.BatteryFlag & 8) != 0;
    BatterySnapshot {
        present: true,
        percent,
        charging,
    }
}

fn read_caps_lock() -> bool {
    let state = unsafe { GetKeyState(VK_CAPITAL.0 as i32) };
    (state & 1) != 0
}

fn with_endpoint_volume<F, R>(f: F) -> Result<R, String>
where
    F: FnOnce(&IAudioEndpointVolume) -> Result<R, String>,
{
    let _com = ComGuard::new();
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("MMDeviceEnumerator: {e}"))?;
        let device = enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| format!("GetDefaultAudioEndpoint: {e}"))?;
        let volume: IAudioEndpointVolume = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("Activate IAudioEndpointVolume: {e}"))?;
        f(&volume)
    }
}

fn read_volume() -> VolumeSnapshot {
    with_endpoint_volume(|vol| unsafe {
        let scalar = vol
            .GetMasterVolumeLevelScalar()
            .map_err(|e| e.to_string())?;
        let muted = vol.GetMute().map_err(|e| e.to_string())?.as_bool();
        Ok(VolumeSnapshot {
            percent: (scalar * 100.0).round().clamp(0.0, 100.0) as u8,
            muted,
        })
    })
    .unwrap_or_default()
}

fn current_smtc_session() -> Option<GlobalSystemMediaTransportControlsSession> {
    let _com = ComGuard::new();
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .ok()?
        .get()
        .ok()?;
    manager.GetCurrentSession().ok()
}

fn read_thumbnail_data_uri(
    stream_ref: &windows::Storage::Streams::IRandomAccessStreamReference,
) -> Option<String> {
    let stream: IRandomAccessStreamWithContentType =
        stream_ref.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as usize;
    if size == 0 || size > 4 * 1024 * 1024 {
        return None;
    }
    let input = stream.GetInputStreamAt(0).ok()?;
    let reader = DataReader::CreateDataReader(&input).ok()?;
    reader.LoadAsync(size as u32).ok()?.get().ok()?;
    let mut buf = vec![0u8; size];
    reader.ReadBytes(&mut buf).ok()?;
    let mime = stream
        .ContentType()
        .ok()
        .map(|s| s.to_string())
        .filter(|s| s.starts_with("image/"))
        .unwrap_or_else(|| "image/png".to_string());
    let b64 = base64::engine::general_purpose::STANDARD.encode(&buf);
    Some(format!("data:{mime};base64,{b64}"))
}

fn read_media() -> MediaSnapshot {
    let _com = ComGuard::new();
    let Some(session) = current_smtc_session() else {
        return MediaSnapshot::default();
    };
    let Ok(props) = session.TryGetMediaPropertiesAsync().and_then(|op| op.get()) else {
        return MediaSnapshot::default();
    };
    let title = props.Title().map(|s| s.to_string()).unwrap_or_default();
    let artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
    if title.is_empty() && artist.is_empty() {
        return MediaSnapshot::default();
    }

    let source_app = session
        .SourceAppUserModelId()
        .map(|s| s.to_string())
        .unwrap_or_else(|_| "Media".to_string());
    let playback = session.GetPlaybackInfo().ok();
    let playing = playback
        .as_ref()
        .and_then(|p| p.PlaybackStatus().ok())
        .map(|s| s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        .unwrap_or(false);
    let shuffle = playback
        .as_ref()
        .and_then(|p| p.IsShuffleActive().ok())
        .and_then(|r| r.Value().ok())
        .unwrap_or(false);
    let repeat = playback
        .as_ref()
        .and_then(|p| p.AutoRepeatMode().ok())
        .and_then(|r| r.Value().ok())
        .map(|m| m != MediaPlaybackAutoRepeatMode::None)
        .unwrap_or(false);

    let timeline = session.GetTimelineProperties().ok();
    let position_secs = timeline
        .as_ref()
        .and_then(|t| t.Position().ok())
        .map(|d| (d.Duration.max(0) / 10_000_000) as u64)
        .unwrap_or(0);
    let duration_secs = timeline
        .as_ref()
        .and_then(|t| t.EndTime().ok())
        .map(|d| (d.Duration.max(0) / 10_000_000) as u64)
        .unwrap_or(0);

    let art_url = props
        .Thumbnail()
        .ok()
        .and_then(|thumb| read_thumbnail_data_uri(&thumb))
        .unwrap_or_default();

    MediaSnapshot {
        has_media: true,
        playing,
        title,
        artist,
        source_app,
        art_url,
        position_secs,
        duration_secs,
        shuffle,
        repeat,
    }
}

fn read_window_state() -> (bool, bool) {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return (false, false);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() {
            let mut title_buf = [0u16; 64];
            let title_len = GetWindowTextW(hwnd, &mut title_buf);
            let title = if title_len > 0 {
                String::from_utf16_lossy(&title_buf[..title_len as usize])
            } else {
                String::new()
            };
            // Only the Hub window ("KuroBar") should count as a maximized/fullscreen app;
            // the overlay ("kurobar") and capture ("capture") windows must be ignored.
            if title != "KuroBar" {
                return (false, false);
            }
        }
        let mut class_buf = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut class_buf);
        if len > 0 {
            let class_name = String::from_utf16_lossy(&class_buf[..len as usize]);
            if matches!(
                class_name.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return (false, false);
            }
        }
        let maximized = IsZoomed(hwnd).as_bool();
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_err() {
            return (false, maximized);
        }
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return (false, maximized);
        }
        let m = info.rcMonitor;
        let fullscreen = !maximized
            && rect.left <= m.left
            && rect.top <= m.top
            && rect.right >= m.right
            && rect.bottom >= m.bottom;
        (fullscreen, maximized)
    }
}

impl PlatformProvider for WindowsProvider {
    fn get_snapshot(&self) -> OsSnapshot {
        let (fullscreen_active, maximized_active) = read_window_state();
        OsSnapshot {
            media: read_media(),
            volume: read_volume(),
            battery: read_battery(),
            bluetooth: Vec::new(),
            caps_lock: read_caps_lock(),
            fullscreen_active,
            maximized_active,
        }
    }

    fn get_fast_peek_snapshot(&self) -> (VolumeSnapshot, bool) {
        (read_volume(), read_caps_lock())
    }

    fn media_play_pause(&self) -> Result<(), String> {
        let _com = ComGuard::new();
        let session = current_smtc_session().ok_or_else(|| "No active media session".to_string())?;
        session
            .TryTogglePlayPauseAsync()
            .map_err(|e| e.to_string())?
            .get()
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn media_next(&self) -> Result<(), String> {
        let _com = ComGuard::new();
        let session = current_smtc_session().ok_or_else(|| "No active media session".to_string())?;
        session
            .TrySkipNextAsync()
            .map_err(|e| e.to_string())?
            .get()
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn media_prev(&self) -> Result<(), String> {
        let _com = ComGuard::new();
        let session = current_smtc_session().ok_or_else(|| "No active media session".to_string())?;
        session
            .TrySkipPreviousAsync()
            .map_err(|e| e.to_string())?
            .get()
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn media_toggle_shuffle(&self) -> Result<(), String> {
        let _com = ComGuard::new();
        let session = current_smtc_session().ok_or_else(|| "No active media session".to_string())?;
        let current = session
            .GetPlaybackInfo()
            .ok()
            .and_then(|p| p.IsShuffleActive().ok())
            .and_then(|r| r.Value().ok())
            .unwrap_or(false);
        session
            .TryChangeShuffleActiveAsync(!current)
            .map_err(|e| e.to_string())?
            .get()
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn media_toggle_repeat(&self) -> Result<(), String> {
        let _com = ComGuard::new();
        let session = current_smtc_session().ok_or_else(|| "No active media session".to_string())?;
        let current = session
            .GetPlaybackInfo()
            .ok()
            .and_then(|p| p.AutoRepeatMode().ok())
            .and_then(|r| r.Value().ok())
            .unwrap_or(MediaPlaybackAutoRepeatMode::None);
        let next = if current == MediaPlaybackAutoRepeatMode::None {
            MediaPlaybackAutoRepeatMode::List
        } else {
            MediaPlaybackAutoRepeatMode::None
        };
        session
            .TryChangeAutoRepeatModeAsync(next)
            .map_err(|e| e.to_string())?
            .get()
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn media_seek(&self, position_secs: u64) -> Result<(), String> {
        let _com = ComGuard::new();
        let session = current_smtc_session().ok_or_else(|| "No active media session".to_string())?;
        session
            .TryChangePlaybackPositionAsync((position_secs as i64) * 10_000_000)
            .map_err(|e| e.to_string())?
            .get()
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn set_volume(&self, percent: u8) -> Result<(), String> {
        let scalar = (percent.min(100) as f32) / 100.0;
        with_endpoint_volume(|vol| unsafe {
            vol.SetMasterVolumeLevelScalar(scalar, ptr::null())
                .map_err(|e| e.to_string())?;
            if percent > 0 {
                let _ = vol.SetMute(false, ptr::null());
            }
            Ok(())
        })
    }

    fn toggle_mute(&self) -> Result<(), String> {
        with_endpoint_volume(|vol| unsafe {
            let muted = vol.GetMute().map_err(|e| e.to_string())?.as_bool();
            vol.SetMute(!muted, ptr::null()).map_err(|e| e.to_string())
        })
    }
}
