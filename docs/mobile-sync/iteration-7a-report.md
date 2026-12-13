# Iteration 7a — Key rotation, revoke, cleanup

**Tanggal:** 13 Desember 2026  
**Status:** 7a selesai; 7b (key storage + background sync) menyusul  
**Ruang lingkup:** epoch key history, rotasi kunci, pairing setelah rotasi,
revoke bersih, rate limit, cleanup, recovery lewat re-pair.

---

## 1. Hasil

| Item | Status |
|---|---|
| `space_keys` per epoch + migrasi config lama | ✅ |
| `wrap_epoch_key` / `unwrap_epoch_key` dengan AAD | ✅ |
| Relay `device_keys.from_device_id` + `POST /keys` | ✅ |
| `spaces.current_epoch` + `pairings.wrapped_epoch` | ✅ |
| Engine push/pull per epoch + refresh otomatis | ✅ |
| Pairing setelah rotasi membawa epoch yang benar | ✅ |
| Pairing baru menerima key history (epoch lama) | ✅ |
| Revoke: hapus status/command/keys + WS close | ✅ |
| Rate limit status/command/keys + cleanup | ✅ |
| `last_seen_at` terisi | ✅ |
| E2E rotasi + revoke (harness & phone) | ✅ |
| Keyring/Keystore | ❌ 7b |
| Background sync WorkManager | ❌ 7b |

---

## 2. Config epoch

`SyncConfig` sekarang menyimpan histori:

```json
{
  "epoch": 6,
  "space_key": "<key epoch 6>",
  "space_keys": [
    {"epoch": 1, "key": "..."},
    {"epoch": 2, "key": "..."}
  ]
}
```

- Config lama dinormalisasi saat load (satu `space_key` menjadi epoch 1).
- `space_key()` mengembalikan key epoch tertinggi; `key_for_epoch` untuk
  dekripsi histori.
- `add_space_key` mengganti current epoch dan merapikan urutan.

---

## 3. Rotasi

`kurobar-protocol`:

- `wrap_epoch_key(shared, space_id, epoch, target_device_id, key)`.
- AAD + HKDF info mengikat space, epoch, dan target; wrapped key tidak bisa
  dipindah device/epoch.

`kurobar-client`:

- `rotate_space_key`: ambil device aktif, generate key baru, wrap untuk tiap
  target, upload, simpan epoch baru.
- `sync_epoch_keys`: tarik `GET /keys`, buka wrapped key dengan X25519 +
  sender, tambahkan ke config.
- `SyncEngine::sync_once` memanggil `refresh_keys` dulu, memakai key sesuai
  `envelope.epoch` saat pull, dan melaporkan `keys_updated` agar caller
  menyimpan config.
- Status/command presence mencoba semua epoch key (newest first).

Relay:

- `POST /v1/spaces/{space}/keys` menyimpan wrapped key per device/epoch.
- `device_keys.from_device_id` dicatat (approve = pairing creator).
- `spaces.current_epoch` diperbarui setiap upload (termasuk upload kosong saat
  revoke device terakhir).
- `GET /keys` mengembalikan epoch, wrapped key, dan sender.
- `approve_pairing` memakai `spaces.current_epoch`, bukan hardcode 1.
- Pairing status mengembalikan `wrapped_epoch`, sehingga device yang join
  menyimpan key di epoch yang benar.
- Saat approve, host juga meng-upload wrapped key untuk epoch lama ke device
  baru, jadi histori tetap bisa dibaca.

---

## 4. Revoke dan cleanup

`revoke_device` sekarang satu transaksi:

- set `revoked_at`;
- hapus `device_status` device tersebut;
- hapus `remote_commands` yang dikirim/ditujukan ke device tersebut;
- hapus `device_keys` device tersebut;
- publish `DeviceRevoked` ke WS sehingga koneksi device itu ditutup.

Tambahan:

- Status lebih tua dari 5 menit dihapus opportunistic.
- Command lebih tua dari 24 jam dihapus saat post.
- Rate limit fixed-window per device: status 90/menit, command 60/menit,
  key upload 10/menit (HTTP 429).
- `last_seen_at` diperbarui pada auth HTTP/WS.

Desktop dan mobile memanggil `rotate_space_key` setelah `revoke_device`; jika
rotasi gagal, command mengembalikan error yang menyebut revoke sudah terjadi.

---

## 5. Recovery

- `sync_unpair` menghapus config, reset cursor, dan merotasi device id.
- Device yang kehilangan `sync.json` bisa unpair/re-pair; pairing baru
  menerima epoch terbaru + histori dari host.
- Re-pair setelah revoke berhasil dengan device id baru (diuji).

---

## 6. Verifikasi

```text
kurobar-protocol: 12 tests
kurobar-store:    11 tests
kurobar-client:    8 tests
kurobar-relay:     1 test (rate limiter), clippy clean
kurobar-core:     20 tests, svelte-check 0/0
kurobar-mobile:   svelte-check 0/0, build sukses, clippy clean

PASS: iteration 2 e2e
PASS: iteration 3 desktop e2e
```

E2E rotasi (harness):

- Pairing A/B epoch 1; note pre-rotation terkirim.
- A rotate → epoch 2; B sync → fetch key epoch 2, dapat note post-rotation,
  tetap bisa baca note epoch 1.
- Revoke B → epoch 3, B 403, keys B dihapus, note baru tidak sampai.
- Pairing C setelah rotasi: C masuk epoch 4, mendapat key epoch 1..3, dan
  membaca seluruh histori.

E2E mobile:

- Phone fresh join di epoch 5, menarik keys 1..5 dan 3 notes (cursor 26).
- Revoke phone → epoch 6; Settings menampilkan
  `relay error 403 Forbidden: device is revoked`, data lokal tetap.

Bukti:

- `docs/mobile-sync/evidence/iteration7a-rotation-revoke.txt`
- `docs/mobile-sync/evidence/iteration7a-phone-*.png`

---

## 7. Batasan / 7b

- `sync.json` masih plaintext 0600; keyring/Keystore belum.
- Background sync (WorkManager/foreground service) belum.
- Android 13+ permission belum diuji di perangkat nyata.
- Rate limit masih in-memory per relay instance (bukan Redis/Postgres).
- WS revoke close sudah ada, tetapi mobile memakai polling.
- Rotasi belum menyertakan epoch di status/command; dekripsi mencoba semua
  key yang dikenal.
- Pairing lama sebelum migrasi 0004 tidak punya `wrapped_epoch`; fallback ke
  epoch 1.

---

## 8. Berikutnya — Iterasi 7b

1. Desktop keyring (Secret Service/Credential Manager) untuk config.
2. Android Keystore membungkus `sync.json` (AES-GCM via JNI/Kotlin).
3. WorkManager sync periodik + foreground service opsional.
4. Uji Android 13+ notification permission.
5. Recovery UX di Settings (jelaskan konsekuensi unpair).
