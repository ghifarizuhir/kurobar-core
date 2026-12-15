//! Publishes the desktop notch snapshot and applies remote commands.
//!
//! Status is sealed with the space key and pushed every 2 seconds when it
//! changes (or every 15 seconds as a heartbeat). Commands from paired devices
//! are polled every 2 seconds, verified, decrypted, and applied through the
//! platform provider.

use crate::platform::{OsSnapshot, PlatformProvider, PlatformState};
use crate::storage::StorageState;
use kurobar_client::client::RelayClient;
use kurobar_client::keys::sync_epoch_keys;
use kurobar_client::presence::{
    open_command_with_config, seal_status, MediaStatus, NotchPresence, RemoteAction, SealedBlob,
    StatusPayload, STATUS_KIND_NOTCH, STATUS_PROTOCOL_VERSION,
};
use kurobar_client::SyncConfig;
use kurobar_store::{get_state, now_unix, set_state};
use serde_json::json;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

use super::SyncState;

pub const COMMAND_CURSOR_KEY: &str = "remote_command_cursor";
const DEVICE_CACHE_TTL: Duration = Duration::from_secs(60);
const POLL_INTERVAL: Duration = Duration::from_secs(2);
const HEARTBEAT_SECS: i64 = 5;

pub fn spawn_presence_loop(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut last_presence: Option<NotchPresence> = None;
        let mut last_publish = 0i64;
        let mut space_id = String::new();
        let mut devices: Option<DeviceCache> = None;

        loop {
            let mut config = {
                let state = app.state::<SyncState>();
                match SyncConfig::load(&state.config_dir) {
                    Ok(Some(config)) => config,
                    _ => {
                        last_presence = None;
                        devices = None;
                        space_id.clear();
                        tokio::time::sleep(POLL_INTERVAL).await;
                        continue;
                    }
                }
            };

            let Ok(client) = RelayClient::new(&config) else {
                tokio::time::sleep(POLL_INTERVAL).await;
                continue;
            };
            if config.space_id != space_id {
                space_id = config.space_id.clone();
                last_presence = None;
                devices = None;
            }
            if sync_epoch_keys(&mut config, &client).await.unwrap_or(false) {
                save_config(&app, &config);
            }
            let Ok(space_key) = config.space_key() else {
                tokio::time::sleep(POLL_INTERVAL).await;
                continue;
            };
            let Ok(secret) = config.ed25519_secret() else {
                tokio::time::sleep(POLL_INTERVAL).await;
                continue;
            };

            publish_status(
                &app,
                &client,
                &config,
                &space_key,
                &secret,
                &mut last_presence,
                &mut last_publish,
            )
            .await;
            poll_commands(&app, &client, &config, &mut devices).await;

            tokio::time::sleep(POLL_INTERVAL).await;
        }
    });
}

pub fn presence_from_snapshot(snapshot: &OsSnapshot) -> NotchPresence {
    NotchPresence {
        media: MediaStatus {
            has_media: snapshot.media.has_media,
            playing: snapshot.media.playing,
            title: snapshot.media.title.clone(),
            artist: snapshot.media.artist.clone(),
            source_app: snapshot.media.source_app.clone(),
            position_secs: snapshot.media.position_secs,
            duration_secs: snapshot.media.duration_secs,
            shuffle: snapshot.media.shuffle,
            repeat: snapshot.media.repeat,
        },
        volume: kurobar_client::presence::VolumeStatus {
            percent: snapshot.volume.percent,
            muted: snapshot.volume.muted,
        },
    }
}

pub fn apply_remote_action(
    provider: &dyn PlatformProvider,
    action: &RemoteAction,
) -> Result<(), String> {
    match action {
        RemoteAction::PlayPause => provider.media_play_pause(),
        RemoteAction::Next => provider.media_next(),
        RemoteAction::Prev => provider.media_prev(),
        RemoteAction::Shuffle => provider.media_toggle_shuffle(),
        RemoteAction::Repeat => provider.media_toggle_repeat(),
        RemoteAction::ToggleMute => provider.toggle_mute(),
        RemoteAction::SetVolume { percent } => provider.set_volume(*percent),
        RemoteAction::Seek { position_secs } => provider.media_seek(*position_secs),
    }
}

async fn publish_status(
    app: &AppHandle,
    client: &RelayClient,
    config: &SyncConfig,
    space_key: &[u8; 32],
    secret: &[u8; 32],
    last_presence: &mut Option<NotchPresence>,
    last_publish: &mut i64,
) {
    let presence = {
        let platform = app.state::<PlatformState>();
        presence_from_snapshot(&platform.latest())
    };
    let now = now_unix();
    let changed = last_presence.as_ref() != Some(&presence);
    if !changed && now - *last_publish < HEARTBEAT_SECS {
        return;
    }
    let payload = StatusPayload {
        v: STATUS_PROTOCOL_VERSION,
        updated_at: now,
        presence: presence.clone(),
    };
    let Ok(blob) = seal_status(
        space_key,
        secret,
        &config.device_id,
        STATUS_KIND_NOTCH,
        &payload,
    ) else {
        return;
    };
    if client
        .put_status(&config.space_id, STATUS_KIND_NOTCH, now, &blob)
        .await
        .is_ok()
    {
        *last_presence = Some(presence);
        *last_publish = now;
    }
}

async fn poll_commands(
    app: &AppHandle,
    client: &RelayClient,
    config: &SyncConfig,
    devices: &mut Option<DeviceCache>,
) {
    let since = command_cursor(app);
    let Ok(batch) = client.commands(&config.space_id, since, 50).await else {
        return;
    };
    if batch.commands.is_empty() {
        return;
    }
    // A fresh database has no command cursor. Do not replay day-old commands
    // that another process (or a previous install) already applied.
    let first_poll = since == 0;
    let now = now_unix();

    if devices
        .as_ref()
        .map(|cache| cache.is_stale())
        .unwrap_or(true)
    {
        match DeviceCache::load(client, &config.space_id).await {
            Ok(cache) => *devices = Some(cache),
            Err(_) => return,
        }
    }

    for record in batch.commands {
        if first_poll && record.created_at < now - 120 {
            set_command_cursor(app, record.seq);
            continue;
        }
        if record.target_device_id != config.device_id {
            set_command_cursor(app, record.seq);
            continue;
        }
        if devices
            .as_ref()
            .and_then(|cache| cache.public_key(&record.from_device_id))
            .is_none()
        {
            if let Ok(cache) = DeviceCache::load(client, &config.space_id).await {
                *devices = Some(cache);
            }
        }
        let Some(sender) = devices
            .as_ref()
            .and_then(|cache| cache.public_key(&record.from_device_id))
        else {
            set_command_cursor(app, record.seq);
            continue;
        };

        let blob = SealedBlob {
            nonce: record.nonce.clone(),
            ciphertext: record.ciphertext.clone(),
            sig: record.sig.clone(),
        };
        let command = open_command_with_config(
            config,
            &sender,
            &record.from_device_id,
            &config.device_id,
            &record.command_id,
            record.created_at,
            &blob,
        );
        match command {
            Ok(command) => {
                let provider = {
                    let platform = app.state::<PlatformState>();
                    platform.provider.clone()
                };
                let result = apply_remote_action(&*provider, &command.action);
                if result.is_ok() {
                    apply_optimistic(app, &command.action);
                }
                let error = result.as_ref().err().cloned();
                let _ = app.emit(
                    "remote-command",
                    json!({
                        "from": record.from_device_id,
                        "action": command.action.as_str(),
                        "ok": result.is_ok(),
                        "error": error,
                    }),
                );
            }
            Err(error) => {
                let _ = app.emit(
                    "remote-command",
                    json!({
                        "from": record.from_device_id,
                        "action": "invalid",
                        "ok": false,
                        "error": error,
                    }),
                );
            }
        }
        set_command_cursor(app, record.seq);
    }
}

fn apply_optimistic(app: &AppHandle, action: &RemoteAction) {
    let platform = app.state::<PlatformState>();
    let mut snapshot = platform.latest();
    match action {
        RemoteAction::PlayPause => snapshot.media.playing = !snapshot.media.playing,
        RemoteAction::ToggleMute => snapshot.volume.muted = !snapshot.volume.muted,
        RemoteAction::SetVolume { percent } => snapshot.volume.percent = *percent,
        _ => return,
    }
    platform.update_latest(snapshot);
}

fn save_config(app: &AppHandle, config: &SyncConfig) {
    let state = app.state::<SyncState>();
    let _ = config.save(&state.config_dir);
}

fn command_cursor(app: &AppHandle) -> i64 {
    let db = app.state::<StorageState>().conn.clone();
    db.lock()
        .ok()
        .and_then(|conn| get_state(&conn, COMMAND_CURSOR_KEY).ok().flatten())
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(0)
}

fn set_command_cursor(app: &AppHandle, seq: i64) {
    let db = app.state::<StorageState>().conn.clone();
    if let Ok(conn) = db.lock() {
        let _ = set_state(&conn, COMMAND_CURSOR_KEY, &seq.to_string());
    };
}

struct DeviceCache {
    fetched: Instant,
    public: HashMap<String, [u8; 32]>,
}

impl DeviceCache {
    async fn load(client: &RelayClient, space_id: &str) -> Result<Self, String> {
        let public = client.device_public_keys(space_id).await?;
        Ok(Self {
            fetched: Instant::now(),
            public,
        })
    }

    fn is_stale(&self) -> bool {
        self.fetched.elapsed() > DEVICE_CACHE_TTL
    }

    fn public_key(&self, device_id: &str) -> Option<[u8; 32]> {
        self.public.get(device_id).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::{BatterySnapshot, BluetoothDevice, VolumeSnapshot};
    use std::sync::Mutex;

    #[derive(Default)]
    struct MockProvider {
        calls: Mutex<Vec<String>>,
    }

    impl PlatformProvider for MockProvider {
        fn get_snapshot(&self) -> OsSnapshot {
            OsSnapshot::default()
        }
        fn media_play_pause(&self) -> Result<(), String> {
            self.calls.lock().unwrap().push("play_pause".into());
            Ok(())
        }
        fn media_next(&self) -> Result<(), String> {
            self.calls.lock().unwrap().push("next".into());
            Ok(())
        }
        fn media_prev(&self) -> Result<(), String> {
            self.calls.lock().unwrap().push("prev".into());
            Ok(())
        }
        fn media_toggle_shuffle(&self) -> Result<(), String> {
            self.calls.lock().unwrap().push("shuffle".into());
            Ok(())
        }
        fn media_toggle_repeat(&self) -> Result<(), String> {
            self.calls.lock().unwrap().push("repeat".into());
            Ok(())
        }
        fn media_seek(&self, position_secs: u64) -> Result<(), String> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("seek:{position_secs}"));
            Ok(())
        }
        fn set_volume(&self, percent: u8) -> Result<(), String> {
            self.calls.lock().unwrap().push(format!("volume:{percent}"));
            Ok(())
        }
        fn toggle_mute(&self) -> Result<(), String> {
            self.calls.lock().unwrap().push("mute".into());
            Ok(())
        }
    }

    #[test]
    fn maps_every_remote_action() {
        let provider = MockProvider::default();
        apply_remote_action(&provider, &RemoteAction::PlayPause).unwrap();
        apply_remote_action(&provider, &RemoteAction::Next).unwrap();
        apply_remote_action(&provider, &RemoteAction::Prev).unwrap();
        apply_remote_action(&provider, &RemoteAction::Shuffle).unwrap();
        apply_remote_action(&provider, &RemoteAction::Repeat).unwrap();
        apply_remote_action(&provider, &RemoteAction::ToggleMute).unwrap();
        apply_remote_action(&provider, &RemoteAction::SetVolume { percent: 41 }).unwrap();
        apply_remote_action(&provider, &RemoteAction::Seek { position_secs: 30 }).unwrap();
        assert_eq!(
            *provider.calls.lock().unwrap(),
            vec![
                "play_pause",
                "next",
                "prev",
                "shuffle",
                "repeat",
                "mute",
                "volume:41",
                "seek:30"
            ]
        );
    }

    #[test]
    fn maps_snapshot_to_presence() {
        let snapshot = OsSnapshot {
            media: crate::platform::MediaSnapshot {
                has_media: true,
                playing: true,
                title: "Song".into(),
                artist: "Artist".into(),
                source_app: "spotify".into(),
                art_url: String::new(),
                position_secs: 12,
                duration_secs: 180,
                shuffle: false,
                repeat: true,
            },
            volume: VolumeSnapshot {
                percent: 55,
                muted: false,
            },
            battery: BatterySnapshot::default(),
            bluetooth: Vec::<BluetoothDevice>::new(),
            caps_lock: false,
            fullscreen_active: false,
            maximized_active: false,
        };
        let presence = presence_from_snapshot(&snapshot);
        assert!(presence.media.has_media);
        assert_eq!(presence.media.title, "Song");
        assert_eq!(presence.volume.percent, 55);
    }
}
