use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

/// Opens the Hub window, or raises the existing one if it is already open.
/// The Hub is a second WebviewWindow in the same Tauri app: same Vite build
/// (via `index.html?window=hub`), same Rust backend, same SQLite database.
#[tauri::command]
pub fn open_hub(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("hub") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        return Ok(());
    }

    let mut builder = WebviewWindowBuilder::new(
        &app,
        "hub",
        WebviewUrl::App("index.html?window=hub".into()),
    )
    .title("KuroBar")
    .inner_size(980.0, 740.0)
    .min_inner_size(820.0, 600.0)
    .resizable(true)
    .maximizable(true)
    .decorations(false)
    .center()
    .transparent(false)
    .visible(true);

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon).map_err(|e| e.to_string())?;
    }

    let _win = builder.build().map_err(|e| e.to_string())?;

    Ok(())
}
