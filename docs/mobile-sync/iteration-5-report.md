# Iteration 5 — Mobile pairing + encrypted sync

**Tanggal:** 13 Desember 2026  
**Status:** selesai  
**Ruang lingkup:** shared `kurobar-client`, pairing mobile, sync dua arah,
devices/revoke, notifikasi dari reminder tersinkron, E2E desktop ↔ phone.

---

## 1. Hasil

| Item | Status |
|---|---|
| Crate `kurobar-sync/crates/client` | ✅ |
| Core memakai client shared (tanpa duplikasi) | ✅ |
| Mobile sync config + loop 3 detik | ✅ |
| Pairing mobile via link + SAS | ✅ |
| Device list + revoke + unpair | ✅ |
| Sync dua arah desktop ↔ phone | ✅ |
| Outbox offline + drain saat relay hidup | ✅ |
| Restart app mempertahankan pairing | ✅ |
| Notifikasi dari reminder tersinkron | ✅ |
| Revoke ditegakkan relay (403) | ✅ |
| QR kamera mobile | ❌ Iterasi berikutnya |
| Background sync (WorkManager) | ❌ Iterasi 7 |

---

## 2. Shared client

Repo `kurobar-sync` sekarang berisi tiga crate:

```text
crates/protocol   wire types, HLC, crypto
crates/store      SQLite schema, CRUD, outbox
crates/client     relay HTTP client, sync engine, pairing
```

`kurobar-client`:

- `config` — `SyncConfig`, `SyncStatus`, view types, config 0600.
- `client` — `RelayClient` (Ed25519 request auth, pairing, ops, devices).
- `engine` — `SyncEngine`: flush outbox, pull, verifikasi, decrypt, HLC LWW,
  cursor `sync_cursor`.
- `pairing` — parse/build pairing URI, SAS dari X25519, `JoinSession`,
  `approve_pending`, `ensure_host_config`.

Core `src-tauri/src/sync/mod.rs` sekarang adapter Tauri tipis (command +
status + event + QR SVG). Binary `sync-smoke` dan `sync-host` memakai crate
yang sama. Tidak ada lagi salinan client/config/engine di core.

`kurobar-store` ditambah `reset_device_id` agar device yang sudah revoke bisa
pairing ulang dengan identitas baru.

---

## 3. Mobile

### Backend `src-tauri/src/sync.rs`

- `SyncState`: config dir, status, lock sync, state pairing.
- Loop foreground 3 detik saat `sync.json` ada; berhenti/menunggu jika belum
  paired.
- Event: `sync-status`, `sync-updated`, `sync-paired`.
- Command: `sync_status`, `sync_pair_join`, `sync_pair_cancel`, `sync_now`,
  `sync_devices`, `sync_revoke_device`, `sync_unpair`.
- Nama device dari `getprop ro.product.model`, platform `android`.
- Join yang gagal karena `device already exists` akan merotasi device id dan
  mencoba sekali lagi.
- Unpair menghapus config, mereset cursor, dan merotasi device id; data lokal
  tetap.

### UI

- `src/lib/sync.ts`: store status, bridge event, `dataVersion`.
- Settings:
  - form paste pairing link + tombol Pair;
  - kartu SAS saat menunggu approval;
  - status paired/online, queued, cursor, last sync, space, relay;
  - device list dengan tombol Revoke;
  - Sync now, Refresh devices, Unpair;
  - error relay ditampilkan.
- Home/Notes/Reminders reload saat `sync-updated`; notifikasi dijadwalkan ulang
  dari daftar reminder terbaru (queue serial agar tidak saling membatalkan).
- Home sync card menampilkan status nyata dan tombol Pair/Manage.
- `MainActivity.kt` tidak lagi memakai `enableEdgeToEdge()` supaya bottom tab
  bar tidak tertutup navigation bar Android.

---

## 4. Verifikasi

```text
kurobar-sync: cargo test --workspace        → 25 passed (6 suites)
kurobar-sync: cargo clippy -D warnings       → clean
kurobar-core: cargo test                     → 18 passed (5 suites)
kurobar-core: npm run check                  → 0 errors, 0 warnings
kurobar-mobile: npm run check                → 0 errors, 0 warnings
kurobar-mobile: npm run build                → sukses
kurobar-mobile: cargo check / clippy         → clean
kurobar-relay: cargo clippy -D warnings      → clean
```

E2E lama tetap PASS:

```text
PASS: desktop sync engine two-way
PASS: iteration 3 desktop e2e
PASS: iteration 2 e2e
```

### E2E mobile (API 30 AOSP, debug APK)

- Pairing link + SAS `616177`, host approve, mobile tersimpan.
- Note pra-pairing ikut terkirim; desktop → phone dan phone → desktop dua arah.
- Relay dimatikan: note tersimpan, status “Paired · offline · 1 queued”.
- Relay hidup: outbox terkirim ke host, status kembali online.
- Force-stop + relaunch: pairing bertahan, note baru masuk.
- Reminder desktop “20m sync reminder” muncul di phone dengan
  “1 active · 1 scheduled”; `dumpsys alarm` menunjukkan alarm
  `TimedNotificationPublisher`.
- Reminder baru muncul live tanpa pindah halaman.
- Dismiss di phone tersinkron ke host (`updated=reminder`).
- Reminder “1m fire reminder” + `am kill` → notifikasi tetap muncul
  (`android.title=KuroBar reminder`, `android.text=fire reminder`).
- Revoke phone → Settings menampilkan
  `relay error 403 Forbidden: device is revoked`.
- Unpair → data lokal tetap; pairing ulang berhasil dengan device id baru.

Bukti:

- `docs/mobile-sync/evidence/iteration5-mobile-pairing-sync.txt`
- `docs/mobile-sync/evidence/iteration5-*.png`

---

## 5. Batasan

- QR kamera belum ditambahkan; pairing lewat paste link (fallback manual yang
  diwajibkan). Scanner bisa ditambahkan tanpa mengubah protokol.
- Sync hanya berjalan saat proses app hidup; belum ada WorkManager/foreground
  service.
- `sync.json` masih plaintext 0600 di app sandbox; keystore/rotation di
  Iterasi 7.
- Revoke terdeteksi lewat error 403 pada request berikutnya; belum ada push
  event revoke.
- `last_seen_at` dari relay masih `null` (belum diperbarui handler).
- Re-pairing setelah unpair memakai device id baru sehingga tampil sebagai
  perangkat baru di daftar.
- Uji runtime memakai emulator AOSP API 30; Android 13+ permission belum diuji.
- APK debug besar (~288 MB).

---

## 6. Berikutnya — Iterasi 6

1. Live notch status di mobile (lagu, media, volume).
2. Remote control media/volume dari phone ke desktop.
3. Channel realtime tambahan di relay + command remote.
4. Test dua arah dengan desktop app nyata.
