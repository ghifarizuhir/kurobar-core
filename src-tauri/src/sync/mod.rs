//! Tauri adapter around the shared `kurobar-client` crate.

pub mod presence;
pub mod secure;

pub use kurobar_client::{client, config, engine, pairing};

use crate::storage::StorageState;
use config::{
    device_name, platform, DeviceView, JoinStart, PairingStart, PairingStatus, SyncConfig,
    SyncReport, SyncStatus,
};
use engine::{SyncEngine, CURSOR_KEY};
use kurobar_client::client::{PairingStatusRaw, RelayClient};
use kurobar_client::keys::rotate_space_key;
use kurobar_client::pairing::{
    approve_pending, ensure_host_config, map_pairing_status, pair_uri, JoinOutcome, JoinSession,
};
use kurobar_store::{ensure_device_id, get_state, list_pending_outbox_db, now_unix};
use serde_json::json;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};

pub struct SyncState {
    config_dir: PathBuf,
    status: Arc<Mutex<SyncStatus>>,
    pending_join: Arc<Mutex<Option<JoinSession>>>,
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
                        status.relay_url = None;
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
            let mut engine = match SyncEngine::new(config.clone(), db) {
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
            let relay_url = config.relay_url.clone();
            state.update_status(|status| {
                status.paired = true;
                status.relay_url = Some(relay_url);
                status.space_id = Some(space_id);
                status.device_id = Some(device_id);
                status.device_name = Some(device_name);
                status.cursor = cursor;
                status.pending_outbox = pending;
                status.protection = kurobar_client::config::protection_label().map(str::to_string);
            });

            match engine.sync_once().await {
                Ok(report) => {
                    if report.keys_updated {
                        let _ = engine.config().save(&state.config_dir);
                    }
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
        status.relay_url = Some(config.relay_url.clone());
        status.space_id = Some(config.space_id.clone());
        status.device_id = Some(config.device_id.clone());
        status.device_name = Some(config.device_name.clone());
        status.cursor = cursor;
        status.pending_outbox = pending;
        status.protection = kurobar_client::config::protection_label().map(str::to_string);
    });
}

fn qr_svg(uri: &str) -> Result<String, String> {
    let code = qrcode::QrCode::new(uri.as_bytes()).map_err(|e| e.to_string())?;
    Ok(code
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(220, 220)
        .build())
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
    let config = ensure_host_config(
        &state.config_dir,
        db,
        &relay_url,
        &device_name(),
        &platform(),
    )
    .await?;
    let client = RelayClient::new(&config)?;
    let pairing = client.create_pairing(&config.space_id).await?;
    let uri = pair_uri(
        &config.relay_url,
        &config.space_id,
        &pairing.pairing_id,
        &pairing.token,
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
    let status: PairingStatusRaw = client.pairing_status(&pairing_id, Some(&token)).await?;
    Ok(map_pairing_status(&config, &pairing_id, status))
}

#[tauri::command]
pub async fn sync_pair_approve(app: AppHandle, pairing_id: String) -> Result<(), String> {
    let state = app.state::<SyncState>();
    let config =
        SyncConfig::load(&state.config_dir)?.ok_or_else(|| "sync is not configured".to_string())?;
    approve_pending(&config, &pairing_id).await
}

#[tauri::command]
pub async fn sync_join_start(app: AppHandle, uri: String) -> Result<JoinStart, String> {
    let state = app.state::<SyncState>();
    if SyncConfig::load(&state.config_dir)?.is_some() {
        return Err("this device is already paired".into());
    }
    let db = app.state::<StorageState>().conn.clone();
    let device_id = {
        let conn = db.lock().map_err(|e| e.to_string())?;
        ensure_device_id(&conn)?
    };
    let (session, start) = JoinSession::start(&uri, device_id, &device_name(), &platform()).await?;
    *state.pending_join.lock().map_err(|e| e.to_string())? = Some(JoinSession {
        config: session.config.clone(),
        pairing_id: session.pairing_id.clone(),
        token: session.token.clone(),
        shared: session.shared,
    });
    spawn_join_poll(app.clone(), session);
    Ok(start)
}

fn spawn_join_poll(app: AppHandle, session: JoinSession) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<SyncState>();
        for _ in 0..90 {
            match session.poll().await {
                Ok(JoinOutcome::Approved(config)) => {
                    match config.save(&state.config_dir) {
                        Ok(()) => {
                            *state.pending_join.lock().unwrap() = None;
                            refresh_status_fields(&app, &state, &config);
                            let _ = app.emit("sync-paired", json!({ "space_id": config.space_id }));
                            emit_status(&app, state.status());
                        }
                        Err(error) => state.update_status(|status| status.error = Some(error)),
                    }
                    return;
                }
                Ok(JoinOutcome::Expired) => {
                    state.update_status(|status| {
                        status.error = Some("pairing expired or used".into())
                    });
                    return;
                }
                Ok(JoinOutcome::Pending) => {}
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
    let mut engine = SyncEngine::new(config.clone(), db)?;
    let report = engine.sync_once().await?;
    if report.keys_updated {
        let _ = engine.config().save(&state.config_dir);
    }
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
    let client = RelayClient::new(&config)?;
    client.revoke_device(&config.space_id, &device_id).await?;
    let mut rotated = config.clone();
    if let Err(error) = rotate_space_key(&mut rotated, &client).await {
        return Err(format!(
            "device revoked, but rotating the space key failed: {error}"
        ));
    }
    rotated.save(&state.config_dir)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_pairing_qr() {
        let svg = qr_svg("kurobar://pair?relay=http://127.0.0.1:8787&pair=x&token=y").unwrap();
        assert!(svg.contains("<svg"));
    }
}
