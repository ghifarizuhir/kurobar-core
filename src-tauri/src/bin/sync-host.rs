//! Headless host harness for the mobile sync e2e.
//!
//! This is a test utility, not a product binary. It drives the same
//! `kurobar-client` code as the desktop app so a script can create a space,
//! print a pairing URI, approve the phone, and sync notes without a GUI.
//!
//! Usage:
//!   sync-host --dir DIR --relay URL --pair [--name desktop-a]
//!   sync-host --dir DIR --note "text"
//!   sync-host --dir DIR --sync 60
//!   sync-host --dir DIR --devices
//!   sync-host --dir DIR --revoke DEVICE_ID

use kurobar_client::keys::rotate_space_key;
use kurobar_client::presence::{
    open_command, seal_status, MediaStatus, NotchPresence, RemoteAction, SealedBlob, StatusPayload,
    VolumeStatus, STATUS_KIND_NOTCH, STATUS_PROTOCOL_VERSION,
};
use kurobar_lib::sync::client::RelayClient;
use kurobar_lib::sync::config::{platform, SyncConfig};
use kurobar_lib::sync::engine::SyncEngine;
use kurobar_lib::sync::pairing::{
    approve_pending, ensure_host_config, map_pairing_status, pair_uri, JoinOutcome, JoinSession,
};
use kurobar_store::{
    add_note_item_db, add_reminder_db, get_state, init_connection, list_notes_db,
    list_reminders_db, now_unix, set_state,
};
use rusqlite::Connection;
use std::collections::HashMap;
use std::error::Error;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn args() -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut values = std::env::args().skip(1);
    while let Some(key) = values.next() {
        if key == "--pair"
            || key == "--devices"
            || key == "--list-notes"
            || key == "--presence"
            || key == "--paused"
            || key == "--rotate"
            || key == "--epoch"
        {
            map.insert(key, String::new());
            continue;
        }
        if let Some(value) = values.next() {
            map.insert(key, value);
        }
    }
    map
}

fn required<'a>(args: &'a HashMap<String, String>, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .map(String::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("{key} is required"))
}

fn open_db(dir: &Path) -> Result<Arc<Mutex<Connection>>, Box<dyn Error>> {
    std::fs::create_dir_all(dir)?;
    let conn = init_connection(&dir.join("notch.db"))?;
    Ok(Arc::new(Mutex::new(conn)))
}

fn load_config(dir: &Path) -> Result<SyncConfig, Box<dyn Error>> {
    SyncConfig::load(dir)?.ok_or_else(|| "sync is not configured; run --pair first".into())
}

fn print_notes(db: &Arc<Mutex<Connection>>) -> Result<(), Box<dyn Error>> {
    let conn = db.lock().map_err(|e| e.to_string())?;
    for note in list_notes_db(&conn)? {
        println!("NOTE={}", note.content);
    }
    let reminders = list_reminders_db(&conn, now_unix())?;
    for reminder in reminders {
        println!(
            "REMINDER={}|{}|{}",
            reminder.title, reminder.due_at, reminder.status
        );
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let args = args();
    let dir = PathBuf::from(required(&args, "--dir")?);
    let db = open_db(&dir)?;

    if args.contains_key("--pair") {
        let relay = required(&args, "--relay")?;
        let name = args
            .get("--name")
            .map(String::as_str)
            .unwrap_or("desktop-host");
        let config = ensure_host_config(&dir, db.clone(), relay, name, &platform()).await?;
        println!("PAIRED_DEVICE={}", config.device_id);
        println!("SPACE={}", config.space_id);

        let client = RelayClient::new(&config)?;
        let pairing = client.create_pairing(&config.space_id).await?;
        let uri = pair_uri(
            &config.relay_url,
            &config.space_id,
            &pairing.pairing_id,
            &pairing.token,
        );
        println!("PAIRING_URI={uri}");
        std::io::stdout().flush()?;

        let timeout = args
            .get("--timeout")
            .and_then(|value| value.parse::<u64>().ok())
            .unwrap_or(180);
        for _ in 0..timeout {
            let status = client.pairing_status(&pairing.pairing_id, None).await?;
            let view = map_pairing_status(&config, &pairing.pairing_id, status);
            if let Some(pending) = &view.pending_device {
                println!(
                    "PENDING={}|{}|{}",
                    pending.device_id, pending.device_name, pending.platform
                );
                if let Some(sas) = &view.sas {
                    println!("SAS={sas}");
                }
                std::io::stdout().flush()?;
                approve_pending(&config, &pairing.pairing_id).await?;
                println!("APPROVED={}", pending.device_id);
                std::io::stdout().flush()?;
                return Ok(());
            }
            if view.status == "approved" {
                println!("APPROVED=unknown");
                return Ok(());
            }
            if view.status == "expired" || view.status == "used" {
                return Err("pairing expired or used".into());
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        return Err("pairing timed out".into());
    }

    if args.contains_key("--devices") {
        let config = load_config(&dir)?;
        let devices = RelayClient::new(&config)?.devices(&config.space_id).await?;
        println!("{}", serde_json::to_string(&devices)?);
        return Ok(());
    }

    if args.contains_key("--list-notes") {
        print_notes(&db)?;
        return Ok(());
    }

    if let Some(device_id) = args.get("--revoke") {
        let mut config = load_config(&dir)?;
        let client = RelayClient::new(&config)?;
        client.revoke_device(&config.space_id, device_id).await?;
        let epoch = rotate_space_key(&mut config, &client).await?;
        config.save(&dir)?;
        println!("REVOKED={device_id}");
        println!("ROTATED={epoch}");
        return Ok(());
    }

    if let Some(text) = args.get("--note") {
        let mut conn = db.lock().map_err(|e| e.to_string())?;
        let note = add_note_item_db(&mut conn, text, now_unix())?;
        println!("NOTE_ADDED={}", note.id);
        return Ok(());
    }

    if let Some(input) = args.get("--reminder") {
        let mut conn = db.lock().map_err(|e| e.to_string())?;
        let reminder = add_reminder_db(&mut conn, input, now_unix())?;
        println!("REMINDER_ADDED={}|{}", reminder.title, reminder.due_at);
        return Ok(());
    }

    if let Some(uri) = args.get("--join") {
        if load_config(&dir).is_ok() {
            return Err("this directory already has a sync config".into());
        }
        let name = args
            .get("--name")
            .map(String::as_str)
            .unwrap_or("sync-host-b");
        let device_id = {
            let conn = db.lock().map_err(|e| e.to_string())?;
            kurobar_store::ensure_device_id(&conn)?
        };
        let (session, start) = JoinSession::start(uri, device_id, name, &platform()).await?;
        println!("SAS={}", start.sas);
        println!("SPACE={}", start.space_id);
        std::io::stdout().flush()?;
        for _ in 0..120 {
            match session.poll().await? {
                JoinOutcome::Approved(config) => {
                    config.save(&dir)?;
                    println!("JOINED={}", config.device_id);
                    println!("EPOCH={}", config.current_epoch());
                    return Ok(());
                }
                JoinOutcome::Expired => return Err("pairing expired or used".into()),
                JoinOutcome::Pending => tokio::time::sleep(Duration::from_secs(2)).await,
            }
        }
        return Err("pairing timed out".into());
    }

    if args.contains_key("--rotate") {
        let mut config = load_config(&dir)?;
        let client = RelayClient::new(&config)?;
        let epoch = rotate_space_key(&mut config, &client).await?;
        config.save(&dir)?;
        println!("ROTATED={epoch}");
        return Ok(());
    }

    if args.contains_key("--epoch") {
        let config = load_config(&dir)?;
        println!(
            "EPOCH={} KEYS={}",
            config.current_epoch(),
            config.space_keys.len()
        );
        return Ok(());
    }

    if args.contains_key("--presence") {
        return run_presence(&args, &dir, db).await;
    }

    if let Some(seconds) = args.get("--sync") {
        let seconds = seconds.parse::<u64>()?;
        let config = load_config(&dir)?;
        let mut engine = SyncEngine::new(config.clone(), db.clone())?;
        let mut last = String::new();
        for _ in 0..(seconds / 2).max(1) {
            match engine.sync_once().await {
                Ok(report) => {
                    if report.keys_updated {
                        let _ = engine.config().save(&dir);
                    }
                    let signature = format!(
                        "{}|{}|{}|{}",
                        report.pushed,
                        report.pulled,
                        report.applied,
                        report.updated.join(",")
                    );
                    if signature != last {
                        println!(
                            "SYNC pushed={} pulled={} applied={} updated={}",
                            report.pushed,
                            report.pulled,
                            report.applied,
                            report.updated.join(",")
                        );
                        std::io::stdout().flush()?;
                        last = signature;
                    }
                }
                Err(error) => {
                    println!("SYNC_ERROR={error}");
                    std::io::stdout().flush()?;
                }
            }
            print_notes(&db)?;
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        return Ok(());
    }

    Err("nothing to do; pass --pair, --note, --sync, --devices, --list-notes, or --revoke".into())
}

const HARNESS_CURSOR_KEY: &str = "harness_command_cursor";

async fn run_presence(
    args: &HashMap<String, String>,
    dir: &Path,
    db: Arc<Mutex<Connection>>,
) -> Result<(), Box<dyn Error>> {
    let config = load_config(dir)?;
    let client = RelayClient::new(&config)?;
    let space_key = config.space_key()?;
    let secret = config.ed25519_secret()?;
    let title = args
        .get("--title")
        .cloned()
        .unwrap_or_else(|| "Harness Song".to_string());
    let artist = args
        .get("--artist")
        .cloned()
        .unwrap_or_else(|| "KuroBar Test".to_string());
    let mut playing = !args.contains_key("--paused");
    let mut volume = args
        .get("--volume")
        .and_then(|value| value.parse::<u8>().ok())
        .unwrap_or(64);
    let mut muted = false;
    let mut position = args
        .get("--position")
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(30);
    let duration = args
        .get("--duration")
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(180);
    let seconds = args
        .get("--seconds")
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(60);
    let mut keys = client.device_public_keys(&config.space_id).await?;
    let started = Instant::now();

    println!(
        "PRESENCE_START device={} seconds={seconds}",
        config.device_id
    );
    std::io::stdout().flush()?;

    while started.elapsed() < Duration::from_secs(seconds) {
        let updated_at = now_unix();
        let presence = NotchPresence {
            media: MediaStatus {
                has_media: true,
                playing,
                title: title.clone(),
                artist: artist.clone(),
                source_app: "harness".into(),
                position_secs: position,
                duration_secs: duration,
                shuffle: false,
                repeat: false,
            },
            volume: VolumeStatus {
                percent: volume,
                muted,
            },
        };
        let payload = StatusPayload {
            v: STATUS_PROTOCOL_VERSION,
            updated_at,
            presence,
        };
        let blob = seal_status(
            &space_key,
            &secret,
            &config.device_id,
            STATUS_KIND_NOTCH,
            &payload,
        )?;
        client
            .put_status(&config.space_id, STATUS_KIND_NOTCH, updated_at, &blob)
            .await?;
        println!(
            "STATUS updated_at={updated_at} playing={playing} volume={volume} muted={muted} position={position} title={title:?}"
        );
        std::io::stdout().flush()?;

        let since = {
            let conn = db.lock().map_err(|e| e.to_string())?;
            get_state(&conn, HARNESS_CURSOR_KEY)?
                .and_then(|value| value.parse::<i64>().ok())
                .unwrap_or(0)
        };
        if let Ok(batch) = client.commands(&config.space_id, since, 50).await {
            for record in batch.commands {
                if record.target_device_id != config.device_id {
                    set_harness_cursor(&db, record.seq)?;
                    continue;
                }
                if !keys.contains_key(&record.from_device_id) {
                    keys = client.device_public_keys(&config.space_id).await?;
                }
                if let Some(public) = keys.get(&record.from_device_id).copied() {
                    let blob = SealedBlob {
                        nonce: record.nonce.clone(),
                        ciphertext: record.ciphertext.clone(),
                        sig: record.sig.clone(),
                    };
                    if let Ok(command) = open_command(
                        &space_key,
                        &public,
                        &record.from_device_id,
                        &config.device_id,
                        &record.command_id,
                        record.created_at,
                        &blob,
                    ) {
                        println!(
                            "COMMAND={} from={}",
                            serde_json::to_string(&command.action)?,
                            record.from_device_id
                        );
                        match command.action {
                            RemoteAction::PlayPause => playing = !playing,
                            RemoteAction::Next | RemoteAction::Prev => position = 0,
                            RemoteAction::SetVolume { percent } => volume = percent,
                            RemoteAction::ToggleMute => muted = !muted,
                            RemoteAction::Seek { position_secs } => position = position_secs,
                            RemoteAction::Shuffle | RemoteAction::Repeat => {}
                        }
                        println!(
                            "STATE playing={playing} volume={volume} muted={muted} position={position}"
                        );
                        std::io::stdout().flush()?;
                    }
                }
                set_harness_cursor(&db, record.seq)?;
            }
        }

        if playing {
            position = (position + 2).min(duration);
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    println!("PRESENCE_DONE");
    Ok(())
}

fn set_harness_cursor(db: &Arc<Mutex<Connection>>, seq: i64) -> Result<(), String> {
    let conn = db.lock().map_err(|e| e.to_string())?;
    set_state(&conn, HARNESS_CURSOR_KEY, &seq.to_string())
}
