# Mobile Sync — Session State (handoff)

**Tanggal:** 14 Desember 2026  
**Status:** Iterasi 0–8 selesai. Rilis siap; publikasi opsional.  
**Tujuan dokumen:** titik pulih setelah session compaction. Baca ini dulu sebelum
melanjutkan; dokumen ini menggantikan ketergantungan pada riwayat chat.

---

## 1. Peta iterasi

| Iterasi | Status | Isi |
|---|---|---|
| 0 | ✅ | Relay echo, APK Android spike, SQLite, notifikasi lokal, manual pairing |
| 1 | ✅ | `kurobar-store` local-first: UUID/HLC/outbox/migrasi |
| 2 | ✅ | Relay v1: Postgres, Ed25519 auth, pairing, op log, WS, CLI |
| 3 | ✅ | Desktop sync runtime + Devices & Sync UI + `sync-smoke` |
| 4 | ✅ | `kurobar-sync` consolidation + mobile shell + notifikasi lokal |
| 5 | ✅ | Shared `kurobar-client`, mobile pairing + sync dua arah, devices/revoke |
| 6 | ✅ | Presence terenkripsi, live notch card, remote media/volume, E2E nyata |
| 7a | ✅ | Key rotation/epoch, pairing epoch, revoke cleanup, rate limit |
| 7b | ✅ | Keyring/Keystore, WorkManager, Android 13+, recovery UX |
| 8 | ✅ | Release: signing, CI, crash reporting, onboarding, distribusi |

Sisa: publikasi repo/GitHub Release dan opsional Play Store.

---

## 2. Repo dan path

Semua repo bersaudara di `/home/ghifari`:

| Repo | Isi |
|---|---|
| `kurobar-core` | Desktop Tauri, Hub, sync adapter, presence/command loop |
| `kurobar-relay` | Relay axum + CLI + Postgres (ops, status, commands) |
| `kurobar-sync` | Shared `kurobar-protocol` + `kurobar-store` + `kurobar-client` |
| `kurobar-mobile` | Tauri Android: shell, pairing/sync, Live from Desktop |
| `kurobar-landing`, `kurobar-ui` | Marketing / shared UI (tidak berubah) |
| `angernotch` | Monorepo arsip + salinan dokumen/evidence |

**Path dependency dev:** `kurobar-core`, `kurobar-relay`, dan `kurobar-mobile`
memakai `../kurobar-sync/crates/...`. Jangan hapus/rename folder `kurobar-sync`.

Commit Iterasi 5 (13 Desember 2026):

- `kurobar-sync` `b9238c9` — shared client/engine/pairing.
- `kurobar-core` `ee3523c` + `7e17e52` + `c87d55b`.
- `kurobar-mobile` `182ced7` + `7027460`.
- `angernotch` `8a27c2c` + `b008696`.
- `kurobar-relay` tidak berubah (`ffabba8`).

Commit Iterasi 6 dicatat di bagian akhir file ini setelah commit.

---

## 3. Kondisi arsitektur sekarang

```text
Desktop:
  Hub UI + notch
    ↕ Tauri commands/events
  sync adapter → kurobar-client SyncEngine → RelayClient → HTTP /ops
  presence loop → seal status → PUT /status; GET /commands → PlatformProvider
    ↕
  kurobar-store SQLite + outbox + remote_command_cursor

Relay:
  axum + Postgres
  auth Ed25519, pairing, ops ciphertext
  device_status (latest per device/kind) + remote_commands (24h)

Mobile:
  Home/Notes/Reminders/Settings + Live from Desktop card
  sync loop 3 detik; remote loop 2 detik
  WorkManager 15 menit + one-time setelah background
  sync.json sealed oleh Android Keystore; recovery UX di Settings
  commands sealed dengan space key, target device desktop
```

### Desktop
- `src-tauri/src/sync/mod.rs`: adapter Tauri (command, event, QR).
- `src-tauri/src/sync/presence.rs`: publish status (2 detik saat berubah,
  heartbeat 5 detik), poll command (2 detik), apply ke `PlatformProvider`.
- `PlatformState.latest` menyimpan snapshot watcher; presence tidak polling OS
  dua kali.
- `remote_command_cursor` di SQLite; poll pertama mengabaikan command >120 detik.
- `sync-host --presence` adalah harness untuk E2E (publish status palsu,
  terima command, print log).

### Relay
- Migrasi `0002_presence.sql`: `device_status`, `remote_commands`.
- Endpoint: `GET/PUT /v1/spaces/{space}/status`,
  `GET/POST /v1/spaces/{space}/commands`.
- Status upsert hanya jika `updated_at` lebih baru.
- Command idempoten per `command_id`, target harus device aktif.
- `last_seen_at` diperbarui pada setiap auth HTTP/WS.
- Static X25519 (belum rotasi key/epoch).

### Mobile
- `src-tauri/src/sync.rs`: pairing/sync/device command.
- `src-tauri/src/remote.rs`: poll status 2 detik, `notch_command`, optimistic.
- `src-tauri/src/secure.rs` + Kotlin `KeystoreHelper`: AES-256-GCM di
  AndroidKeyStore, JNI dari `SyncNative.installKeystore`.
- `src-tauri/src/bridge.rs` + Kotlin `SyncWorker`: sync tanpa UI lewat
  WorkManager; `SYNC_LOCK` proses-wide.
- `src/lib/remote.ts`: store `remoteStatus`; Home card.
- Kontrol: play/pause, prev, next, volume slider, mute.
- Stale jika `updated_at` > 8 detik; kontrol disable.
- QR kamera masih belum ada.

---

## 4. Verifikasi saat ini

```bash
# shared
cd kurobar-sync
cargo test --workspace            # 32 passed
cargo clippy --workspace --all-targets -- -D warnings

# core
cd kurobar-core
cargo test --manifest-path src-tauri/Cargo.toml --offline   # 24 passed + 1 ignored
npm run check                     # 0 errors/warnings
npm run build
cargo build --manifest-path src-tauri/Cargo.toml --bin kurobar --offline

# relay
cd kurobar-relay
cargo clippy --workspace --all-targets -- -D warnings

# mobile
cd kurobar-mobile
npm run check                     # 0 errors/warnings
npm run build
cd src-tauri && cargo check && cargo clippy --all-targets -- -D warnings

# e2e
./kurobar-core/scripts/iteration3-desktop-e2e.sh   # PASS
./kurobar-relay/scripts/iteration2-e2e.sh          # PASS
```

Iterasi 6 E2E:
- Harness ↔ relay ↔ phone: status, pause, volume, mute, offline/stale, recovery.
- Desktop nyata (MPRIS stub + PipeWire) ↔ phone: play, volume 39%, mute.
- Bukti: `docs/mobile-sync/evidence/iteration6-*`.

Iterasi 7b E2E:
- API 30: `sync.json` sealed, WorkManager worker menarik note tanpa UI dan
  memposting notifikasi; revoke → 403, reset pairing, re-pair berhasil.
- API 35: permission prompt `POST_NOTIFICATIONS`, test notification, pairing +
  6 notes, Keystore.
- Bukti: `docs/mobile-sync/evidence/iteration7b-*`.

Iterasi 8:
- Signed APK arm64 10.1 MB + arm 8.0 MB, versionName 1.0.0, versionCode 10000,
  `apksigner` v2 verified.
- Release x86_64 dipasang di API 30: onboarding, Settings, Diagnostics.
- Bug R8 WorkManager `WorkDatabase_Impl` ditemukan dan diperbaiki lewat
  keep rules.
- CI mobile + desktop dan workflow release tag `v*` ditambahkan.
- Bukti: `docs/mobile-sync/evidence/iteration8-*`, `release.md`.

---

## 5. Iterasi 7b — selesai

**Key storage**
- `kurobar-client::config::ConfigProtector` + `CONFIG_MAGIC`; file sealed
  0600, atomic replace, migrasi otomatis dari plaintext.
- Desktop `sync/secure.rs`: OS keyring (Secret Service/Credential Manager),
  XChaCha20-Poly1305, fallback `sync.key` 0600 hanya bila belum ada config.
- Android `secure.rs` + `KeystoreHelper.kt`: AES-256-GCM di AndroidKeyStore,
  alias `kurobar-sync-config-v1`; key tidak pernah masuk Rust.
- Status sync membawa `protection` dan ditampilkan di Settings/Hub.

**Background sync**
- `SyncWorker` + `SyncScheduler`: periodic 15 menit, network constraint,
  exponential backoff, one-time 60 detik setelah onStop.
- `SyncNative.syncOnce` menjalankan `SyncEngine` tanpa UI, mendukung
  `ok`/`unpaired`/`error`; notifikasi low priority bila ada update.
- `SYNC_LOCK` mencegah worker dan loop foreground bertabrakan.
- API 33+ memeriksa `POST_NOTIFICATIONS`; manifest sudah mendeklarasikannya.

**Recovery UX**
- Kartu revoked + tombol reset pairing.
- Konfirmasi unpair inline yang menjelaskan konsekuensinya.
- Bagian Recovery: revoked phone, unpair, lost device.
- Setelah unpair, device id berputar dan `sync.json` dihapus; re-pair berhasil.

**Batasan**
- Foreground service tidak ditambahkan.
- Reminder yang tiba lewat background sync baru dijadwalkan saat app dibuka.
- Periodic work minimum 15 menit; Doze bisa menunda.
- API 35 dipakai untuk permission + foreground/Keystore; worker end-to-end
  diverifikasi di API 30.
- Keyring desktop baru diuji di Linux/gnome-keyring; Credential Manager Windows
  belum diuji.
- APK masih debug (~293 MB).

---

## 5b. Iterasi 8 — selesai

**Release**
- Gradle signing dari `keystore.properties`/`KUROBAR_*`; script release
  memverifikasi signature dan menulis SHA-256.
- Versi 1.0.0 (`versionCode` default 10000).
- Keep rules untuk WorkManager Room, Worker, JNI classes.

**CI**
- `kurobar-mobile/.github/workflows/ci.yml` + `release.yml`.
- `kurobar-core/.github/workflows/ci.yml`.
- Release workflow memakai secrets keystore dan publish GitHub Release.

**Crash reporting**
- Rust panic hook + Kotlin uncaught handler menulis laporan lokal.
- Diagnostics di Settings mobile dan Hub Settings; copy/clear.
- Tidak ada upload otomatis.

**Onboarding**
- Welcome sheet pertama: local-first, pairing, notification permission.
- localStorage `kurobar.onboarded.v1`.

**Batasan**
- Workflow belum dieksekusi di GitHub karena mobile/sync belum punya remote.
- Play Store/AAB belum; desktop bundle belum ditandatangani.
- Crash report lokal, bukan layanan remote.

---

## 6. Keputusan/risiko yang masih terbuka

- **Key storage:** desktop keyring/Android Keystore sudah; fallback desktop
  `sync.key` 0600 bila keyring tidak tersedia.
- **Rate limit:** in-memory per relay instance; belum terdistribusi.
- **Transport presence:** polling 2 detik; belum push WS/SSE.
- **Command retention:** 24 jam; belum ada ack eksplisit per command.
- **Satu desktop:** status terbaru menang jika ada beberapa desktop.
- **Media UI:** artwork, scrub/seek, shuffle/repeat belum tampil.
- **Background sync:** WorkManager sudah; foreground service belum.
- **Reminder background:** alarm lokal baru dijadwalkan saat app dibuka.
- **QR kamera:** pairing mobile masih paste link.
- **Android 13+ notification permission:** sudah diuji di API 35.
- **Release:** signed APK sudah; Play Store/AAB dan CI GitHub belum dijalankan.
- **Crash reporting:** lokal; belum ada layanan remote.

---

## 7. Environment/toolchain

- Android SDK: `/home/ghifari/Android/Sdk`
- JDK 17: `/home/ghifari/.local/opt/jdk-17.0.21.1+2`
- NDK: `27.0.12077973`
- AVD stabil: `kurobar_aosp` (AOSP API 30, x86_64)
- Emulator:
  ```bash
  emulator -avd kurobar_aosp -no-window -no-audio -no-boot-anim \
    -no-snapshot -gpu swiftshader_indirect -memory 1024
  ```
- Postgres uji:
  ```bash
  docker run -d --name kurobar-pg \
    -e POSTGRES_PASSWORD=kurobar -e POSTGRES_DB=kurobar \
    -p 55432:5432 postgres:16-alpine
  ```
- Relay lokal:
  ```bash
  cd kurobar-relay
  DATABASE_URL=postgres://postgres:kurobar@127.0.0.1:55432/kurobar \
  RELAY_BIND=0.0.0.0:8787 ./target/debug/kurobar-relay
  ```
- Pairing/sync harness:
  ```bash
  src-tauri/target/debug/sync-host --dir /tmp/host \
    --relay http://<LAN-IP>:8787 --pair --name desktop-host
  src-tauri/target/debug/sync-host --dir /tmp/host --sync 30
  ```
- Presence harness:
  ```bash
  src-tauri/target/debug/sync-host --dir /tmp/host --presence \
    --title "Night Drive" --artist "Kuro" --volume 64 --seconds 120
  ```
- Desktop nyata untuk uji presence:
  ```bash
  DISPLAY=:0 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus \
  KUROBAR_DATA_DIR=/tmp/desktop ./src-tauri/target/debug/kurobar
  ```
  Media bisa disimulasikan dengan MPRIS Python (`dbus-python` + PyGObject).
- Cleartext Android hanya debug; production butuh TLS relay.

---

## 8. Dokumen acuan

- `kurobar-core/docs/mobile-sync/analysis.md`
- `kurobar-core/docs/mobile-sync/iteration-{0,1,2,3,4,5,6,7a,7b,8}-report.md`
- `kurobar-core/docs/mobile-sync/evidence/`
- `kurobar-core/docs/mobile-sync/release.md`
- `kurobar-relay/docs/protocol-v1.md`
- `kurobar-sync/README.md`
- `kurobar-mobile/README.md`

Mulai dari dokumen ini; laporan per iterasi menyimpan detail dan bukti.

---

## 9. Commit Iterasi 6

- `kurobar-sync` `3d0de32` — presence crypto + client methods.
- `kurobar-relay` `5f64745` — status/commands endpoints + migration 0002.
- `kurobar-core` `7403b7d` — presence loop, command poller, harness.
- `kurobar-core` `cf6b279` — report, evidence, handoff.
- `kurobar-mobile` `28d3eb6` — Live from Desktop card + remote controls.
- `angernotch` `342c459` — salinan laporan/evidence.

Commit Iterasi 7a:

- `kurobar-sync` `45b4161` — epoch key history, rotation, refresh.
- `kurobar-relay` `1cdb230` — POST /keys, pairing epoch, revoke cleanup,
  rate limit.
- `kurobar-core` `c31d1eb` — rotate on revoke, epoch-aware sync/presence.
- `kurobar-core` `14612a7` — laporan, evidence, handoff.
- `kurobar-mobile` `33e3e93` — refresh keys, rotate on revoke.
- `angernotch` `f0c48af` — salinan docs/evidence.

Commit Iterasi 7b:

- `kurobar-sync` `5dcf0a1` — `ConfigProtector`, sealed config, migrasi.
- `kurobar-core` `a2acc4f` — OS keyring desktop, status protection, Hub UI.
- `kurobar-mobile` `757aad0` — Android Keystore, WorkManager, recovery UX.
- `kurobar-core` `5d9735e` — laporan, evidence, handoff.
- `angernotch` — salinan docs/evidence (diisi setelah commit).

Commit Iterasi 8:

- `kurobar-core` `782f877` — local crash reports + Hub diagnostics.
- `kurobar-mobile` `f0b74c0` — onboarding + mobile crash reports.
- `kurobar-mobile` `0ed6190` — release signing, CI, release workflow, 1.0.0.
- `kurobar-core` `9917c49` — laporan, evidence, release docs, desktop CI.
- `angernotch` — salinan docs/evidence (diisi setelah commit).
