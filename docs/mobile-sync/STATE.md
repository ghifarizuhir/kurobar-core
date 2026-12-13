# Mobile Sync — Session State (handoff)

**Tanggal:** 13 Desember 2026  
**Status:** Iterasi 0–4 selesai. Sisa 4 iterasi: 5, 6, 7, 8.  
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
| 5 | ⏳ | Mobile pairing/sync; extract client ke `kurobar-sync` |
| 6 | ⏳ | Live notch status + remote media/volume |
| 7 | ⏳ | Hardening: key rotation/epoch, revoke, key storage, recovery |
| 8 | ⏳ | Release: signing, CI, crash reporting, onboarding, distribusi |

Estimasi sisa: 8–10 minggu part-time. Iterasi 7 dan 8 bisa digabung jika ingin
lebih pendek, tetapi jangan gabungkan 5 dengan 6.

---

## 2. Repo dan path

Semua repo bersaudara di `/home/ghifari`:

| Repo | Isi |
|---|---|
| `kurobar-core` | Desktop Tauri, Hub, `src-tauri/src/sync/`, Devices & Sync UI |
| `kurobar-relay` | Relay axum + CLI + Postgres migrations + protocol docs |
| `kurobar-sync` | Shared `kurobar-protocol` + `kurobar-store` |
| `kurobar-mobile` | Tauri Android shell (local-only; belum sync) |
| `kurobar-landing`, `kurobar-ui` | Marketing / shared UI (tidak berubah) |
| `angernotch` | Monorepo arsip + salinan dokumen/evidence |

**Path dependency dev:** `kurobar-core`, `kurobar-relay`, dan `kurobar-mobile`
memakai `../kurobar-sync/crates/...`. Jangan hapus/rename folder `kurobar-sync`.

**Belum ada commit** di semua repo. Semua perubahan masih untracked/modified
untuk direview.

---

## 3. Kondisi arsitektur sekarang

```text
Desktop:
  Hub UI (Devices & Sync)
    ↕ Tauri commands/events
  sync loop 3s → RelayClient → HTTP /ops
    ↕
  kurobar-store SQLite + outbox

Relay:
  axum + Postgres
  auth Ed25519, pairing token, wrapped space key
  ops ciphertext + HLC metadata + signature

Mobile:
  Shell Home/Notes/Reminders/Settings
  kurobar-store SQLite lokal
  local notifications
  BELUM pairing/sync
```

### Desktop
- `src-tauri/src/sync/{mod,config,client,engine}.rs`.
- Polling 3 detik (bukan WebSocket desktop).
- Host pairing: create space, QR, SAS, approve.
- Join: URI → join → poll → unwrap key → `sync.json`.
- Outbox dari Iterasi 1 dienkripsi/ditandatangani; remote apply HLC LWW tanpa echo.
- Event `sync-status`, `sync-updated`, `sync-paired`.
- `sync.json` disimpan 0600 di app-data directory.
- Protocol/store diambil dari `../kurobar-sync`.

### Relay
- Endpoint v1 ada di `kurobar-relay/README.md` dan `docs/protocol-v1.md`.
- Postgres schema: spaces/devices/pairings/device_keys/ops.
- Docker Compose memakai additional context `sync: ../kurobar-sync`.
- Static X25519 (belum rotasi key/epoch).
- Nonce cache in-memory; revoke tidak menutup WS yang sudah terbuka.
- CLI: `crates/cli` (`kurobar-cli`).

### Mobile
- Backend `src-tauri/src/api.rs` memakai `kurobar_store` yang sama.
- UI bottom nav: Home/Notes/Reminders/Settings.
- Quick capture: parser reminder → reminder, selain itu note.
- Notifikasi lokal dijadwalkan dari JS (`Schedule.at`, reschedule via `cancelAll`).
- Settings masih placeholder “not paired”.
- Barcode scanner plugin sudah dilepas dari Cargo/capability; akan dikembalikan
  saat pairing mobile di Iterasi 5.

---

## 4. Verifikasi saat ini

```bash
# shared
cd kurobar-sync
cargo test --workspace            # 22 passed

# core
cd kurobar-core
cargo test --manifest-path src-tauri/Cargo.toml --offline   # 19 passed
npm run check                     # 0 errors/warnings
npm run build

# relay
cd kurobar-relay
cargo clippy --workspace --all-targets -- -D warnings
# unit test relay sekarang 0; e2e ada di scripts

# mobile
cd kurobar-mobile
npm run check                     # 0 errors/warnings
npm run build
cd src-tauri && cargo check
```

E2E yang pernah PASS:

- `kurobar-core/scripts/iteration3-desktop-e2e.sh`
  → `PASS: iteration 3 desktop e2e`
- `kurobar-relay/scripts/iteration2-e2e.sh`
  → `PASS: iteration 2 e2e` (relay + CLI, offline/restart/watch)
- Mobile runtime (API 30): quick capture, notes edit, snooze/dismiss,
  test notification after `am kill`.

---

## 5. Iterasi 5 — next task list

Tujuan: mobile bisa pairing dan sync dua arah dengan desktop.

1. **Extract client ke shared crate**
   - Pindahkan `kurobar-core/src-tauri/src/sync/{config,client,engine}.rs`
     menjadi `kurobar-sync/crates/client`.
   - Core `sync/mod.rs` menjadi adapter Tauri tipis.
   - Mobile memakai crate client yang sama.
2. **Mobile sync config/state**
   - `sync.json` di app-data Android, 0600.
   - Device identity = `kurobar_store::ensure_device_id`.
   - Outbox pump + pull/apply + cursor.
3. **Pairing mobile**
   - Re-add `tauri-plugin-barcode-scanner` + capability jika QR dipakai.
   - Manual code fallback wajib.
   - Host desktop: `sync_pair_start`/status/approve.
   - Mobile join: `sync_join_start(uri)` + poll approval + unwrap key.
4. **Devices page mobile**
   - Status paired/online, space id, device list, revoke.
5. **Notifications dari reminder tersinkron**
   - Reschedule setelah apply remote; cancel saat dismiss/snooze.
6. **E2E**
   - Desktop A ↔ mobile B dua arah.
   - Offline queue kedua sisi.
   - Restart app/relay.
   - Revoke device.

---

## 6. Keputusan/risiko yang masih terbuka

- **Client duplication:** CLI dan core punya client sendiri; Iterasi 5 harus
  menyatukannya di `kurobar-sync/crates/client`.
- **Key storage:** `sync.json` masih plaintext 0600; OS keyring/Keystore belum.
- **Key rotation:** static X25519, belum ada epoch/rotation.
- **Mobile background sync:** belum ada WorkManager/foreground service.
- **Android 13+ notification permission:** belum diuji di perangkat/emulator 33+.
- **Theme navigation bar mobile:** build sudah, runtime verification terakhir
  gagal karena emulator mati.
- **Docker:** `docker compose` relay butuh sibling `kurobar-sync`.
- **No commits:** commit/checkpoint sebelum iterasi besar berikutnya.

---

## 7. Environment/toolchain

- Android SDK: `/home/ghifari/Android/Sdk`
- JDK 17: `/home/ghifari/.local/opt/jdk-17.0.21.1+2`
- NDK: `27.0.12077973`
- AVD: `kurobar_api30` (API 30, stabil; API 35 crash di mesin ini)
- Emulator: 720x1280, density 320, memory 1280, `-gpu swiftshader_indirect`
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
  RELAY_BIND=127.0.0.1:8787 ./target/debug/kurobar-relay
  ```
- Cleartext Android hanya debug; production butuh TLS relay.

---

## 8. Dokumen acuan

- `kurobar-core/docs/mobile-sync/analysis.md`
- `kurobar-core/docs/mobile-sync/iteration-{0,1,2,3,4}-report.md`
- `kurobar-core/docs/mobile-sync/evidence/`
- `kurobar-relay/docs/protocol-v1.md`
- `kurobar-sync/README.md`

Setelah compaction, mulai dengan: **“lanjut Iterasi 5, baca STATE.md”**.
