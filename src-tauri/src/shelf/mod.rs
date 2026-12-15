use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use serde::Serialize;
use tauri::State;

mod export;
pub use export::ShelfExportResult;

use crate::storage::StorageState;
use kurobar_store::{
    add_shelf_items_db, clear_shelf_items_db, list_shelf_items_db, remove_shelf_item_db,
    shelf_item_by_uuid_db, shelf_stats_db, NewShelfItem, ShelfItem, ShelfStats,
};

pub const MAX_ITEMS: i64 = 20;
pub const MAX_TOTAL_BYTES: i64 = 1024 * 1024 * 1024;
pub const MAX_FILE_BYTES: i64 = 512 * 1024 * 1024;
pub const MAX_DROP_FILES: usize = 10;

#[derive(Debug, Clone, Copy)]
pub struct ShelfLimits {
    pub max_items: i64,
    pub max_total_bytes: i64,
    pub max_file_bytes: i64,
    pub max_drop_files: usize,
}

impl Default for ShelfLimits {
    fn default() -> Self {
        Self {
            max_items: MAX_ITEMS,
            max_total_bytes: MAX_TOTAL_BYTES,
            max_file_bytes: MAX_FILE_BYTES,
            max_drop_files: MAX_DROP_FILES,
        }
    }
}

#[derive(Clone)]
pub struct ShelfState {
    pub data_dir: PathBuf,
    pub limits: ShelfLimits,
    pub op_lock: Arc<Mutex<()>>,
}

impl ShelfState {
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            limits: ShelfLimits::default(),
            op_lock: Arc::new(Mutex::new(())),
        }
    }

    fn lock_ops(&self) -> Result<MutexGuard<'_, ()>, String> {
        self.op_lock.lock().map_err(|e| e.to_string())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ShelfItemView {
    pub uuid: String,
    pub kind: String,
    pub display_name: String,
    pub mime: Option<String>,
    pub size_bytes: i64,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub created_at: i64,
    pub file_path: String,
    pub thumb_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ShelfStatsView {
    pub count: i64,
    pub total_bytes: i64,
    pub max_items: i64,
    pub max_total_bytes: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DropValidation {
    pub ok: bool,
    pub count: usize,
    pub total_bytes: i64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ShelfAddResult {
    pub added: Vec<ShelfItemView>,
    pub stats: ShelfStatsView,
}

#[derive(Debug)]
pub struct BatchPlan {
    files: Vec<PlannedFile>,
    total_bytes: i64,
}

#[derive(Debug)]
struct PlannedFile {
    path: PathBuf,
    size: i64,
}

pub fn shelf_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("shelf")
}

pub fn thumbs_dir(data_dir: &Path) -> PathBuf {
    shelf_dir(data_dir).join("thumbs")
}

pub fn capture_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("capture")
}

pub fn capture_buffer(data_dir: &Path) -> PathBuf {
    capture_dir(data_dir).join("buffer.png")
}

pub fn ensure_dirs(data_dir: &Path) -> Result<(), String> {
    for dir in [shelf_dir(data_dir), thumbs_dir(data_dir), capture_dir(data_dir)] {
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        set_dir_mode(&dir);
    }
    Ok(())
}

fn lock_db(
    db: &Mutex<rusqlite::Connection>,
) -> Result<MutexGuard<'_, rusqlite::Connection>, String> {
    db.lock().map_err(|e| e.to_string())
}

fn cleanup_shelf_file(path: &Path) {
    if let Err(error) = fs::remove_file(path) {
        if error.kind() != std::io::ErrorKind::NotFound {
            eprintln!("[PERF][SHELF] cleanup failed: {error}");
        }
    }
}

pub fn validate_batch(
    paths: &[String],
    stats: &ShelfStats,
    limits: ShelfLimits,
) -> Result<BatchPlan, DropValidation> {
    let count = paths.len();
    if count > limits.max_drop_files {
        return Err(reject(
            count,
            0,
            if limits.max_drop_files == 1 {
                "Add 1 file at a time.".to_string()
            } else {
                format!("Add up to {} files at a time.", limits.max_drop_files)
            },
        ));
    }
    if stats.count + count as i64 > limits.max_items {
        return Err(reject(count, 0, "Shelf is full. Remove some items first.".to_string()));
    }

    let mut files = Vec::with_capacity(count);
    let mut total_bytes: i64 = 0;
    for raw in paths {
        let path = PathBuf::from(raw);
        let link_meta = fs::symlink_metadata(&path)
            .map_err(|_| reject(count, total_bytes, "Couldn't read this file.".to_string()))?;
        if link_meta.file_type().is_symlink() || !link_meta.is_file() {
            return Err(reject(
                count,
                total_bytes,
                "Only files can be added. Folders and links aren't supported.".to_string(),
            ));
        }
        let canonical = fs::canonicalize(&path)
            .map_err(|_| reject(count, total_bytes, "Couldn't read this file.".to_string()))?;
        #[cfg(unix)]
        if canonical != path {
            return Err(reject(
                count,
                total_bytes,
                "Only files can be added. Folders and links aren't supported.".to_string(),
            ));
        }
        let meta = fs::metadata(&canonical)
            .map_err(|_| reject(count, total_bytes, "Couldn't read this file.".to_string()))?;
        if !meta.is_file() {
            return Err(reject(
                count,
                total_bytes,
                "Only files can be added. Folders and links aren't supported.".to_string(),
            ));
        }
        let size = i64::try_from(meta.len())
            .map_err(|_| reject(count, total_bytes, "This file is too large for the shelf.".to_string()))?;
        if size > limits.max_file_bytes {
            return Err(reject(
                count,
                total_bytes,
                "This file is too large for the shelf (512 MB maximum).".to_string(),
            ));
        }
        total_bytes = total_bytes
            .checked_add(size)
            .ok_or_else(|| reject(count, total_bytes, "This file is too large for the shelf.".to_string()))?;
        if stats.total_bytes.saturating_add(total_bytes) > limits.max_total_bytes {
            return Err(reject(
                count,
                total_bytes,
                "Shelf is full. The 1 GB limit has been reached.".to_string(),
            ));
        }
        files.push(PlannedFile {
            path: canonical,
            size,
        });
    }

    Ok(BatchPlan { files, total_bytes })
}

fn reject(count: usize, total_bytes: i64, error: String) -> DropValidation {
    DropValidation {
        ok: false,
        count,
        total_bytes,
        error: Some(error),
    }
}

fn stats_view(stats: &ShelfStats, limits: ShelfLimits) -> ShelfStatsView {
    ShelfStatsView {
        count: stats.count,
        total_bytes: stats.total_bytes,
        max_items: limits.max_items,
        max_total_bytes: limits.max_total_bytes,
    }
}

fn item_view(item: &ShelfItem, shelf: &ShelfState) -> ShelfItemView {
    let file_path = shelf_dir(&shelf.data_dir).join(&item.stored_name);
    let thumb_path = item
        .thumb_name
        .as_ref()
        .map(|name| thumbs_dir(&shelf.data_dir).join(name));
    ShelfItemView {
        uuid: item.uuid.clone(),
        kind: item.kind.clone(),
        display_name: item.display_name.clone(),
        mime: item.mime.clone(),
        size_bytes: item.size_bytes,
        width: item.width,
        height: item.height,
        created_at: item.created_at,
        file_path: file_path.to_string_lossy().to_string(),
        thumb_path: thumb_path.map(|path| path.to_string_lossy().to_string()),
    }
}

pub fn add_files(
    db: &Mutex<rusqlite::Connection>,
    shelf: &ShelfState,
    paths: &[String],
    now_ts: i64,
) -> Result<ShelfAddResult, String> {
    let _op_guard = shelf.lock_ops()?;
    ensure_dirs(&shelf.data_dir)?;
    let stats = {
        let conn = lock_db(db)?;
        shelf_stats_db(&conn)?
    };
    let plan = validate_batch(paths, &stats, shelf.limits).map_err(|validation| {
        validation
            .error
            .unwrap_or_else(|| "These files can't be added.".into())
    })?;

    struct PendingFile {
        uuid: String,
        mime: Option<String>,
        stored_name: String,
        display_name: String,
        size_bytes: i64,
        temp: PathBuf,
        dest: PathBuf,
        thumb_name: Option<String>,
        width: Option<i64>,
        height: Option<i64>,
    }

    let mut pending: Vec<PendingFile> = Vec::new();
    let added = (|| -> Result<Vec<ShelfItem>, String> {
        let mut actual_total: i64 = 0;
        for file in &plan.files {
            let uuid = uuid::Uuid::now_v7().to_string();
            let ext = safe_extension(&file.path);
            let stored_name = format!("{uuid}.{ext}");
            let dest = shelf_dir(&shelf.data_dir).join(&stored_name);
            let temp = shelf_dir(&shelf.data_dir).join(format!("{uuid}.part"));
            let mime = mime_guess::from_path(&file.path)
                .first_raw()
                .map(str::to_string);
            pending.push(PendingFile {
                uuid,
                mime,
                stored_name,
                display_name: file
                    .path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_else(|| "file".to_string()),
                size_bytes: file.size,
                temp,
                dest,
                thumb_name: None,
                width: None,
                height: None,
            });
            let current = pending.last_mut().expect("pending file");
            fs::copy(&file.path, &current.temp).map_err(|e| e.to_string())?;
            let actual = i64::try_from(
                fs::metadata(&current.temp)
                    .map_err(|e| e.to_string())?
                    .len(),
            )
            .map_err(|_| "This file is too large for the shelf.".to_string())?;
            if actual > shelf.limits.max_file_bytes
                || stats
                    .total_bytes
                    .saturating_add(actual_total)
                    .saturating_add(actual)
                    > shelf.limits.max_total_bytes
            {
                return Err("Shelf is full. Remove some items first.".to_string());
            }
            actual_total = actual_total.saturating_add(actual);
            current.size_bytes = actual;
            set_file_mode(&current.temp);
        }

        for file in &pending {
            fs::rename(&file.temp, &file.dest).map_err(|e| e.to_string())?;
            set_file_mode(&file.dest);
        }

        for file in &mut pending {
            let (width, height, thumb_name) = thumbnail_for(
                &file.dest,
                &file.uuid,
                &shelf.data_dir,
                file.size_bytes,
                file.mime.as_deref(),
            );
            file.width = width;
            file.height = height;
            file.thumb_name = thumb_name;
        }

        let mut conn = lock_db(db)?;
        let current_stats = shelf_stats_db(&conn)?;
        if current_stats.count + pending.len() as i64 > shelf.limits.max_items {
            return Err("Shelf is full. Remove some items first.".to_string());
        }
        let pending_bytes = pending
            .iter()
            .fold(0i64, |total, file| total.saturating_add(file.size_bytes));
        if current_stats
            .total_bytes
            .saturating_add(pending_bytes)
            > shelf.limits.max_total_bytes
        {
            return Err("Shelf is full. The 1 GB limit has been reached.".to_string());
        }
        let new_items: Vec<NewShelfItem<'_>> = pending
            .iter()
            .map(|file| NewShelfItem {
                uuid: &file.uuid,
                kind: "file",
                stored_name: &file.stored_name,
                display_name: &file.display_name,
                thumb_name: file.thumb_name.as_deref(),
                mime: file.mime.as_deref(),
                size_bytes: file.size_bytes,
                width: file.width,
                height: file.height,
            })
            .collect();
        add_shelf_items_db(&mut conn, &new_items, now_ts)
    })();

    let added = match added {
        Ok(items) => items,
        Err(error) => {
            for file in &pending {
                let _ = fs::remove_file(&file.temp);
                let _ = fs::remove_file(&file.dest);
                if let Some(thumb) = &file.thumb_name {
                    let _ = fs::remove_file(thumbs_dir(&shelf.data_dir).join(thumb));
                }
            }
            return Err(error);
        }
    };
    let stats = {
        let conn = lock_db(db)?;
        shelf_stats_db(&conn)?
    };
    Ok(ShelfAddResult {
        added: added.iter().map(|item| item_view(item, shelf)).collect(),
        stats: stats_view(&stats, shelf.limits),
    })
}

fn safe_extension(path: &Path) -> String {
    path.extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
        .filter(|ext| !ext.is_empty() && ext.len() <= 8 && ext.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or_else(|| "bin".to_string())
}

fn thumbnail_for(
    dest: &Path,
    uuid: &str,
    data_dir: &Path,
    size: i64,
    mime: Option<&str>,
) -> (Option<i64>, Option<i64>, Option<String>) {
    if !mime.is_some_and(|value| value.starts_with("image/")) || size > 20 * 1024 * 1024 {
        return (None, None, None);
    }
    let Ok(image) = image::open(dest) else {
        return (None, None, None);
    };
    let width = i64::from(image.width());
    let height = i64::from(image.height());
    let thumb_name = format!("{uuid}.png");
    let thumb_path = thumbs_dir(data_dir).join(&thumb_name);
    let thumb = image.thumbnail(160, 120);
    if thumb.save(&thumb_path).is_err() {
        return (Some(width), Some(height), None);
    }
    set_file_mode(&thumb_path);
    (Some(width), Some(height), Some(thumb_name))
}

pub fn save_capture(
    db: &Mutex<rusqlite::Connection>,
    shelf: &ShelfState,
    now_ts: i64,
) -> Result<ShelfItemView, String> {
    let _op_guard = shelf.lock_ops()?;
    ensure_dirs(&shelf.data_dir)?;
    let buffer = capture_buffer(&shelf.data_dir);
    let meta = fs::metadata(&buffer).map_err(|_| "No screenshot is waiting to be saved.".to_string())?;
    let size = i64::try_from(meta.len()).map_err(|_| "This screenshot is too large to save.".to_string())?;
    {
        let conn = lock_db(db)?;
        let stats = shelf_stats_db(&conn)?;
        if stats.count + 1 > shelf.limits.max_items {
            return Err("Shelf is full. Remove some items first.".to_string());
        }
        if stats.total_bytes.saturating_add(size) > shelf.limits.max_total_bytes {
            return Err("Shelf is full. The 1 GB limit has been reached.".to_string());
        }
    }
    let (width, height) = image::image_dimensions(&buffer)
        .map(|(w, h)| (i64::from(w), i64::from(h)))
        .map_err(|e| e.to_string())?;
    let uuid = uuid::Uuid::now_v7().to_string();
    let stored_name = format!("{uuid}.png");
    let display_name = format!("Screenshot {width}×{height}.png");
    let dest = shelf_dir(&shelf.data_dir).join(&stored_name);
    if let Err(error) = fs::copy(&buffer, &dest) {
        let _ = fs::remove_file(&dest);
        return Err(error.to_string());
    }
    set_file_mode(&dest);
    let thumb_name = {
        let thumb_path = thumbs_dir(&shelf.data_dir).join(format!("{uuid}.png"));
        image::open(&dest)
            .and_then(|image| image.thumbnail(160, 120).save(&thumb_path))
            .ok()
            .map(|_| {
                set_file_mode(&thumb_path);
                format!("{uuid}.png")
            })
    };
    let result = (|| -> Result<Vec<ShelfItem>, String> {
        let mut conn = lock_db(db)?;
        let stats = shelf_stats_db(&conn)?;
        if stats.count + 1 > shelf.limits.max_items {
            return Err("Shelf is full. Remove some items first.".to_string());
        }
        if stats.total_bytes.saturating_add(size) > shelf.limits.max_total_bytes {
            return Err("Shelf is full. The 1 GB limit has been reached.".to_string());
        }
        let item = NewShelfItem {
            uuid: &uuid,
            kind: "screenshot",
            stored_name: &stored_name,
            display_name: &display_name,
            thumb_name: thumb_name.as_deref(),
            mime: Some("image/png"),
            size_bytes: size,
            width: Some(width),
            height: Some(height),
        };
        add_shelf_items_db(&mut conn, &[item], now_ts)
    })();
    match result {
        Ok(items) => {
            let _ = fs::remove_file(&buffer);
            items
                .first()
                .map(|row| item_view(row, shelf))
                .ok_or_else(|| "Couldn't save this screenshot.".to_string())
        }
        Err(error) => {
            let _ = fs::remove_file(&dest);
            if let Some(thumb) = thumb_name {
                let _ = fs::remove_file(thumbs_dir(&shelf.data_dir).join(thumb));
            }
            Err(error)
        }
    }
}

pub fn remove_item(
    db: &Mutex<rusqlite::Connection>,
    shelf: &ShelfState,
    uuid: &str,
) -> Result<(), String> {
    let _op_guard = shelf.lock_ops()?;
    let item = {
        let conn = lock_db(db)?;
        let item = shelf_item_by_uuid_db(&conn, uuid)?
            .ok_or_else(|| "This item is no longer in the shelf.".to_string())?;
        remove_shelf_item_db(&conn, uuid)?;
        item
    };
    cleanup_shelf_file(&shelf_dir(&shelf.data_dir).join(&item.stored_name));
    if let Some(thumb) = item.thumb_name {
        cleanup_shelf_file(&thumbs_dir(&shelf.data_dir).join(thumb));
    }
    Ok(())
}

pub fn clear(db: &Mutex<rusqlite::Connection>, shelf: &ShelfState) -> Result<(), String> {
    let _op_guard = shelf.lock_ops()?;
    {
        let conn = lock_db(db)?;
        clear_shelf_items_db(&conn)?;
    }
    let dir = shelf_dir(&shelf.data_dir);
    if dir.exists() {
        if let Err(error) = fs::remove_dir_all(&dir) {
            eprintln!("[PERF][SHELF] clear cleanup failed: {error}");
        }
    }
    ensure_dirs(&shelf.data_dir)
}

pub fn reconcile(conn: &mut rusqlite::Connection, shelf: &ShelfState) -> Result<(), String> {
    ensure_dirs(&shelf.data_dir)?;
    let _ = fs::remove_file(capture_buffer(&shelf.data_dir));

    let rows = list_shelf_items_db(conn)?;
    let mut referenced_files = std::collections::HashSet::new();
    let mut referenced_thumbs = std::collections::HashSet::new();
    for item in &rows {
        let file = shelf_dir(&shelf.data_dir).join(&item.stored_name);
        if !file.exists() {
            remove_shelf_item_db(conn, &item.uuid)?;
            continue;
        }
        referenced_files.insert(item.stored_name.clone());
        if let Some(thumb) = &item.thumb_name {
            referenced_thumbs.insert(thumb.clone());
        }
    }

    for entry in fs::read_dir(shelf_dir(&shelf.data_dir)).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if !referenced_files.contains(&name) {
            let _ = fs::remove_file(path);
        }
    }
    for entry in fs::read_dir(thumbs_dir(&shelf.data_dir)).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().to_string();
        if !referenced_thumbs.contains(&name) {
            let _ = fs::remove_file(entry.path());
        }
    }
    Ok(())
}

#[cfg(unix)]
fn set_dir_mode(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o700));
}

#[cfg(not(unix))]
fn set_dir_mode(_path: &Path) {}

#[cfg(unix)]
pub(crate) fn set_file_mode(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
pub(crate) fn set_file_mode(_path: &Path) {}

#[tauri::command]
pub fn shelf_list(
    storage: State<StorageState>,
    shelf: State<ShelfState>,
) -> Result<Vec<ShelfItemView>, String> {
    let conn = storage.conn.lock().map_err(|e| e.to_string())?;
    Ok(list_shelf_items_db(&conn)?
        .iter()
        .map(|item| item_view(item, &shelf))
        .collect())
}

#[tauri::command]
pub fn shelf_stats(
    storage: State<StorageState>,
    shelf: State<ShelfState>,
) -> Result<ShelfStatsView, String> {
    let conn = storage.conn.lock().map_err(|e| e.to_string())?;
    Ok(stats_view(&shelf_stats_db(&conn)?, shelf.limits))
}

#[tauri::command]
pub async fn shelf_save_capture(
    storage: State<'_, StorageState>,
    shelf: State<'_, ShelfState>,
) -> Result<ShelfItemView, String> {
    let db = storage.conn.clone();
    let shelf = shelf.inner().clone();
    tauri::async_runtime::spawn_blocking(move || save_capture(&db, &shelf, kurobar_store::now_unix()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn shelf_discard_capture(shelf: State<ShelfState>) -> Result<(), String> {
    let buffer = capture_buffer(&shelf.data_dir);
    match fs::remove_file(buffer) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

#[tauri::command]
pub fn shelf_validate_drop(
    storage: State<StorageState>,
    shelf: State<ShelfState>,
    paths: Vec<String>,
) -> Result<DropValidation, String> {
    let conn = storage.conn.lock().map_err(|e| e.to_string())?;
    let stats = shelf_stats_db(&conn)?;
    match validate_batch(&paths, &stats, shelf.limits) {
        Ok(plan) => Ok(DropValidation {
            ok: true,
            count: paths.len(),
            total_bytes: plan.total_bytes,
            error: None,
        }),
        Err(validation) => Ok(validation),
    }
}

#[tauri::command]
pub async fn shelf_add_files(
    storage: State<'_, StorageState>,
    shelf: State<'_, ShelfState>,
    paths: Vec<String>,
) -> Result<ShelfAddResult, String> {
    let db = storage.conn.clone();
    let shelf = shelf.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        add_files(&db, &shelf, &paths, kurobar_store::now_unix())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn shelf_export_item(
    app: tauri::AppHandle,
    storage: State<'_, StorageState>,
    shelf: State<'_, ShelfState>,
    uuid: String,
) -> Result<ShelfExportResult, String> {
    export::export_item_dialog(app, storage, shelf, uuid).await
}

#[tauri::command]
pub async fn shelf_remove_item(
    storage: State<'_, StorageState>,
    shelf: State<'_, ShelfState>,
    uuid: String,
) -> Result<(), String> {
    let db = storage.conn.clone();
    let shelf = shelf.inner().clone();
    tauri::async_runtime::spawn_blocking(move || remove_item(&db, &shelf, &uuid))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn shelf_clear(
    storage: State<'_, StorageState>,
    shelf: State<'_, ShelfState>,
) -> Result<(), String> {
    let db = storage.conn.clone();
    let shelf = shelf.inner().clone();
    tauri::async_runtime::spawn_blocking(move || clear(&db, &shelf))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbaImage;
    use kurobar_store::{init_connection, list_shelf_items_db, now_unix, NewShelfItem};
    use std::sync::{Arc, Mutex};

    struct TestShelf {
        dir: PathBuf,
        db: Arc<Mutex<rusqlite::Connection>>,
        shelf: ShelfState,
    }

    impl Drop for TestShelf {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    impl TestShelf {
        fn lock(&self) -> std::sync::MutexGuard<'_, rusqlite::Connection> {
            self.db.lock().unwrap()
        }
    }

    fn test_shelf(limits: ShelfLimits) -> TestShelf {
        let dir = std::env::temp_dir().join(format!("kurobar-shelf-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let conn = init_connection(&dir.join("notch.db")).unwrap();
        let shelf = ShelfState {
            data_dir: dir.clone(),
            limits,
            op_lock: Arc::new(Mutex::new(())),
        };
        ensure_dirs(&dir).unwrap();
        TestShelf {
            dir,
            db: Arc::new(Mutex::new(conn)),
            shelf,
        }
    }

    fn write_file(dir: &Path, name: &str, bytes: usize) -> String {
        let path = dir.join(name);
        fs::write(&path, vec![7u8; bytes]).unwrap();
        path.to_string_lossy().to_string()
    }

    fn add_item(test: &TestShelf, uuid: &str, file_name: &str) -> PathBuf {
        let file = shelf_dir(&test.shelf.data_dir).join(file_name);
        fs::write(&file, b"x").unwrap();
        {
            let mut conn = test.lock();
            add_shelf_items_db(
                &mut conn,
                &[NewShelfItem {
                    uuid,
                    kind: "file",
                    stored_name: file_name,
                    display_name: file_name,
                    thumb_name: None,
                    mime: None,
                    size_bytes: 1,
                    width: None,
                    height: None,
                }],
                now_unix(),
            )
            .unwrap();
        }
        file
    }

    #[test]
    fn validate_batch_rejects_a_directory_and_a_symlink() {
        let test = test_shelf(ShelfLimits::default());
        let file = write_file(&test.dir, "ok.txt", 4);
        let dir = test.dir.join("folder");
        fs::create_dir(&dir).unwrap();
        let mut paths = vec![file, dir.to_string_lossy().to_string()];
        #[cfg(unix)]
        {
            let link = test.dir.join("link.txt");
            std::os::unix::fs::symlink(test.dir.join("ok.txt"), &link).unwrap();
            paths.push(link.to_string_lossy().to_string());
        }
        let stats = ShelfStats {
            count: 0,
            total_bytes: 0,
        };
        let validation = validate_batch(&paths, &stats, test.shelf.limits).unwrap_err();
        assert!(!validation.ok);
        assert!(validation.error.unwrap().contains("Folders and links"));
    }

    #[cfg(unix)]
    #[test]
    fn validate_batch_rejects_a_symlinked_parent() {
        let test = test_shelf(ShelfLimits::default());
        let real = test.dir.join("real");
        fs::create_dir(&real).unwrap();
        let file = real.join("ok.txt");
        fs::write(&file, b"x").unwrap();
        let link = test.dir.join("linked");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let path = link.join("ok.txt");
        let stats = ShelfStats {
            count: 0,
            total_bytes: 0,
        };
        let validation =
            validate_batch(&[path.to_string_lossy().to_string()], &stats, test.shelf.limits)
                .unwrap_err();
        assert!(validation.error.unwrap().contains("Folders and links"));
    }

    #[test]
    fn validate_batch_rejects_oversized_and_too_many_files() {
        let test = test_shelf(ShelfLimits {
            max_items: 1,
            max_total_bytes: 4,
            max_file_bytes: 4,
            max_drop_files: 1,
        });
        let big = write_file(&test.dir, "big.bin", 10);
        let stats = ShelfStats {
            count: 0,
            total_bytes: 0,
        };
        let validation = validate_batch(&[big], &stats, test.shelf.limits).unwrap_err();
        assert!(validation.error.unwrap().contains("too large"));

        let a = write_file(&test.dir, "a.bin", 1);
        let b = write_file(&test.dir, "b.bin", 1);
        let stats = ShelfStats {
            count: 0,
            total_bytes: 0,
        };
        let validation = validate_batch(&[a, b], &stats, test.shelf.limits).unwrap_err();
        assert!(validation.error.unwrap().contains("1 file at a time"));

        let full = ShelfStats {
            count: 1,
            total_bytes: 0,
        };
        let one = write_file(&test.dir, "one.bin", 1);
        let validation = validate_batch(&[one], &full, test.shelf.limits).unwrap_err();
        assert!(validation.error.unwrap().contains("Shelf is full"));
    }

    #[test]
    fn add_files_is_atomic_when_a_later_path_fails() {
        let test = test_shelf(ShelfLimits::default());
        let good = write_file(&test.dir, "good.txt", 4);
        let dir = test.dir.join("folder");
        fs::create_dir(&dir).unwrap();
        let err = add_files(
            &test.db,
            &test.shelf,
            &[good, dir.to_string_lossy().to_string()],
            now_unix(),
        )
        .unwrap_err();
        assert!(err.contains("Folders"));
        assert!(list_shelf_items_db(&test.lock()).unwrap().is_empty());
        assert_eq!(
            fs::read_dir(shelf_dir(&test.shelf.data_dir))
                .unwrap()
                .filter_map(Result::ok)
                .filter(|entry| entry.path().is_file())
                .count(),
            0
        );
    }

    #[test]
    fn save_capture_moves_the_buffer_and_creates_a_thumbnail() {
        let test = test_shelf(ShelfLimits::default());
        let buffer = capture_buffer(&test.shelf.data_dir);
        RgbaImage::new(16, 16).save(&buffer).unwrap();
        let item = save_capture(&test.db, &test.shelf, now_unix()).unwrap();
        assert_eq!(item.kind, "screenshot");
        assert!(Path::new(&item.file_path).exists());
        assert!(Path::new(item.thumb_path.as_ref().unwrap()).exists());
        assert!(!buffer.exists());
        assert_eq!(shelf_stats_db(&test.lock()).unwrap().count, 1);
    }

    #[test]
    fn save_capture_keeps_the_buffer_when_the_row_cannot_be_inserted() {
        let test = test_shelf(ShelfLimits::default());
        let buffer = capture_buffer(&test.shelf.data_dir);
        RgbaImage::new(16, 16).save(&buffer).unwrap();
        test.lock()
            .execute_batch(
                "CREATE TRIGGER fail_shelf BEFORE INSERT ON shelf_items
                 BEGIN SELECT RAISE(ABORT, 'no'); END;",
            )
            .unwrap();

        assert!(save_capture(&test.db, &test.shelf, now_unix()).is_err());
        assert!(buffer.exists());
        assert!(list_shelf_items_db(&test.lock()).unwrap().is_empty());
        assert_eq!(
            fs::read_dir(shelf_dir(&test.shelf.data_dir))
                .unwrap()
                .filter_map(Result::ok)
                .filter(|entry| entry.path().is_file())
                .count(),
            0
        );
    }

    #[test]
    fn reconcile_removes_missing_rows_and_orphan_files() {
        let test = test_shelf(ShelfLimits::default());
        let file = shelf_dir(&test.shelf.data_dir).join("keep.bin");
        fs::write(&file, b"x").unwrap();
        {
            let mut conn = test.lock();
            add_shelf_items_db(
                &mut conn,
                &[NewShelfItem {
                    uuid: "a",
                    kind: "file",
                    stored_name: "keep.bin",
                    display_name: "keep.bin",
                    thumb_name: None,
                    mime: None,
                    size_bytes: 1,
                    width: None,
                    height: None,
                }],
                now_unix(),
            )
            .unwrap();
        }
        fs::remove_file(&file).unwrap();
        let orphan = shelf_dir(&test.shelf.data_dir).join("orphan.bin");
        fs::write(&orphan, b"y").unwrap();

        {
            let mut conn = test.lock();
            reconcile(&mut conn, &test.shelf).unwrap();
        }
        assert!(list_shelf_items_db(&test.lock()).unwrap().is_empty());
        assert!(!orphan.exists());
    }

    #[test]
    fn remove_and_clear_clean_up_files() {
        let test = test_shelf(ShelfLimits::default());
        let file = add_item(&test, "a", "keep.bin");
        remove_item(&test.db, &test.shelf, "a").unwrap();
        assert!(!file.exists());
        assert!(list_shelf_items_db(&test.lock()).unwrap().is_empty());

        let second = add_item(&test, "b", "second.bin");
        clear(&test.db, &test.shelf).unwrap();
        assert!(!second.exists());
        assert!(list_shelf_items_db(&test.lock()).unwrap().is_empty());
    }

    #[test]
    fn remove_item_keeps_file_when_row_delete_fails() {
        let test = test_shelf(ShelfLimits::default());
        let file = add_item(&test, "a", "keep.bin");
        test.lock()
            .execute_batch(
                "CREATE TRIGGER fail_remove BEFORE DELETE ON shelf_items
                 BEGIN SELECT RAISE(ABORT, 'no'); END;",
            )
            .unwrap();

        assert!(remove_item(&test.db, &test.shelf, "a").is_err());
        assert!(file.exists());
        assert_eq!(list_shelf_items_db(&test.lock()).unwrap().len(), 1);

        test.lock().execute_batch("DROP TRIGGER fail_remove;").unwrap();
        remove_item(&test.db, &test.shelf, "a").unwrap();
        assert!(!file.exists());
        assert!(list_shelf_items_db(&test.lock()).unwrap().is_empty());
    }

    #[test]
    fn clear_keeps_files_when_row_delete_fails() {
        let test = test_shelf(ShelfLimits::default());
        let file = add_item(&test, "a", "keep.bin");
        test.lock()
            .execute_batch(
                "CREATE TRIGGER fail_clear BEFORE DELETE ON shelf_items
                 BEGIN SELECT RAISE(ABORT, 'no'); END;",
            )
            .unwrap();

        assert!(clear(&test.db, &test.shelf).is_err());
        assert!(file.exists());
        assert_eq!(list_shelf_items_db(&test.lock()).unwrap().len(), 1);

        test.lock().execute_batch("DROP TRIGGER fail_clear;").unwrap();
        clear(&test.db, &test.shelf).unwrap();
        assert!(!file.exists());
        assert!(list_shelf_items_db(&test.lock()).unwrap().is_empty());
    }

    #[test]
    fn remove_item_removes_row_even_if_file_is_missing() {
        let test = test_shelf(ShelfLimits::default());
        let file = add_item(&test, "a", "missing.bin");
        fs::remove_file(&file).unwrap();
        remove_item(&test.db, &test.shelf, "a").unwrap();
        assert!(list_shelf_items_db(&test.lock()).unwrap().is_empty());
    }
}
