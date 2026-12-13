//! Headless smoke test for the desktop sync engine.
//!
//! It reuses the pairing/keys created by `kurobar-cli` (two store.json files)
//! but creates two real `kurobar-store` SQLite databases and runs the same
//! `SyncEngine` the Tauri app uses. This is a test utility, not a product
//! binary.
//!
//! Usage:
//!   sync-smoke --dir-a A --dir-b B --store-a A/store.json --store-b B/store.json

use kurobar_lib::sync::config::SyncConfig;
use kurobar_lib::sync::engine::SyncEngine;
use kurobar_store::{
    add_note_item_db, get_note_db, init_connection, list_notes_db, now_unix, set_state,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Debug, Deserialize)]
struct CliStore {
    relay: String,
    space_id: String,
    device_id: String,
    device_name: String,
    platform: String,
    ed25519_secret: String,
    ed25519_public: String,
    x25519_secret: String,
    x25519_public: String,
    space_key: String,
    epoch: u32,
}

impl CliStore {
    fn load(path: &Path) -> Result<Self, Box<dyn Error>> {
        let raw = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&raw)?)
    }

    fn sync_config(&self) -> SyncConfig {
        SyncConfig {
            relay_url: self.relay.clone(),
            space_id: self.space_id.clone(),
            device_id: self.device_id.clone(),
            device_name: self.device_name.clone(),
            platform: self.platform.clone(),
            ed25519_secret: self.ed25519_secret.clone(),
            ed25519_public: self.ed25519_public.clone(),
            x25519_secret: self.x25519_secret.clone(),
            x25519_public: self.x25519_public.clone(),
            space_key: self.space_key.clone(),
            epoch: self.epoch,
            space_keys: Vec::new(),
        }
    }
}

fn args() -> HashMap<String, PathBuf> {
    let mut map = HashMap::new();
    let mut values = std::env::args().skip(1);
    while let Some(key) = values.next() {
        if let Some(value) = values.next() {
            map.insert(key, PathBuf::from(value));
        }
    }
    map
}

fn open_store(
    dir: &Path,
    device_id: &str,
) -> Result<Arc<Mutex<rusqlite::Connection>>, Box<dyn Error>> {
    std::fs::create_dir_all(dir)?;
    let conn = init_connection(&dir.join("notch.db"))?;
    // The relay registration came from the CLI store, so the desktop DB must
    // use the same device id. A fresh DB has no entities, so no outbox rewrite
    // is needed.
    set_state(&conn, "device_id", device_id)?;
    set_state(&conn, "hlc_wall", "0")?;
    set_state(&conn, "hlc_counter", "0")?;
    let note = get_note_db(&conn)?;
    if !note.content.is_empty() {
        return Err("fresh smoke DB unexpectedly has a legacy note".into());
    }
    Ok(Arc::new(Mutex::new(conn)))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let args = args();
    let dir_a = args.get("--dir-a").ok_or("--dir-a is required")?.clone();
    let dir_b = args.get("--dir-b").ok_or("--dir-b is required")?.clone();
    let store_a = CliStore::load(args.get("--store-a").ok_or("--store-a is required")?)?;
    let store_b = CliStore::load(args.get("--store-b").ok_or("--store-b is required")?)?;

    let db_a = open_store(&dir_a, &store_a.device_id)?;
    let db_b = open_store(&dir_b, &store_b.device_id)?;
    let config_a = store_a.sync_config();
    let config_b = store_b.sync_config();

    {
        let mut conn = db_a.lock().unwrap();
        add_note_item_db(&mut conn, "desktop A -> B", now_unix())?;
    }
    let mut engine_a = SyncEngine::new(config_a.clone(), db_a.clone())?;
    engine_a.sync_once().await?;
    let mut engine_b = SyncEngine::new(config_b.clone(), db_b.clone())?;
    engine_b.sync_once().await?;
    {
        let conn = db_b.lock().unwrap();
        let notes = list_notes_db(&conn)?;
        if !notes.iter().any(|note| note.content == "desktop A -> B") {
            return Err(format!("B did not receive A's note: {notes:?}").into());
        }
    }

    {
        let mut conn = db_b.lock().unwrap();
        add_note_item_db(&mut conn, "desktop B -> A", now_unix())?;
    }
    engine_b.sync_once().await?;
    engine_a.sync_once().await?;
    {
        let conn = db_a.lock().unwrap();
        let notes = list_notes_db(&conn)?;
        if !notes.iter().any(|note| note.content == "desktop B -> A") {
            return Err(format!("A did not receive B's note: {notes:?}").into());
        }
    }

    println!("PASS: desktop sync engine two-way");
    Ok(())
}
