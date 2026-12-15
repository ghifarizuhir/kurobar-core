use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

mod grab;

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
    pub generation: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CaptureReady {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub size_bytes: u64,
    pub generation: u64,
}

pub struct CaptureState {
    pub data_dir: PathBuf,
    pub pending: Mutex<Option<PendingCapture>>,
    pub starting: AtomicBool,
    pub generation: AtomicU64,
}

impl CaptureState {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            pending: Mutex::new(None),
            starting: AtomicBool::new(false),
            generation: AtomicU64::new(0),
        }
    }

    pub fn is_starting(&self) -> bool {
        self.starting.load(Ordering::SeqCst)
    }
}

struct StartingGuard<'a>(&'a AtomicBool);

impl Drop for StartingGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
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

#[cfg(target_os = "linux")]
fn focus_overlay(window: &tauri::WebviewWindow) {
    use gtk::prelude::*;
    if let Ok(gtk_window) = window.gtk_window() {
        gtk_window.present();
        if let Some(gdk_window) = gtk_window.window() {
            gdk_window.focus(0);
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn focus_overlay(window: &tauri::WebviewWindow) {
    let _ = window.set_focusable(true);
    let _ = window.set_focus();
    let _ = window.as_ref().set_focus();
}

fn show_main(app: &AppHandle, focus_preview: bool) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = crate::window::position_top_center(&main);
        let _ = main.show();
        crate::window::restore_overlay_above(&main);
        if focus_preview {
            let _ = main.set_focusable(true);
            let _ = main.set_focus();
            let _ = main.as_ref().set_focus();
        } else {
            let _ = main.set_focusable(false);
            let _ = main.hide();
            let _ = main.show();
            crate::window::restore_overlay_above(&main);
        }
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

fn open_overlay(
    app: &AppHandle,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    generation: u64,
) -> Result<(), String> {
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
            show_main(&app_for_cleanup, false);
            let _ = app_for_cleanup.emit("capture-cancelled", ());
        }
    });

    let app_for_fallback = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(700)).await;
        let current = app_for_fallback
            .try_state::<CaptureState>()
            .and_then(|state| {
                state
                    .pending
                    .lock()
                    .ok()
                    .and_then(|pending| pending.as_ref().map(|item| item.generation))
            });
        if current != Some(generation) {
            return;
        }
        if let Some(overlay) = app_for_fallback.get_webview_window("capture-overlay") {
            if !overlay.is_visible().unwrap_or(false) {
                let _ = overlay.show();
                focus_overlay(&overlay);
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
    if state.starting.swap(true, Ordering::SeqCst) {
        return Err("A capture is already starting.".to_string());
    }
    let _starting = StartingGuard(&state.starting);
    if app.get_webview_window("capture-overlay").is_some() {
        return Err("A capture is already open.".to_string());
    }
    let main = app
        .get_webview_window("main")
        .ok_or_else(|| "Main window is unavailable.".to_string())?;
    let cursor = main.cursor_position().map_err(|e| e.to_string())?;
    let cursor_x = cursor.x.round() as i32;
    let cursor_y = cursor.y.round() as i32;
    let monitors = main.available_monitors().unwrap_or_default();
    let bounds: Vec<CaptureRect> = monitors
        .iter()
        .map(|monitor| {
            let pos = monitor.position();
            let size = monitor.size();
            CaptureRect {
                x: pos.x,
                y: pos.y,
                width: size.width,
                height: size.height,
            }
        })
        .collect();
    let monitor = grab::monitor_under_cursor(cursor_x, cursor_y, &bounds)
        .and_then(|index| monitors.get(index).cloned())
        .or_else(|| main.current_monitor().ok().flatten())
        .ok_or_else(|| "No monitor found under the cursor.".to_string())?;
    let work = *monitor.work_area();
    let work_rect = CaptureRect {
        x: work.position.x,
        y: work.position.y,
        width: work.size.width,
        height: work.size.height,
    };
    let data_dir = state.data_dir.clone();
    ensure_dirs(&data_dir)?;
    let generation = state.generation.fetch_add(1, Ordering::SeqCst) + 1;
    if let Ok(mut pending) = state.pending.lock() {
        pending.take();
    }
    let _ = std::fs::remove_file(capture_buffer(&data_dir));
    main.hide().map_err(|e| e.to_string())?;
    tokio::time::sleep(Duration::from_millis(80)).await;

    let captured = match tauri::async_runtime::spawn_blocking(move || -> Result<(CaptureRect, PathBuf), String> {
        let image = grab::capture_region(work_rect)?;
        let path = capture_dir(&data_dir).join("buffer.png");
        image.save(&path).map_err(|e| e.to_string())?;
        crate::shelf::set_file_mode(&path);
        Ok((work_rect, path))
    })
    .await
    {
        Ok(Ok(value)) => value,
        Ok(Err(error)) => {
            show_main(&app, false);
            return Err(error);
        }
        Err(error) => {
            show_main(&app, false);
            return Err(error.to_string());
        }
    };

    let (work_rect, path) = captured;

    let pending = PendingCapture {
        path: path.to_string_lossy().to_string(),
        width: work_rect.width,
        height: work_rect.height,
        generation,
    };
    let mut slot = match state.pending.lock() {
        Ok(slot) => slot,
        Err(error) => {
            let _ = std::fs::remove_file(&path);
            show_main(&app, false);
            return Err(error.to_string());
        }
    };
    *slot = Some(pending.clone());
    drop(slot);

    if let Err(error) = open_overlay(
        &app,
        work_rect.x,
        work_rect.y,
        work_rect.width,
        work_rect.height,
        generation,
    ) {
        if let Ok(mut slot) = state.pending.lock() {
            slot.take();
        }
        let _ = std::fs::remove_file(&path);
        show_main(&app, false);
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
        focus_overlay(&overlay);
        let app_for_focus = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(60)).await;
            if let Some(window) = app_for_focus.get_webview_window("capture-overlay") {
                focus_overlay(&window);
            }
        });
    }
    Ok(())
}

#[tauri::command]
pub async fn capture_finish(
    app: AppHandle,
    state: State<'_, CaptureState>,
    rect: CaptureRect,
) -> Result<(), String> {
    let pending = state
        .pending
        .lock()
        .map_err(|e| e.to_string())?
        .take()
        .ok_or_else(|| "No capture is ready.".to_string())?;
    let path = pending.path.clone();
    let generation = pending.generation;

    let joined = tauri::async_runtime::spawn_blocking(move || -> Result<CaptureReady, String> {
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
            path: pending.path,
            width: normalized.width,
            height: normalized.height,
            size_bytes,
            generation,
        })
    })
    .await;

    let result = match joined {
        Ok(result) => result,
        Err(error) => {
            close_overlay(&app);
            show_main(&app, false);
            let _ = std::fs::remove_file(&path);
            let message = error.to_string();
            emit_error(&app, message.clone());
            return Err(message);
        }
    };

    close_overlay(&app);

    match result {
        Ok(payload) => {
            show_main(&app, true);
            let _ = app.emit_to("main", "capture-ready", payload);
            Ok(())
        }
        Err(error) => {
            show_main(&app, false);
            let _ = std::fs::remove_file(&path);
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
    show_main(&app, false);
    let _ = app.emit("capture-cancelled", ());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn set_file_mode_restricts_capture_buffer() {
        use std::os::unix::fs::PermissionsExt;
        let path = std::env::temp_dir().join(format!("kurobar-buffer-{}.png", uuid::Uuid::new_v4()));
        std::fs::write(&path, b"x").unwrap();
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644));
        crate::shelf::set_file_mode(&path);
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        let _ = std::fs::remove_file(&path);
        assert_eq!(mode & 0o777, 0o600);
    }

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
