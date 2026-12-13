# Iteration 6 — Live notch status + remote media/volume

**Tanggal:** 13 Desember 2026  
**Status:** selesai  
**Ruang lingkup:** presence terenkripsi, remote command, kartu Live from
Desktop, kontrol media/volume, verifikasi desktop nyata.

---

## 1. Hasil

| Item | Status |
|---|---|
| Relay `device_status` + `remote_commands` (migrasi 0002) | ✅ |
| Endpoint status GET/PUT + commands GET/POST | ✅ |
| Payload presence/command terenkripsi + signature + AAD | ✅ |
| Desktop publish status 2 detik / heartbeat 5 detik | ✅ |
| Desktop command poller + apply ke PlatformProvider | ✅ |
| Mobile poll status + kartu Live from Desktop | ✅ |
| Play/pause, next/prev, volume, mute dari HP | ✅ |
| Optimistic UI + status offline/stale | ✅ |
| `last_seen_at` relay diperbarui | ✅ |
| E2E harness ↔ relay ↔ phone | ✅ |
| E2E desktop nyata (MPRIS + PipeWire) ↔ phone | ✅ |
| Push via WebSocket (masih polling) | ❌ Iterasi 7 |
| Seek/progress scrub dari HP, artwork | ❌ nanti |

---

## 2. Relay

Migrasi `0002_presence.sql`:

- `device_status` — satu baris terbaru per `(space, device, kind)`.
- `remote_commands` — antrean command per target dengan `seq`, idempoten lewat
  `command_id`, dibersihkan setelah 24 jam.

Endpoint baru:

| Method | Path | Fungsi |
|---|---|---|
| `GET` | `/v1/spaces/{space}/status` | Status device lain di space |
| `PUT` | `/v1/spaces/{space}/status` | Upsert status device sendiri |
| `GET` | `/v1/spaces/{space}/commands?since=` | Command untuk device auth |
| `POST` | `/v1/spaces/{space}/commands` | Kirim command ke target |

- Status hanya diterima jika `updated_at` lebih baru (tidak menimpa yang baru
  dengan yang lama).
- Target command harus device aktif di space yang sama; target revoked ditolak.
- `authenticate_http`/`authenticate_ws` sekarang memperbarui `last_seen_at`
  secara fire-and-forget (gap Iterasi 5).
- Batas ciphertext 16 KiB, validasi base64, rate limit mengikuti auth yang ada.

---

## 3. Shared `kurobar-client`

Modul `presence`:

- `MediaStatus`, `VolumeStatus`, `NotchPresence`, `StatusPayload`,
  `RemoteAction`, `RemoteCommand`, `SealedBlob`.
- `seal_status` / `open_status`, `seal_command` / `open_command`.
- XChaCha20-Poly1305 dengan AAD yang mengikat device, kind, timestamp, command
  id, dan target; Ed25519 menandatangani AAD + nonce + ciphertext.
- Relay tidak bisa memindahkan status ke device lain atau memutar ulang command
  dengan id lain.
- Unit test: round-trip, binding ke device/time, tamper ciphertext ditolak,
  command round-trip.

Client HTTP baru: `put_status`, `statuses`, `post_command`, `commands`,
`device_public_keys`.

---

## 4. Desktop

- `sync/presence.rs`:
  - Publish status tiap 2 detik saat berubah, heartbeat 5 detik.
  - Cache snapshot platform dari watcher (`PlatformState.latest`) supaya tidak
    polling MPRIS dua kali.
  - Poll command tiap 2 detik, verifikasi sender dari daftar device aktif,
    decrypt, apply ke `PlatformProvider`, cursor `remote_command_cursor`.
  - Guard: pada poll pertama (cursor 0), command lebih tua dari 120 detik
    dilewati agar `play_pause` lama tidak mengubah sesi baru.
  - Event `remote-command` untuk observability.
- `PlatformState` menyimpan snapshot terakhir; watcher memperbarui cache pada
  poll penuh 1.2 detik dan fast-path volume 150 ms.

---

## 5. Mobile

- `src-tauri/src/remote.rs`:
  - Poll status 2 detik saat paired; pilih status notch terbaru; verifikasi
    sender dan decrypt.
  - Command `notch_command(action, percent, positionSecs)` membuat
    `cmd_<uuid>` dan mengirim sealed command ke device desktop.
  - Optimistic update untuk play/pause, mute, volume, seek.
  - Event `notch-status`; state dibersihkan saat unpair.
- Home:
  - Kartu **Live from Desktop**: device, judul/artis, progress (ekstrapolasi
    saat playing), tombol prev/play/next, volume slider + mute.
  - Badge live/stale/not connected; kontrol disable saat stale (>8 detik).
  - Pesan "Open KuroBar on your desktop" saat belum ada status.
- Icon baru: play, pause, prev, next, volume, volume_off.

---

## 6. Verifikasi

```text
kurobar-sync: cargo test --workspace         → 29 passed (6 suites)
kurobar-sync: clippy -D warnings             → clean
kurobar-core: cargo test                     → 20 passed (5 suites)
kurobar-core: npm run check                  → 0 errors, 0 warnings
kurobar-mobile: npm run check                → 0 errors, 0 warnings
kurobar-mobile: npm run build                → sukses
kurobar-mobile: cargo check / clippy         → clean
kurobar-relay: clippy -D warnings            → clean
```

E2E lama tetap PASS:

```text
PASS: iteration 2 e2e
PASS: desktop sync engine two-way
PASS: iteration 3 desktop e2e
```

### E2E mobile ↔ harness

- Status "Night Drive" tampil lengkap dengan progress dan kontrol.
- Pause, volume 24%, mute, next semuanya sampai ke harness dan tampil balik.
- Harness dimatikan → badge "stale", kontrol disable.
- Harness hidup lagi → status pulih otomatis.

### E2E mobile ↔ desktop nyata

- Binary `kurobar` asli + MPRIS stub Python + PipeWire.
- HP menampilkan "Harness Song", artis, durasi, volume sistem.
- Play dari HP → stub MPRIS mencatat `PlayPause -> Playing`.
- Volume 39% dari HP → `wpctl get-volume` = `Volume: 0.39`.
- Mute dari HP → sistem menjadi unmuted.
- Heartbeat 5 detik membuat kartu tetap "live"; volume sistem dikembalikan ke
  62% setelah uji.

Bukti:

- `docs/mobile-sync/evidence/iteration6-live-notch.txt`
- `docs/mobile-sync/evidence/iteration6-*.png`
- `docs/mobile-sync/evidence/iteration6-mpris.txt`
- `docs/mobile-sync/evidence/iteration6-commands.txt`

---

## 7. Batasan

- Masih polling 2 detik; belum push WebSocket/SSE.
- Command retensi 24 jam di relay; belum ada ack eksplisit.
- Hanya satu desktop yang ditampilkan (status terbaru menang).
- Artwork, scrub progress, dan kontrol shuffle/repeat belum ada di UI.
- Command yang dibuat saat desktop offline tetap diantrikan maksimal 24 jam.
- Mobile poll hanya saat proses hidup; background poll belum ada.
- Rate limit khusus presence/command belum dipisah dari limit auth umum.

---

## 8. Berikutnya — Iterasi 7

1. Key rotation/epoch dan wrapped key per epoch.
2. Key storage OS keyring/Android Keystore (bukan plaintext 0600).
3. Revoke push/penutupan sesi, cleanup command/status.
4. Background sync/WorkManager + foreground service.
5. Recovery saat `sync.json` hilang; audit rate limit.
