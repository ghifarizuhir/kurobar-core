use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Position, WebviewWindow};

pub const OVERLAY_WIDTH: f64 = 560.0;
pub const WINDOW_HEIGHT: f64 = 284.0;

/// Physical top-center position of the overlay on a monitor described by its
/// physical geometry and scale factor. Working in physical pixels avoids the
/// window/monitor scale-factor mismatch that breaks logical-position centering
/// when two monitors use different scales.
pub fn compute_top_center_position(
    monitor_x: i32,
    monitor_y: i32,
    monitor_w: u32,
    scale: f64,
) -> PhysicalPosition<i32> {
    let overlay_px = (OVERLAY_WIDTH * scale).round() as i32;
    PhysicalPosition::new(monitor_x + (monitor_w as i32 - overlay_px) / 2, monitor_y)
}

pub fn compute_input_rect(notch_w: f64, notch_h: f64) -> (i32, i32, i32, i32) {
    let w = (notch_w.max(24.0).round() as i32) + 8;
    let h = (notch_h.max(6.0).round() as i32) + 10;
    let x = (((OVERLAY_WIDTH - notch_w.max(24.0)) / 2.0).round() as i32) - 4;
    let y = 0;
    (x.max(0), y, w, h)
}

fn target_monitor(window: &WebviewWindow) -> Result<tauri::Monitor, String> {
    window
        .primary_monitor()
        .ok()
        .flatten()
        .or_else(|| window.current_monitor().ok().flatten())
        .ok_or_else(|| "No monitor found".to_string())
}

/// Positions the fixed 560×284 overlay window at top-center of the primary monitor.
pub fn position_top_center(window: &WebviewWindow) -> Result<(), String> {
    let monitor = target_monitor(window)?;
    let monitor_pos = monitor.position();
    let target = compute_top_center_position(
        monitor_pos.x,
        monitor_pos.y,
        monitor.size().width,
        monitor.scale_factor(),
    );

    window
        .set_position(Position::Physical(target))
        .map_err(|e| e.to_string())
}

#[derive(Clone, Debug, PartialEq)]
struct MonitorSignature {
    name: String,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale: f64,
}

impl MonitorSignature {
    fn from_monitor(monitor: &tauri::Monitor) -> Self {
        let pos = monitor.position();
        let size = monitor.size();
        Self {
            name: monitor.name().cloned().unwrap_or_default(),
            x: pos.x,
            y: pos.y,
            width: size.width,
            height: size.height,
            scale: monitor.scale_factor(),
        }
    }
}

/// Identity of the whole display layout. Comparing this lets us detect monitor
/// hotplug, arrangement changes, resolution changes and primary-monitor switches.
#[derive(Clone, Debug, PartialEq)]
struct LayoutSignature {
    target: MonitorSignature,
    all: Vec<MonitorSignature>,
}

fn sort_monitor_signatures(
    mut monitors: Vec<MonitorSignature>,
) -> Vec<MonitorSignature> {
    monitors.sort_by(|a, b| {
        a.name
            .cmp(&b.name)
            .then(a.x.cmp(&b.x))
            .then(a.y.cmp(&b.y))
    });
    monitors
}

fn layout_signature(window: &WebviewWindow) -> Result<LayoutSignature, String> {
    let target = MonitorSignature::from_monitor(&target_monitor(window)?);
    let all = sort_monitor_signatures(
        window
            .available_monitors()
            .map_err(|e| e.to_string())?
            .iter()
            .map(MonitorSignature::from_monitor)
            .collect(),
    );
    Ok(LayoutSignature { target, all })
}

/// Watches the display layout and re-centers the overlay whenever monitors are
/// added/removed, rearranged, resized or the primary monitor changes. Without
/// this, the WM can keep the always-on-top window where it last was and the
/// notch ends up off-center after switching monitor profiles.
pub fn spawn_monitor_watcher(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(1000));
        let mut last: Option<LayoutSignature> = None;

        loop {
            interval.tick().await;
            let Some(window) = app.get_webview_window("main") else {
                continue;
            };
            let Ok(signature) = layout_signature(&window) else {
                continue;
            };

            let initial = last.is_none();
            let changed = last.as_ref() != Some(&signature);
            last = Some(signature);

            if !changed {
                continue;
            }

            if let Err(e) = position_top_center(&window) {
                eprintln!("[PERF][RUST] recenter overlay failed: {e}");
                continue;
            }
            if !initial {
                eprintln!("[PERF][RUST] monitor layout changed; overlay re-centered");
            }

            // The WM can still be rearranging windows while the display is
            // settling, so correct once more shortly after the change.
            tokio::time::sleep(Duration::from_millis(350)).await;
            if let Err(e) = position_top_center(&window) {
                eprintln!("[PERF][RUST] recenter overlay failed: {e}");
            }
        }
    });
}

/// Applies an exact X11/GDK input-shape mask around the active notch pill so the OS window
/// stays fixed at 560×284 (zero resize/move glitch) while clicks outside the pill pass through.
#[cfg(target_os = "linux")]
pub fn apply_input_region(
    window: &WebviewWindow,
    notch_w: f64,
    notch_h: f64,
) -> Result<(), String> {
    use gtk::prelude::WidgetExt;
    let (x, y, w, h) = compute_input_rect(notch_w, notch_h);
    let gtk_win = window.gtk_window().map_err(|e| e.to_string())?;
    if let Some(gdk_win) = gtk_win.window() {
        let rect = gtk::cairo::RectangleInt::new(x, y, w, h);
        let region = gtk::cairo::Region::create_rectangle(&rect);
        gdk_win.input_shape_combine_region(&region, 0, 0);
    }
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn apply_input_region(
    window: &WebviewWindow,
    notch_w: f64,
    notch_h: f64,
) -> Result<(), String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Gdi::{CreateRectRgn, SetWindowRgn};

    let scale = window.scale_factor().unwrap_or(1.0);
    let (lx, ly, lw, lh) = compute_input_rect(notch_w, notch_h);
    let px = (lx as f64 * scale).round() as i32;
    let py = (ly as f64 * scale).round() as i32;
    let pr = ((lx + lw) as f64 * scale).round() as i32;
    let pb = ((ly + lh) as f64 * scale).round() as i32;

    let raw_hwnd = window.hwnd().map_err(|e| e.to_string())?;
    let hwnd = HWND(raw_hwnd.0);
    unsafe {
        let rgn = CreateRectRgn(px, py, pr, pb);
        // SetWindowRgn takes ownership of `rgn` on success; pass true to redraw.
        let _ = SetWindowRgn(hwnd, rgn, true);
    }
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn apply_input_region(
    _window: &WebviewWindow,
    _notch_w: f64,
    _notch_h: f64,
) -> Result<(), String> {
    Ok(())
}

#[tauri::command]
pub fn set_notch_bounds(
    window: WebviewWindow,
    width: f64,
    height: f64,
) -> Result<(), String> {
    let t0 = Instant::now();
    let res = apply_input_region(&window, width, height);
    eprintln!(
        "[PERF][RUST] input_region w={width:.0} h={height:.0} took={:.2}ms",
        t0.elapsed().as_secs_f64() * 1000.0
    );
    res
}

#[tauri::command]
pub fn perf_log(tag: String, detail: String) {
    eprintln!("[PERF][UI] {tag}: {detail}");
}

#[tauri::command]
pub fn set_click_through(window: WebviewWindow, ignore: bool) -> Result<(), String> {
    window
        .set_ignore_cursor_events(ignore)
        .map_err(|e| e.to_string())
}

/// Some X11 window managers drop skip-taskbar/always-on-top state when a
/// hidden window is shown again. Re-apply the overlay flags after every
/// hide/show cycle so the notch stays above normal windows.
pub(crate) fn restore_overlay_above(window: &WebviewWindow) {
    let _ = window.set_skip_taskbar(true);
    let _ = window.set_always_on_top(true);
}

/// Releases OS keyboard focus after a utility closes. Hiding and showing the
/// window lets the WM return focus to the window that was active before the
/// notch took it; `set_focusable(false)` alone does not move X11 focus.
#[tauri::command]
pub fn release_notch_focus(window: WebviewWindow) -> Result<(), String> {
    window
        .set_focusable(false)
        .map_err(|e| e.to_string())?;
    let _ = window.hide();
    let _ = window.show();
    restore_overlay_above(&window);
    let _ = position_top_center(&window);
    Ok(())
}

/// Grants or revokes keyboard focusability (strictly enabled only while editing inputs).
#[tauri::command]
pub fn set_notch_focusable(window: WebviewWindow, focusable: bool) -> Result<(), String> {
    window
        .set_focusable(focusable)
        .map_err(|e| e.to_string())?;
    if focusable {
        window.set_focus().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct CursorLookPayload {
    pub x: f32,
    pub y: f32,
}

/// Computes normalized eye look vector `[-1.0, 1.0]` relative to top-center notch origin.
pub fn normalize_cursor_look(
    cursor_x: f64,
    cursor_y: f64,
    win_x: f64,
    win_y: f64,
    scale: f64,
) -> (f32, f32) {
    let lx = cursor_x / scale;
    let ly = cursor_y / scale;
    let wx = win_x / scale;
    let wy = win_y / scale;
    let center_x = wx + OVERLAY_WIDTH / 2.0;
    let center_y = wy + 18.0;
    let nx = ((lx - center_x) / 480.0).clamp(-1.0, 1.0) as f32;
    let ny = ((ly - center_y) / 360.0).clamp(-1.0, 1.0) as f32;
    ((nx * 20.0).round() / 20.0, (ny * 20.0).round() / 20.0)
}

/// Emits lightweight `"cursor-look"` updates only when global pointer movement changes quantized look.
pub fn spawn_cursor_look_watcher(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_millis(90));
        let mut last: Option<(f32, f32)> = None;

        loop {
            interval.tick().await;
            let Some(win) = app.get_webview_window("main") else {
                continue;
            };
            let Ok(pos) = win.cursor_position() else {
                continue;
            };
            let Ok(win_pos) = win.outer_position() else {
                continue;
            };
            let scale = win.scale_factor().unwrap_or(1.0);
            let (qx, qy) = normalize_cursor_look(
                pos.x,
                pos.y,
                win_pos.x as f64,
                win_pos.y as f64,
                scale,
            );

            if last != Some((qx, qy)) {
                last = Some((qx, qy));
                let _ = app.emit("cursor-look", CursorLookPayload { x: qx, y: qy });
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centers_overlay_on_hidpi_monitor() {
        assert_eq!(
            compute_top_center_position(0, 0, 3840, 2.0),
            PhysicalPosition::new(1360, 0)
        );
        assert_eq!(
            compute_top_center_position(1920, 0, 2560, 1.0),
            PhysicalPosition::new(2920, 0)
        );
        assert_eq!(
            compute_top_center_position(-2560, -180, 1920, 1.0),
            PhysicalPosition::new(-1880, -180)
        );
    }

    #[test]
    fn detects_display_layout_changes_order_insensitively() {
        let dp1 = MonitorSignature {
            name: "DP-1".into(),
            x: 0,
            y: 0,
            width: 2560,
            height: 1440,
            scale: 1.0,
        };
        let edp1 = MonitorSignature {
            name: "eDP-1".into(),
            x: 2560,
            y: 0,
            width: 1920,
            height: 1080,
            scale: 1.0,
        };
        let base = LayoutSignature {
            target: dp1.clone(),
            all: vec![dp1.clone()],
        };
        let same_order = LayoutSignature {
            target: dp1.clone(),
            all: sort_monitor_signatures(vec![dp1.clone(), edp1.clone()]),
        };
        let flipped_order = LayoutSignature {
            target: dp1.clone(),
            all: sort_monitor_signatures(vec![edp1.clone(), dp1.clone()]),
        };
        assert_eq!(same_order, flipped_order);
        assert_ne!(base, same_order);
    }

    #[test]
    fn computes_centered_input_mask_rect() {
        // Idle 150x30 inside 560px -> left = (560 - 150)/2 = 205, padded from y=0 -> x=201, w=158, h=40
        assert_eq!(compute_input_rect(150.0, 30.0), (201, 0, 158, 40));
    }

    #[test]
    fn normalizes_global_cursor_look_vector() {
        // Window at x=680, y=0 (scale 1), notch center x = 680 + 280 = 960
        assert_eq!(normalize_cursor_look(960.0, 18.0, 680.0, 0.0, 1.0), (0.0, 0.0));
        assert_eq!(normalize_cursor_look(1920.0, 18.0, 680.0, 0.0, 1.0), (1.0, 0.0));
        assert_eq!(normalize_cursor_look(0.0, 378.0, 680.0, 0.0, 1.0), (-1.0, 1.0));
    }
}
