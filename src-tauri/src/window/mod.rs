use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, LogicalPosition, Manager, Position, WebviewWindow};

pub const OVERLAY_WIDTH: f64 = 560.0;
pub const WINDOW_HEIGHT: f64 = 284.0;

pub fn compute_top_center_x(monitor_x: f64, monitor_w: f64, scale: f64) -> f64 {
    let logical_w = monitor_w / scale;
    let logical_x = monitor_x / scale;
    logical_x + (logical_w - OVERLAY_WIDTH) / 2.0
}

pub fn compute_input_rect(notch_w: f64, notch_h: f64) -> (i32, i32, i32, i32) {
    let w = (notch_w.max(24.0).round() as i32) + 8;
    let h = (notch_h.max(6.0).round() as i32) + 10;
    let x = (((OVERLAY_WIDTH - notch_w.max(24.0)) / 2.0).round() as i32) - 4;
    let y = 0;
    (x.max(0), y, w, h)
}

/// Positions the fixed 560×284 overlay window at top-center once at startup.
pub fn position_top_center(window: &WebviewWindow) -> Result<(), String> {
    let monitor = window
        .primary_monitor()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "No primary monitor found".to_string())?;

    let scale = monitor.scale_factor();
    let monitor_pos = monitor.position();
    let monitor_size = monitor.size();

    let logical_y = monitor_pos.y as f64 / scale;
    let target_x = compute_top_center_x(monitor_pos.x as f64, monitor_size.width as f64, scale);

    window
        .set_position(Position::Logical(LogicalPosition::new(target_x, logical_y)))
        .map_err(|e| e.to_string())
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
        assert_eq!(compute_top_center_x(0.0, 3840.0, 2.0), 680.0);
        assert_eq!(compute_top_center_x(1920.0, 2560.0, 1.0), 2920.0);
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
