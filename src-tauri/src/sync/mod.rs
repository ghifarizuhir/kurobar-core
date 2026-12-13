pub mod client;
pub mod config;
pub mod engine;

use crate::storage::StorageState;
use client::{pending_device_public, PairingStatusRaw, RelayClient};
use config::{
    device_name, new_device_keys, new_space_key, platform, DeviceView, JoinStart, PairingStart,
    PairingStatus, PendingDeviceView, SyncConfig, SyncReport, SyncStatus,
};
use kurobar_protocol::crypto::{
    b64_to_32, sas_code, unwrap_space_key, wrap_space_key, x25519_shared, DeviceKeypair,
};
use kurobar_store::{ensure_device_id, get_state, list_pending_outbox_db, now_unix};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};

use engine::{SyncEngine, CURSOR_KEY};

pub struct SyncState {
    config_dir: PathBuf,
    status: Arc<Mutex<SyncStatus>>,
    pending_join: Arc<Mutex<Option<PendingJoin>>>,
}

#[derive(Clone)]
struct PendingJoin {
    relay_url: String,
    space_id: String,
    pairing_id: String,
    token: String,
    shared: [u8; 32],
    keys: DeviceKeypair,
    device_id: String,
    device_name: String,
    platform: String,
}

impl SyncState {
    pub fn new(config_dir: PathBuf) -> Self {
        Self {
            config_dir,
            status: Arc::new(Mutex::new(SyncStatus::default())),
            pending_join: Arc::new(Mutex::new(None)),
        }
    }

    fn status(&self) -> SyncStatus {
        self.status
            .lock()
            .map(|value| value.clone())
            .unwrap_or_default()
    }

    fn update_status(&self, update: impl FnOnce(&mut SyncStatus)) {
        if let Ok(mut status) = self.status.lock() {
            update(&mut status);
        }
    }
}

pub fn spawn_sync_loop(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            let state = app.state::<SyncState>();
            let config = match SyncConfig::load(&state.config_dir) {
                Ok(Some(config)) => config,
                Ok(None) => {
                    state.update_status(|status| {
                        status.paired = false;
                        status.connected = false;
                        status.space_id = None;
                        status.device_id = None;
                        status.device_name = None;
                        status.pending_outbox = 0;
                    });
                    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                    continue;
                }
                Err(error) => {
                    state.update_status(|status| status.error = Some(error));
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                    continue;
                }
            };

            let db = app.state::<StorageState>().conn.clone();
            let engine = match SyncEngine::new(config.clone(), db) {
                Ok(engine) => engine,
                Err(error) => {
                    state.update_status(|status| status.error = Some(error));
                    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                    continue;
                }
            };
            let pending = engine.pending_outbox().unwrap_or(0);
            let cursor = engine.cursor().unwrap_or(0);
            let space_id = config.space_id.clone();
            let device_id = config.device_id.clone();
            let device_name = config.device_name.clone();
            state.update_status(|status| {
                status.paired = true;
                status.space_id = Some(space_id);
                status.device_id = Some(device_id);
                status.device_name = Some(device_name);
                status.cursor = cursor;
                status.pending_outbox = pending;
            });

            match engine.sync_once().await {
                Ok(report) => {
                    let pending = engine.pending_outbox().unwrap_or(0);
                    let cursor = engine.cursor().unwrap_or(0);
                    state.update_status(|status| {
                        status.paired = true;
                        status.connected = true;
                        status.cursor = cursor;
                        status.pending_outbox = pending;
                        status.last_sync_at = Some(now_unix());
                        status.error = None;
                    });
                    emit_status(&app, state.status());
                    if !report.updated.is_empty() {
                        let _ = app.emit("sync-updated", json!({ "kinds": report.updated }));
                    }
                }
                Err(error) => {
                    state.update_status(|status| {
                        status.connected = false;
                        status.error = Some(error);
                    });
                    emit_status(&app, state.status());
                }
            }

            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        }
    });
}

fn emit_status(app: &AppHandle, status: SyncStatus) {
    let _ = app.emit("sync-status", status);
}

fn refresh_status_fields(app: &AppHandle, state: &SyncState, config: &SyncConfig) {
    let db = app.state::<StorageState>().conn.clone();
    let (cursor, pending) = db
        .lock()
        .map(|conn| {
            (
                get_state(&conn, CURSOR_KEY)
                    .ok()
                    .flatten()
                    .and_then(|value| value.parse::<i64>().ok())
                    .unwrap_or(0),
                list_pending_outbox_db(&conn)
                    .map(|rows| rows.len() as i64)
                    .unwrap_or(0),
            )
        })
        .unwrap_or((0, 0));
    state.update_status(|status| {
        status.paired = true;
        status.space_id = Some(config.space_id.clone());
        status.device_id = Some(config.device_id.clone());
        status.device_name = Some(config.device_name.clone());
        status.cursor = cursor;
        status.pending_outbox = pending;
    });
}

fn qr_svg(uri: &str) -> Result<String, String> {
    let code = qrcode::QrCode::new(uri.as_bytes()).map_err(|e| e.to_string())?;
    Ok(code
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(220, 220)
        .build())
}

fn parse_uri(uri: &str) -> Result<(String, String, String), String> {
    let rest = uri
        .strip_prefix("kurobar://pair?")
        .ok_or_else(|| "expected kurobar://pair?... URI".to_string())?;
    let mut values = std::collections::HashMap::new();
    for part in rest.split('&') {
        if let Some((key, value)) = part.split_once('=') {
            values.insert(key, value);
        }
    }
    let relay = values.get("relay").ok_or("pairing URI missing relay")?;
    let pairing = values.get("pair").ok_or("pairing URI missing pair")?;
    let token = values.get("token").ok_or("pairing URI missing token")?;
    Ok((relay.to_string(), pairing.to_string(), token.to_string()))
}

async fn ensure_host_config(
    config_dir: &Path,
    db: Arc<Mutex<rusqlite::Connection>>,
    relay_url: &str,
) -> Result<SyncConfig, String> {
    if let Some(config) = SyncConfig::load(config_dir)? {
        return Ok(config);
    }

    let device_id = {
        let conn = db.lock().map_err(|e| e.to_string())?;
        ensure_device_id(&conn)?
    };
    let keys = new_device_keys();
    let space_key = new_space_key();
    let name = device_name();
    let platform = platform();
    let mut config = SyncConfig {
        relay_url: relay_url.trim_end_matches('/').to_string(),
        space_id: String::new(),
        device_id,
        device_name: name.clone(),
        platform: platform.clone(),
        ed25519_secret: config::encode(&keys.ed25519_secret),
        ed25519_public: config::encode(&keys.ed25519_public),
        x25519_secret: config::encode(&keys.x25519_secret),
        x25519_public: config::encode(&keys.x25519_public),
        space_key: config::encode(&space_key),
        epoch: 1,
    };
    let client = RelayClient::new(&config)?;
    let space_id = client
        .create_space(&name, &platform, &keys.ed25519_public, &keys.x25519_public)
        .await?;
    config.space_id = space_id;
    config.save(config_dir)?;
    Ok(config)
}

#[tauri::command]
pub async fn sync_status(app: AppHandle) -> Result<SyncStatus, String> {
    let state = app.state::<SyncState>();
    let mut status = state.status();
    if let Some(config) = SyncConfig::load(&state.config_dir)? {
        refresh_status_fields(&app, &state, &config);
        status = state.status();
    }
    Ok(status)
}

#[tauri::command]
pub async fn sync_pair_start(app: AppHandle, relay_url: String) -> Result<PairingStart, String> {
    if relay_url.trim().is_empty() {
        return Err("relay URL is required".into());
    }
    let state = app.state::<SyncState>();
    let db = app.state::<StorageState>().conn.clone();
    let config = ensure_host_config(&state.config_dir, db, &relay_url).await?;
    let client = RelayClient::new(&config)?;
    let pairing = client.create_pairing(&config.space_id).await?;
    let uri = format!(
        "kurobar://pair?relay={}&space={}&pair={}&token={}",
        config.relay_url, config.space_id, pairing.pairing_id, pairing.token
    );
    let qr = qr_svg(&uri)?;
    refresh_status_fields(&app, &state, &config);
    Ok(PairingStart {
        pairing_id: pairing.pairing_id,
        token: pairing.token,
        uri,
        qr_svg: qr,
        expires_at: pairing.expires_at,
    })
}

#[tauri::command]
pub async fn sync_pair_status(
    app: AppHandle,
    pairing_id: String,
    token: String,
) -> Result<PairingStatus, String> {
    let state = app.state::<SyncState>();
    let config =
        SyncConfig::load(&state.config_dir)?.ok_or_else(|| "sync is not configured".to_string())?;
    let client = RelayClient::new(&config)?;
    let status = client.pairing_status(&pairing_id, Some(&token)).await?;
    Ok(map_pairing_status(&config, &pairing_id, status))
}

fn map_pairing_status(
    config: &SyncConfig,
    pairing_id: &str,
    status: PairingStatusRaw,
) -> PairingStatus {
    let pending_device = status.pending_device.map(|pending| PendingDeviceView {
        device_id: pending.device_id,
        device_name: pending.device_name,
        platform: pending.platform,
        ed25519_pub: pending.ed25519_pub,
        x25519_pub: pending.x25519_pub,
    });
    let sas = pending_device.as_ref().and_then(|pending| {
        let peer = pending_device_public(&pending.x25519_pub).ok()?;
        let secret = config.x25519_secret().ok()?;
        let shared = x25519_shared(&secret, &peer);
        Some(sas_code(&shared, pairing_id))
    });
    crate::sync::config::PairingStatus {
        status: status.status,
        expires_at: status.expires_at,
        pending_device,
        sas,
    }
}

#[tauri::command]
pub async fn sync_pair_approve(app: AppHandle, pairing_id: String) -> Result<(), String> {
    let state = app.state::<SyncState>();
    let config =
        SyncConfig::load(&state.config_dir)?.ok_or_else(|| "sync is not configured".to_string())?;
    let client = RelayClient::new(&config)?;
    let status = client.pairing_status(&pairing_id, None).await?;
    let pending = status
        .pending_device
        .ok_or_else(|| "no device is waiting for approval".to_string())?;
    let peer = b64_to_32(&pending.x25519_pub, "pending x25519 key")?;
    let shared = x25519_shared(&config.x25519_secret()?, &peer);
    let wrapped = wrap_space_key(&shared, &pairing_id, &config.space_key()?)?;
    client.approve_pairing(&pairing_id, &wrapped).await?;
    Ok(())
}

#[tauri::command]
pub async fn sync_join_start(app: AppHandle, uri: String) -> Result<JoinStart, String> {
    let state = app.state::<SyncState>();
    if SyncConfig::load(&state.config_dir)?.is_some() {
        return Err("this device is already paired".into());
    }
    let (relay_url, pairing_id, token) = parse_uri(&uri)?;
    let db = app.state::<StorageState>().conn.clone();
    let device_id = {
        let conn = db.lock().map_err(|e| e.to_string())?;
        ensure_device_id(&conn)?
    };
    let keys = new_device_keys();
    let name = device_name();
    let platform = platform();
    let temp = SyncConfig {
        relay_url,
        space_id: String::new(),
        device_id: device_id.clone(),
        device_name: name.clone(),
        platform: platform.clone(),
        ed25519_secret: config::encode(&keys.ed25519_secret),
        ed25519_public: config::encode(&keys.ed25519_public),
        x25519_secret: config::encode(&keys.x25519_secret),
        x25519_public: config::encode(&keys.x25519_public),
        space_key: String::new(),
        epoch: 1,
    };
    let client = RelayClient::new(&temp)?;
    let joined = client
        .join_pairing(
            &pairing_id,
            &token,
            &name,
            &platform,
            &keys.ed25519_public,
            &keys.x25519_public,
        )
        .await?;
    let peer = b64_to_32(&joined.peer_x25519_pub, "peer x25519 key")?;
    let shared = x25519_shared(&keys.x25519_secret, &peer);
    let sas = sas_code(&shared, &pairing_id);
    let pending = PendingJoin {
        relay_url: temp.relay_url.clone(),
        space_id: joined.space_id.clone(),
        pairing_id: pairing_id.clone(),
        token,
        shared,
        keys,
        device_id,
        device_name: name,
        platform,
    };
    *state.pending_join.lock().map_err(|e| e.to_string())? = Some(pending.clone());
    spawn_join_poll(app.clone(), pending);
    Ok(JoinStart {
        space_id: joined.space_id,
        sas,
        expires_at: joined.expires_at,
    })
}

fn spawn_join_poll(app: AppHandle, pending: PendingJoin) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<SyncState>();
        let temp = SyncConfig {
            relay_url: pending.relay_url.clone(),
            space_id: pending.space_id.clone(),
            device_id: pending.device_id.clone(),
            device_name: pending.device_name.clone(),
            platform: pending.platform.clone(),
            ed25519_secret: config::encode(&pending.keys.ed25519_secret),
            ed25519_public: config::encode(&pending.keys.ed25519_public),
            x25519_secret: config::encode(&pending.keys.x25519_secret),
            x25519_public: config::encode(&pending.keys.x25519_public),
            space_key: String::new(),
            epoch: 1,
        };
        let client = match RelayClient::new(&temp) {
            Ok(client) => client,
            Err(error) => {
                state.update_status(|status| status.error = Some(error));
                return;
            }
        };
        for _ in 0..90 {
            match client
                .pairing_status(&pending.pairing_id, Some(&pending.token))
                .await
            {
                Ok(status) => match status.status.as_str() {
                    "approved" => {
                        let Some(wrapped) = status.wrapped_key else {
                            state.update_status(|status| {
                                status.error = Some("approved without wrapped key".into())
                            });
                            return;
                        };
                        match unwrap_space_key(&pending.shared, &pending.pairing_id, &wrapped) {
                            Ok(space_key) => {
                                let config = SyncConfig {
                                    space_id: pending.space_id.clone(),
                                    space_key: config::encode(&space_key),
                                    ..temp
                                };
                                match config.save(&state.config_dir) {
                                    Ok(()) => {
                                        *state.pending_join.lock().unwrap() = None;
                                        refresh_status_fields(&app, &state, &config);
                                        let _ = app.emit(
                                            "sync-paired",
                                            json!({ "space_id": config.space_id }),
                                        );
                                        emit_status(&app, state.status());
                                    }
                                    Err(error) => {
                                        state.update_status(|status| status.error = Some(error))
                                    }
                                }
                            }
                            Err(error) => state.update_status(|status| status.error = Some(error)),
                        }
                        return;
                    }
                    "expired" | "used" => {
                        state.update_status(|status| {
                            status.error = Some("pairing expired or used".into())
                        });
                        return;
                    }
                    _ => {}
                },
                Err(error) => state.update_status(|status| status.error = Some(error)),
            }
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
        state.update_status(|status| status.error = Some("pairing timed out".into()));
    });
}

#[tauri::command]
pub async fn sync_now(app: AppHandle) -> Result<SyncReport, String> {
    let state = app.state::<SyncState>();
    let config =
        SyncConfig::load(&state.config_dir)?.ok_or_else(|| "sync is not configured".to_string())?;
    let db = app.state::<StorageState>().conn.clone();
    let engine = SyncEngine::new(config.clone(), db)?;
    let report = engine.sync_once().await?;
    refresh_status_fields(&app, &state, &config);
    emit_status(&app, state.status());
    if !report.updated.is_empty() {
        let _ = app.emit("sync-updated", json!({ "kinds": report.updated }));
    }
    Ok(report)
}

#[tauri::command]
pub async fn sync_devices(app: AppHandle) -> Result<Vec<DeviceView>, String> {
    let state = app.state::<SyncState>();
    let config =
        SyncConfig::load(&state.config_dir)?.ok_or_else(|| "sync is not configured".to_string())?;
    RelayClient::new(&config)?.devices(&config.space_id).await
}

#[tauri::command]
pub async fn sync_revoke_device(app: AppHandle, device_id: String) -> Result<(), String> {
    let state = app.state::<SyncState>();
    let config =
        SyncConfig::load(&state.config_dir)?.ok_or_else(|| "sync is not configured".to_string())?;
    if device_id == config.device_id {
        return Err("cannot revoke the current device".into());
    }
    RelayClient::new(&config)?
        .revoke_device(&config.space_id, &device_id)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pairing_uri() {
        let uri =
            "kurobar://pair?relay=http://127.0.0.1:8787&space=spc_demo&pair=pair_demo&token=tok";
        let (relay, pairing, token) = parse_uri(uri).unwrap();
        assert_eq!(relay, "http://127.0.0.1:8787");
        assert_eq!(pairing, "pair_demo");
        assert_eq!(token, "tok");
        assert!(parse_uri("https://example.com").is_err());
    }

    #[test]
    fn renders_pairing_qr() {
        let svg = qr_svg("kurobar://pair?relay=http://127.0.0.1:8787&pair=x&token=y").unwrap();
        assert!(svg.contains("<svg"));
    }
}
