use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use screenshots::Screen;
use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl,
    WebviewWindowBuilder,
};

use crate::shelf::{capture_buffer, capture_dir, ensure_dirs};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct PendingCapture {
    pub path: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct CaptureReady {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub size_bytes: u64,
}

pub struct CaptureState {
    pub data_dir: PathBuf,
    pub pending: Mutex<Option<PendingCapture>>,
}

impl CaptureState {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            pending: Mutex::new(None),
        }
    }
}

pub fn normalize_rect(rect: CaptureRect, image_width: u32, image_height: u32) -> Option<CaptureRect> {
    let left = i64::from(rect.x.max(0));
    let top = i64::from(rect.y.max(0));
    let right = (i64::from(rect.x) + i64::from(rect.width)).min(i64::from(image_width));
    let bottom = (i64::from(rect.y) + i64::from(rect.height)).min(i64::from(image_height));
    if right <= left || bottom <= top {
        return None;
    }
    let width = u32::try_from(right - left).ok()?;
    let height = u32::try_from(bottom - top).ok()?;
    if width < 8 || height < 8 {
        return None;
    }
    Some(CaptureRect {
        x: i32::try_from(left).ok()?,
        y: i32::try_from(top).ok()?,
        width,
        height,
    })
}

fn show_main(app: &AppHandle) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.show();
        let _ = main.set_focusable(true);
        let _ = main.set_focus();
        let _ = main.as_ref().set_focus();
    }
}

fn close_overlay(app: &AppHandle) {
    if let Some(overlay) = app.get_webview_window("capture-overlay") {
        let _ = overlay.close();
    }
}

fn clear_pending(state: &CaptureState) {
    if let Ok(mut pending) = state.pending.lock() {
        if let Some(item) = pending.take() {
            let _ = std::fs::remove_file(item.path);
        }
    }
}

fn emit_error(app: &AppHandle, message: String) {
    let _ = app.emit("capture-error", serde_json::json!({ "message": message }));
}

fn open_overlay(app: &AppHandle, x: i32, y: i32, width: u32, height: u32) -> Result<(), String> {
    let window = WebviewWindowBuilder::new(
        app,
        "capture-overlay",
        WebviewUrl::App("capture.html".into()),
    )
    .title("capture")
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .shadow(false)
    .visible(false)
    .focused(true)
    .build()
    .map_err(|e| e.to_string())?;

    window
        .set_position(PhysicalPosition::new(x, y))
        .map_err(|e| e.to_string())?;
    window
        .set_size(PhysicalSize::new(width, height))
        .map_err(|e| e.to_string())?;

    let app_for_cleanup = app.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::Destroyed = event {
            if let Some(state) = app_for_cleanup.try_state::<CaptureState>() {
                clear_pending(&state);
            }
            show_main(&app_for_cleanup);
        }
    });

    let app_for_fallback = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(700)).await;
        if let Some(overlay) = app_for_fallback.get_webview_window("capture-overlay") {
            if !overlay.is_visible().unwrap_or(false) {
                let _ = overlay.show();
                let _ = overlay.set_focusable(true);
                let _ = overlay.set_focus();
            }
        }
    });
    Ok(())
}

#[tauri::command]
pub async fn capture_start(
    app: AppHandle,
    state: State<'_, CaptureState>,
) -> Result<(), String> {
    if app.get_webview_window("capture-overlay").is_some() {
        return Err("A capture is already open.".to_string());
    }
    let main = app
        .get_webview_window("main")
        .ok_or_else(|| "Main window is unavailable.".to_string())?;
    let cursor = main.cursor_position().map_err(|e| e.to_string())?;
    let cursor_x = cursor.x.round() as i32;
    let cursor_y = cursor.y.round() as i32;
    let data_dir = state.data_dir.clone();
    ensure_dirs(&data_dir)?;
    if let Ok(mut pending) = state.pending.lock() {
        pending.take();
    }
    let _ = std::fs::remove_file(capture_buffer(&data_dir));
    main.hide().map_err(|e| e.to_string())?;
    tokio::time::sleep(Duration::from_millis(80)).await;

    let captured = tauri::async_runtime::spawn_blocking(move || {
        let screen = Screen::from_point(cursor_x, cursor_y).map_err(|e| e.to_string())?;
        let info = screen.display_info;
        let image = screen.capture().map_err(|e| e.to_string())?;
        let path = capture_dir(&data_dir).join("buffer.png");
        image.save(&path).map_err(|e| e.to_string())?;
        Ok::<_, String>((info, image.width(), image.height(), path))
    })
    .await
    .map_err(|e| e.to_string())?;

    let (info, width, height, path) = match captured {
        Ok(value) => value,
        Err(error) => {
            show_main(&app);
            return Err(error);
        }
    };

    let pending = PendingCapture {
        path: path.to_string_lossy().to_string(),
        width,
        height,
    };
    {
        let mut slot = state.pending.lock().map_err(|e| e.to_string())?;
        *slot = Some(pending.clone());
    }

    if let Err(error) = open_overlay(&app, info.x, info.y, info.width, info.height) {
        if let Ok(mut slot) = state.pending.lock() {
            slot.take();
        }
        let _ = std::fs::remove_file(&path);
        show_main(&app);
        return Err(error);
    }
    Ok(())
}

#[tauri::command]
pub fn capture_overlay_info(state: State<CaptureState>) -> Result<PendingCapture, String> {
    let pending = state.pending.lock().map_err(|e| e.to_string())?;
    pending
        .clone()
        .ok_or_else(|| "No capture is ready.".to_string())
}

#[tauri::command]
pub fn overlay_ready(app: AppHandle, state: State<CaptureState>) -> Result<(), String> {
    if state
        .pending
        .lock()
        .map_err(|e| e.to_string())?
        .is_none()
    {
        return Ok(());
    }
    if let Some(overlay) = app.get_webview_window("capture-overlay") {
        overlay.show().map_err(|e| e.to_string())?;
        let _ = overlay.set_focusable(true);
        let _ = overlay.set_focus();
        let _ = overlay.as_ref().set_focus();
    }
    Ok(())
}

#[tauri::command]
pub fn capture_finish(
    app: AppHandle,
    state: State<CaptureState>,
    rect: CaptureRect,
) -> Result<(), String> {
    let pending = state
        .pending
        .lock()
        .map_err(|e| e.to_string())?
        .take()
        .ok_or_else(|| "No capture is ready.".to_string())?;

    let result = (|| -> Result<CaptureReady, String> {
        let image = image::open(&pending.path).map_err(|e| e.to_string())?;
        let (width, height) = (image.width(), image.height());
        let normalized =
            normalize_rect(rect, width, height).ok_or_else(|| "Selection is too small.".to_string())?;
        let cropped = image::imageops::crop_imm(
            &image,
            normalized.x as u32,
            normalized.y as u32,
            normalized.width,
            normalized.height,
        )
        .to_image();
        cropped.save(&pending.path).map_err(|e| e.to_string())?;
        let size_bytes = std::fs::metadata(&pending.path)
            .map_err(|e| e.to_string())?
            .len();
        Ok(CaptureReady {
            path: pending.path.clone(),
            width: normalized.width,
            height: normalized.height,
            size_bytes,
        })
    })();

    close_overlay(&app);
    show_main(&app);

    match result {
        Ok(payload) => {
            let _ = app.emit_to("main", "capture-ready", payload);
            Ok(())
        }
        Err(error) => {
            let _ = std::fs::remove_file(&pending.path);
            emit_error(&app, error.clone());
            Err(error)
        }
    }
}

#[tauri::command]
pub fn capture_cancel(app: AppHandle, state: State<CaptureState>) -> Result<(), String> {
    if let Ok(mut pending) = state.pending.lock() {
        if let Some(item) = pending.take() {
            let _ = std::fs::remove_file(item.path);
        }
    }
    close_overlay(&app);
    show_main(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_rect_clamps_and_rejects_tiny_selections() {
        assert_eq!(
            normalize_rect(CaptureRect { x: -10, y: -5, width: 30, height: 20 }, 100, 50),
            Some(CaptureRect { x: 0, y: 0, width: 20, height: 15 })
        );
        assert_eq!(
            normalize_rect(CaptureRect { x: 90, y: 40, width: 30, height: 20 }, 100, 50),
            Some(CaptureRect { x: 90, y: 40, width: 10, height: 10 })
        );
        assert_eq!(
            normalize_rect(CaptureRect { x: 0, y: 0, width: 7, height: 8 }, 100, 50),
            None
        );
    }
}
