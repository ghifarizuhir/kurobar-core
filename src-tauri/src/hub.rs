use tauri::{Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

fn known_page(page: &str) -> bool {
    matches!(page, "console" | "notes" | "reminders" | "devices" | "settings")
}

/// Opens the Hub window, or raises the existing one if it is already open.
/// The Hub is a second WebviewWindow in the same Tauri app: same Vite build
/// (via `index.html?window=hub`), same Rust backend, same SQLite database.
#[tauri::command]
pub fn open_hub(app: tauri::AppHandle, page: Option<String>) -> Result<(), String> {
    let page = page.filter(|p| known_page(p));

    if let Some(win) = app.get_webview_window("hub") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        if let Some(page) = page {
            let _ = win.emit("hub-navigate", page);
        }
        return Ok(());
    }

    let url = match page {
        Some(page) => format!("index.html?window=hub&page={page}"),
        None => "index.html?window=hub".to_string(),
    };

    let mut builder =
        WebviewWindowBuilder::new(&app, "hub", WebviewUrl::App(url.into()))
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

#[cfg(test)]
mod tests {
    use super::known_page;

    #[test]
    fn accepts_only_known_hub_pages() {
        for page in ["console", "notes", "reminders", "devices", "settings"] {
            assert!(known_page(page), "{page} should be accepted");
        }
        for page in ["", "unknown", "NOTES", "notes/../settings"] {
            assert!(!known_page(page), "{page} should be rejected");
        }
    }
}
