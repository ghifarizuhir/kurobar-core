# Mobile Sync — Session State (handoff)

**Tanggal:** 13 Desember 2026  
**Status:** Iterasi 0–5 selesai. Sisa 3 iterasi: 6, 7, 8.  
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
| 6 | ⏳ | Live notch status + remote media/volume |
| 7 | ⏳ | Hardening: key rotation/epoch, key storage, background sync, recovery |
| 8 | ⏳ | Release: signing, CI, crash reporting, onboarding, distribusi |

Estimasi sisa: 4–6 minggu part-time. Jangan gabungkan 6 dengan 7.

---

## 2. Repo dan path

Semua repo bersaudara di `/home/ghifari`:

| Repo | Isi |
|---|---|
| `kurobar-core` | Desktop Tauri, Hub, `src-tauri/src/sync/` (adapter), Devices & Sync UI |
| `kurobar-relay` | Relay axum + CLI + Postgres migrations + protocol docs |
| `kurobar-sync` | Shared `kurobar-protocol` + `kurobar-store` + `kurobar-client` |
| `kurobar-mobile` | Tauri Android: shell + pairing + sync |
| `kurobar-landing`, `kurobar-ui` | Marketing / shared UI (tidak berubah) |
| `angernotch` | Monorepo arsip + salinan dokumen/evidence |

**Path dependency dev:** `kurobar-core`, `kurobar-relay`, dan `kurobar-mobile`
memakai `../kurobar-sync/crates/...`. Jangan hapus/rename folder `kurobar-sync`.

Commit Iterasi 5 (13 Desember 2026):

- `kurobar-sync` `b9238c9` — shared client/engine/pairing.
- `kurobar-core` `ee3523c` — adapter + `sync-host`.
- `kurobar-core` `7e17e52` — laporan, evidence, handoff.
- `kurobar-mobile` `182ced7` — pairing, sync, devices UI.
- `kurobar-mobile` `7027460` — catatan emulator AOSP.
- `angernotch` `8a27c2c` — salinan laporan/evidence.
- `kurobar-relay` tidak berubah (`ffabba8`).

---

## 3. Kondisi arsitektur sekarang

```text
Desktop:
  Hub UI (Devices & Sync)
    ↕ Tauri commands/events
  sync adapter → kurobar-client SyncEngine → RelayClient → HTTP /ops
    ↕
  kurobar-store SQLite + outbox

Relay:
  axum + Postgres
  auth Ed25519, pairing token, wrapped space key
  ops ciphertext + HLC metadata + signature

Mobile:
  Shell Home/Notes/Reminders/Settings
  Settings: pairing link, SAS, devices, revoke, unpair
  kurobar-client SyncEngine, loop 3 detik saat proses hidup
  local notifications, reschedule setelah apply remote
```

### Desktop
- `src-tauri/src/sync/mod.rs` hanya adapter Tauri (command, event, QR SVG).
- Client/engine/pairing ada di `kurobar-sync/crates/client`.
- Polling 3 detik; host pairing: create space, QR, SAS, approve.
- `sync.json` 0600 di app-data directory.
- `sync-smoke` (engine e2e) dan `sync-host` (harness pairing/notes/reminders)
  memakai crate yang sama.

### Relay
- Endpoint v1 di `kurobar-relay/README.md` dan `docs/protocol-v1.md`.
- Postgres schema: spaces/devices/pairings/device_keys/ops.
- Docker Compose memakai additional context `sync: ../kurobar-sync`.
- Static X25519 (belum rotasi key/epoch).
- Revoke tidak menutup WS yang sudah terbuka; mobile memakai polling sehingga
  request berikutnya mendapat 403.
- CLI: `crates/cli` (`kurobar-cli`).

### Mobile
- `src-tauri/src/sync.rs`: SyncState, loop 3 detik, command pairing/devices.
- `src/lib/sync.ts`: store status + `dataVersion`; halaman reload saat remote
  apply; notifikasi di-reschedule dari daftar terbaru.
- Pairing: paste `kurobar://pair?...` + SAS; `JoinSession` shared.
- `sync_unpair` menghapus config, reset cursor, rotasi device id.
- Join yang kena `device already exists` rotasi id dan retry sekali.
- `MainActivity.kt` tidak memakai `enableEdgeToEdge()` agar tab bar tidak
  tertutup navigation bar.
- QR kamera belum ada; background sync belum ada.

---

## 4. Verifikasi saat ini

```bash
# shared
cd kurobar-sync
cargo test --workspace            # 25 passed
cargo clippy --workspace --all-targets -- -D warnings

# core
cd kurobar-core
cargo test --manifest-path src-tauri/Cargo.toml --offline   # 18 passed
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

Mobile E2E (Iterasi 5): pairing link + SAS, dua arah desktop ↔ phone, offline
queue, restart, synced reminder + notification setelah `am kill`, revoke 403,
unpair + re-pair. Bukti di `docs/mobile-sync/evidence/iteration5-*`.

---

## 5. Iterasi 6 — next task list

Tujuan: phone menampilkan status notch desktop dan bisa mengontrol media/volume.

1. **Relay realtime tambahan**
   - Presence/status channel (WS atau polling ringan) untuk lagu/volume.
   - Command remote terautentikasi (play/pause/next/prev, volume).
2. **Desktop**
   - Kirim snapshot media/volume berkala atau saat berubah.
   - Handler command remote dari phone; hormati device yang di-revoke.
3. **Mobile**
   - Panel "Notch" di Home: lagu, artis, progress, volume.
   - Kontrol media/volume dengan optimistic UI.
   - Indikator offline/queued.
4. **E2E**
   - Desktop memutar lagu → phone menampilkan.
   - Phone pause/next/volume → desktop berubah.
   - Revoke/offline tetap aman.

---

## 6. Keputusan/risiko yang masih terbuka

- **Key storage:** `sync.json` masih plaintext 0600; OS keyring/Keystore belum.
- **Key rotation:** static X25519, belum ada epoch/rotation.
- **Background sync:** belum ada WorkManager/foreground service; sync hanya
  saat proses hidup.
- **QR kamera:** pairing mobile masih paste link; scanner belum diuji di
  perangkat nyata.
- **Revoke:** terdeteksi sebagai error 403 pada request berikutnya; belum ada
  push event revoke.
- **`last_seen_at`:** relay belum memperbarui timestamp ini.
- **APK debug** ~288 MB; ukuran release belum diukur.
- **Emulator:** `kurobar_aosp` (AOSP API 30) adalah target stabil; image
  google_apis API 30 OOM di mesin 7.5 GB.
- **Android 13+ notification permission:** belum diuji.

---

## 7. Environment/toolchain

- Android SDK: `/home/ghifari/Android/Sdk`
- JDK 17: `/home/ghifari/.local/opt/jdk-17.0.21.1+2`
- NDK: `27.0.12077973`
- AVD stabil: `kurobar_aosp` (AOSP API 30, x86_64)
- Emulator (RAM host terbatas):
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
- Relay lokal (bisa diakses emulator lewat IP LAN):
  ```bash
  cd kurobar-relay
  DATABASE_URL=postgres://postgres:kurobar@127.0.0.1:55432/kurobar \
  RELAY_BIND=0.0.0.0:8787 ./target/debug/kurobar-relay
  ```
- Pairing E2E:
  ```bash
  cd kurobar-core
  src-tauri/target/debug/sync-host --dir /tmp/host \
    --relay http://<LAN-IP>:8787 --pair --name desktop-host
  # paste URI di mobile; host auto-approve; sync:
  src-tauri/target/debug/sync-host --dir /tmp/host --sync 30
  ```
- Cleartext Android hanya debug; production butuh TLS relay.

---

## 8. Dokumen acuan

- `kurobar-core/docs/mobile-sync/analysis.md`
- `kurobar-core/docs/mobile-sync/iteration-{0,1,2,3,4,5}-report.md`
- `kurobar-core/docs/mobile-sync/evidence/`
- `kurobar-relay/docs/protocol-v1.md`
- `kurobar-sync/README.md`
- `kurobar-mobile/README.md`

Mulai Iterasi 6 dengan membaca dokumen ini dan `iteration-5-report.md`.
