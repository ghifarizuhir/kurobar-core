use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::Connection;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

use super::{
    capture_dir, cleanup_shelf_file, lock_db, set_file_mode, shelf_dir, thumbs_dir, ShelfState,
};
use crate::storage::StorageState;
use kurobar_store::{remove_shelf_item_db, shelf_item_by_uuid_db};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ShelfExportResult {
    pub saved: bool,
    pub file_name: Option<String>,
}

pub fn sanitize_export_name(display_name: &str) -> String {
    let replaced: String = display_name
        .chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
            {
                '_'
            } else {
                ch
            }
        })
        .collect();
    let trimmed = replaced.trim_end_matches([' ', '.']).trim_start_matches(' ');
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return "file".to_string();
    }
    let base = trimmed.split('.').next().unwrap_or(trimmed);
    let candidate = if is_reserved_windows_name(base) {
        format!("_{trimmed}")
    } else {
        trimmed.to_string()
    };
    truncate_export_name(&candidate, 120)
}

fn is_reserved_windows_name(base: &str) -> bool {
    let upper = base.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let bytes = upper.as_bytes();
    bytes.len() == 4
        && (upper.starts_with("COM") || upper.starts_with("LPT"))
        && bytes[3].is_ascii_digit()
        && bytes[3] != b'0'
}

fn truncate_export_name(name: &str, max_chars: usize) -> String {
    if name.chars().count() <= max_chars {
        return name.to_string();
    }
    let extension = Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| format!(".{ext}"))
        .filter(|ext| ext.chars().count() < max_chars)
        .unwrap_or_default();
    let budget = max_chars.saturating_sub(extension.chars().count());
    let stem: String = name.chars().take(budget).collect();
    let stem = stem.trim_end_matches([' ', '.']);
    if stem.is_empty() {
        format!("file{extension}")
    } else {
        format!("{stem}{extension}")
    }
}

pub fn choose_default_dir(
    kind: &str,
    picture: Option<PathBuf>,
    download: Option<PathBuf>,
    home: Option<PathBuf>,
) -> Option<PathBuf> {
    let candidates = if kind == "screenshot" {
        [picture, download, home]
    } else {
        [None, download, home]
    };
    candidates
        .into_iter()
        .flatten()
        .find(|directory| directory.is_dir())
}

fn canonical_or_existing(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

fn is_inside(path: &Path, root: &Path) -> bool {
    path == root || path.starts_with(root)
}

pub fn export_item_to(
    db: &Mutex<Connection>,
    shelf: &ShelfState,
    uuid: &str,
    destination: &Path,
) -> Result<String, String> {
    let _op_guard = shelf.lock_ops()?;
    let item = {
        let conn = lock_db(db)?;
        shelf_item_by_uuid_db(&conn, uuid)?
            .ok_or_else(|| "This item is no longer in the shelf.".to_string())?
    };
    let source = shelf_dir(&shelf.data_dir).join(&item.stored_name);
    if !source.is_file() {
        {
            let conn = lock_db(db)?;
            remove_shelf_item_db(&conn, uuid)?;
        }
        if let Some(thumb) = &item.thumb_name {
            cleanup_shelf_file(&thumbs_dir(&shelf.data_dir).join(thumb));
        }
        return Err("This file is no longer in the shelf.".to_string());
    }

    let file_name = destination
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .filter(|name| !name.is_empty())
        .ok_or_else(|| "Enter a valid file name.".to_string())?;
    let parent = destination
        .parent()
        .ok_or_else(|| "Choose an existing folder.".to_string())?;
    if !parent.is_dir() {
        return Err("Choose an existing folder.".to_string());
    }
    let parent = fs::canonicalize(parent)
        .map_err(|_| "Choose an existing folder.".to_string())?;
    let shelf_root = canonical_or_existing(&shelf_dir(&shelf.data_dir));
    let capture_root = canonical_or_existing(&capture_dir(&shelf.data_dir));
    if is_inside(&parent, &shelf_root) || is_inside(&parent, &capture_root) {
        return Err("Choose a folder outside KuroBar.".to_string());
    }
    let destination = parent.join(&file_name);

    let mut source_file = File::open(&source).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            "This file is no longer in the shelf.".to_string()
        } else {
            "Couldn't read this file from the shelf.".to_string()
        }
    })?;
    let temp_path = parent.join(format!(".{file_name}.{}.part", uuid::Uuid::new_v4()));
    let mut temp_file = open_export_temp(&temp_path)?;
    let copy_result = (|| -> Result<(), String> {
        io::copy(&mut source_file, &mut temp_file).map_err(|e| e.to_string())?;
        temp_file.sync_all().map_err(|e| e.to_string())?;
        Ok(())
    })();
    drop(temp_file);
    if copy_result.is_err() {
        let _ = fs::remove_file(&temp_path);
        return Err("Couldn't save a copy. Check the destination folder and try again.".to_string());
    }
    set_file_mode(&temp_path);
    if replace_destination(&temp_path, &destination).is_err() {
        let _ = fs::remove_file(&temp_path);
        return Err("Couldn't save a copy. Check the destination folder and try again.".to_string());
    }
    Ok(file_name)
}

fn open_export_temp(path: &Path) -> Result<File, String> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
        .open(path)
        .map_err(|_| "Couldn't save a copy. Check the destination folder and try again.".to_string())
}

#[cfg(not(target_os = "windows"))]
fn replace_destination(temp: &Path, destination: &Path) -> Result<(), String> {
    fs::rename(temp, destination).map_err(|error| error.to_string())
}

#[cfg(target_os = "windows")]
fn replace_destination(temp: &Path, destination: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    let source = wide(temp);
    let target = wide(destination);
    unsafe {
        MoveFileExW(
            PCWSTR(source.as_ptr()),
            PCWSTR(target.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
        .map_err(|error| error.to_string())
    }
}

fn focus_main(app: &AppHandle) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.set_focusable(true);
        let _ = main.set_focus();
        let _ = main.as_ref().set_focus();
    }
}

pub async fn export_item_dialog(
    app: AppHandle,
    storage: State<'_, StorageState>,
    shelf: State<'_, ShelfState>,
    uuid: String,
) -> Result<ShelfExportResult, String> {
    let item = {
        let conn = storage.conn.lock().map_err(|e| e.to_string())?;
        shelf_item_by_uuid_db(&conn, &uuid)?
            .ok_or_else(|| "This item is no longer in the shelf.".to_string())?
    };
    let default_name = sanitize_export_name(&item.display_name);
    let default_dir = choose_default_dir(
        &item.kind,
        app.path().picture_dir().ok(),
        app.path().download_dir().ok(),
        app.path().home_dir().ok(),
    );
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut builder = app.dialog().file().set_file_name(default_name);
    if let Some(directory) = default_dir {
        builder = builder.set_directory(directory);
    }
    builder.save_file(move |path| {
        let _ = tx.send(path);
    });
    let choice = rx.await.map_err(|e| e.to_string())?;
    focus_main(&app);
    let Some(file_path) = choice else {
        return Ok(ShelfExportResult {
            saved: false,
            file_name: None,
        });
    };
    let destination = file_path
        .into_path()
        .map_err(|_| "Choose a folder on this device.".to_string())?;
    let db = storage.conn.clone();
    let shelf_state = shelf.inner().clone();
    let file_name = tauri::async_runtime::spawn_blocking(move || {
        export_item_to(&db, &shelf_state, &uuid, &destination)
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(ShelfExportResult {
        saved: true,
        file_name: Some(file_name),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shelf::{capture_dir, ensure_dirs, shelf_dir, ShelfLimits, ShelfState};
    use kurobar_store::{add_shelf_items_db, init_connection, list_shelf_items_db, NewShelfItem};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    struct Fixture {
        dir: PathBuf,
        db: Arc<Mutex<rusqlite::Connection>>,
        shelf: ShelfState,
        source: PathBuf,
        dest_dir: PathBuf,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn fixture(display_name: &str, bytes: &[u8]) -> Fixture {
        let dir = std::env::temp_dir().join(format!("kurobar-export-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let conn = init_connection(&dir.join("notch.db")).unwrap();
        let data_dir = dir.join("app");
        let shelf = ShelfState {
            data_dir: data_dir.clone(),
            limits: ShelfLimits::default(),
            op_lock: Arc::new(Mutex::new(())),
        };
        ensure_dirs(&data_dir).unwrap();
        let source = shelf_dir(&data_dir).join("stored.bin");
        fs::write(&source, bytes).unwrap();
        let db = Arc::new(Mutex::new(conn));
        {
            let mut conn = db.lock().unwrap();
            add_shelf_items_db(
                &mut conn,
                &[NewShelfItem {
                    uuid: "a",
                    kind: "file",
                    stored_name: "stored.bin",
                    display_name,
                    thumb_name: None,
                    mime: None,
                    size_bytes: bytes.len() as i64,
                    width: None,
                    height: None,
                }],
                1,
            )
            .unwrap();
        }
        let dest_dir = dir.join("out");
        fs::create_dir_all(&dest_dir).unwrap();
        Fixture {
            dir,
            db,
            shelf,
            source,
            dest_dir,
        }
    }

    fn part_files(dir: &Path) -> usize {
        fs::read_dir(dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_file())
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".part"))
            .count()
    }

    #[test]
    fn sanitize_export_name_handles_illegal_and_reserved_names() {
        assert_eq!(sanitize_export_name("report: final?.pdf"), "report_ final_.pdf");
        assert_eq!(sanitize_export_name("a/b\\c.png"), "a_b_c.png");
        assert_eq!(sanitize_export_name("CON.txt"), "_CON.txt");
        assert_eq!(sanitize_export_name("lpt1"), "_lpt1");
        assert_eq!(sanitize_export_name(".."), "file");
        assert_eq!(sanitize_export_name(" name... "), "name");
        assert_eq!(sanitize_export_name(""), "file");
    }

    #[test]
    fn sanitize_export_name_truncates_long_unicode_and_keeps_extension() {
        let input = format!("{}.png", "é".repeat(200));
        let output = sanitize_export_name(&input);
        assert!(output.chars().count() <= 120);
        assert!(output.ends_with(".png"));
        assert!(output.chars().count() > 4);
        assert!(output.starts_with('é'));
    }

    #[cfg(unix)]
    #[test]
    fn export_temp_file_is_private_on_creation() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("kurobar-temp-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(".copy.part");
        let file = open_export_temp(&path).unwrap();
        drop(file);
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn choose_default_dir_uses_existing_directory_in_order() {
        let dir = std::env::temp_dir().join(format!("kurobar-dirs-{}", uuid::Uuid::new_v4()));
        let picture = dir.join("Pictures");
        let download = dir.join("Downloads");
        let home = dir.join("Home");
        let missing = dir.join("Missing");
        fs::create_dir_all(&picture).unwrap();
        fs::create_dir_all(&download).unwrap();
        fs::create_dir_all(&home).unwrap();

        assert_eq!(
            choose_default_dir(
                "screenshot",
                Some(picture.clone()),
                Some(download.clone()),
                Some(home.clone())
            ),
            Some(picture.clone())
        );
        assert_eq!(
            choose_default_dir(
                "screenshot",
                Some(missing.clone()),
                Some(download.clone()),
                Some(home.clone())
            ),
            Some(download.clone())
        );
        assert_eq!(
            choose_default_dir("file", Some(picture), Some(download.clone()), Some(home.clone())),
            Some(download.clone())
        );
        assert_eq!(
            choose_default_dir("file", None, None, Some(home.clone())),
            Some(home)
        );
        assert_eq!(choose_default_dir("file", None, None, Some(missing)), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_item_to_replaces_destination_and_keeps_the_shelf_item() {
        let fx = fixture("report.pdf", b"hello");
        let destination = fx.dest_dir.join("copy.pdf");
        fs::write(&destination, b"old").unwrap();

        let name = export_item_to(&fx.db, &fx.shelf, "a", &destination).unwrap();
        assert_eq!(name, "copy.pdf");
        assert_eq!(fs::read(&destination).unwrap(), b"hello");
        assert!(fx.source.exists());
        assert_eq!(list_shelf_items_db(&fx.db.lock().unwrap()).unwrap().len(), 1);
        assert_eq!(part_files(&fx.dest_dir), 0);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&destination).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn export_item_to_prunes_a_missing_source() {
        let fx = fixture("report.pdf", b"hello");
        fs::remove_file(&fx.source).unwrap();
        let destination = fx.dest_dir.join("copy.pdf");

        let error = export_item_to(&fx.db, &fx.shelf, "a", &destination).unwrap_err();
        assert!(error.contains("no longer in the shelf"));
        assert!(list_shelf_items_db(&fx.db.lock().unwrap()).unwrap().is_empty());
        assert!(!destination.exists());
    }

    #[test]
    fn export_item_to_rejects_destinations_inside_app_data() {
        let fx = fixture("report.pdf", b"hello");
        for destination in [
            shelf_dir(&fx.shelf.data_dir).join("copy.pdf"),
            capture_dir(&fx.shelf.data_dir).join("copy.pdf"),
        ] {
            let error = export_item_to(&fx.db, &fx.shelf, "a", &destination).unwrap_err();
            assert!(error.contains("outside KuroBar"));
            assert!(!destination.exists());
            assert!(fx.source.exists());
            assert_eq!(list_shelf_items_db(&fx.db.lock().unwrap()).unwrap().len(), 1);
        }
    }

    #[test]
    fn export_item_to_cleans_up_when_replace_fails() {
        let fx = fixture("report.pdf", b"hello");
        let directory_destination = fx.dest_dir.join("folder");
        fs::create_dir(&directory_destination).unwrap();
        assert!(export_item_to(&fx.db, &fx.shelf, "a", &directory_destination).is_err());
        assert_eq!(part_files(&fx.dest_dir), 0);
        assert!(fx.source.exists());
        assert_eq!(list_shelf_items_db(&fx.db.lock().unwrap()).unwrap().len(), 1);

        let missing_parent = fx.dest_dir.join("missing").join("copy.pdf");
        assert!(export_item_to(&fx.db, &fx.shelf, "a", &missing_parent).is_err());
        assert_eq!(part_files(&fx.dest_dir), 0);
        assert!(fx.source.exists());
        assert_eq!(list_shelf_items_db(&fx.db.lock().unwrap()).unwrap().len(), 1);
        let _ = &fx.dir;
    }

    #[test]
    fn export_item_to_rejects_unknown_uuid() {
        let fx = fixture("report.pdf", b"hello");
        let destination = fx.dest_dir.join("copy.pdf");
        let error = export_item_to(&fx.db, &fx.shelf, "nope", &destination).unwrap_err();
        assert!(error.contains("This item is no longer in the shelf."));
    }
}
