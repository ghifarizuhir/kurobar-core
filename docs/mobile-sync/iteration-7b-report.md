# Iteration 7b — Key storage, background sync, recovery

**Tanggal:** 13 Desember 2026  
**Status:** 7b selesai; sisa Iterasi 8 (release)  
**Ruang lingkup:** OS keyring desktop, Android Keystore, WorkManager,
notifikasi Android 13+, recovery UX.

---

## 1. Hasil

| Item | Status |
|---|---|
| `ConfigProtector` di `kurobar-client` | ✅ |
| `sync.json` sealed + migrasi plaintext | ✅ |
| Desktop OS keyring (Secret Service) | ✅ (Linux) |
| Windows Credential Manager | ⚠️ belum diuji |
| Fallback key file 0600 bila keyring tidak ada | ✅ |
| Android Keystore AES-256-GCM | ✅ |
| WorkManager sync periodik 15 menit | ✅ |
| Sync singkat setelah app ke background | ✅ |
| Notifikasi background + permission Android 13+ | ✅ |
| Recovery UX (revoked, unpair, lost device) | ✅ |
| Status key storage + background sync di Settings | ✅ |
| Foreground service opsional | ❌ tidak diperlukan |

---

## 2. Config sealing

`kurobar-client` sekarang punya `ConfigProtector`:

```rust
pub trait ConfigProtector: Send + Sync {
    fn label(&self) -> &'static str;
    fn seal(&self, plaintext: &[u8]) -> Result<Vec<u8>, String>;
    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String>;
}
```

- `install_protector` dipanggil sekali per proses.
- File sealed diawali `KUROBAR-SYNC-1\n`; file plaintext lama diawali `{`.
- `load_with`/`save_with` menerima protector eksplisit untuk test/harness.
- `load` menolak file sealed bila protector tidak terpasang; tidak menebak.
- File plaintext lama otomatis dimigrasi saat pertama dibaca.
- Penulisan memakai `sync.json.tmp` + rename, permission `0600`.
- Status sync mengekspos `protection` (`os-keyring`, `device-key-file`,
  `android-keystore`).

---

## 3. Desktop keyring

`src-tauri/src/sync/secure.rs`:

- Keyring `kurobar-sync` / `config-protector-v1` menyimpan kunci acak 32 byte.
- Linux memakai Secret Service (gnome-keyring), Windows Credential Manager.
- XChaCha20-Poly1305 dengan AAD `kurobar-sync-config-v1`.
- Bila keyring tidak tersedia **dan** belum ada config sealed, app membuat
  `sync.key` 0600 sebagai fallback agar pairing pertama tetap bisa.
- Bila config sudah sealed dan keyring gagal, app mengembalikan error; tidak
  membuat kunci baru yang akan membuang space key.
- Test keyring (ignored by default) berhasil di mesin ini:
  `keyring_round_trip` 1 passed, label `os-keyring`.

Catatan: fallback `sync.key` berada di direktori app yang sama, jadi tujuannya
mencegah plaintext dan mempertahankan fungsi, bukan menggantikan keyring.

---

## 4. Android Keystore

Kotlin:

- `KeystoreHelper.kt` membuat/memakai AES-256-GCM key di `AndroidKeyStore`
  dengan alias `kurobar-sync-config-v1`.
- `encrypt` mengembalikan `IV (12 byte) || ciphertext`; `decrypt` memakai
  `GCMParameterSpec`.
- Key tidak pernah diekspor ke Rust.

Rust:

- `src-tauri/src/secure.rs` memanggil `KeystoreHelper` lewat JNI.
- `MainActivity.onCreate` memanggil `SyncNative.installKeystore()` **sebelum**
  `super.onCreate`, sehingga protector siap sebelum Tauri memuat config.
- WorkManager juga memasang protector lewat JNI saat proses baru dimulai.

Hasil di perangkat:

- `sync.json` 0600 berukuran 734–824 byte, diawali `KUROBAR-SYNC-1`.
- Tidak ada `spc_`/`ed25519_secret` di file.
- Config tetap terbaca setelah force-stop, APK update, dan reboot emulator.
- Settings menampilkan **Key storage: Android Keystore**.

---

## 5. Background sync

`SyncWorker.kt` + `SyncScheduler.kt`:

- Periodic work 15 menit dengan constraint network dan exponential backoff.
- One-time work 60 detik setelah app masuk background.
- Worker memanggil `SyncNative.syncOnce(context, dataDir)`; Rust membuka SQLite,
  memuat config (Keystore), dan menjalankan `SyncEngine` yang sama dengan UI.
- `SYNC_LOCK` proses-wide mencegah sync foreground dan worker bertabrakan.
- Report JSON: `status`, `pushed`, `pulled`, `applied`, `updated`.
- Worker sukses untuk `ok`/`unpaired`; retry untuk error/exception.
- Notifikasi low-importance `KuroBar synced` hanya jika `applied > 0`.
- API 33+ memeriksa `POST_NOTIFICATIONS` sebelum `notify`.

Bukti API 30 (app process sudah mati, UI tidak dibuka):

```text
12-13 21:25:22.912 WM-WorkerWrapper: Starting work for app.kurobar.mobile.SyncWorker
12-13 21:25:23.060 KuroBarSync: report={"applied":1,"pulled":1,"pushed":0,"status":"ok","updated":["note"]}
12-13 21:25:23.068 KuroBarSync: notification posted: 1 updates
12-13 21:25:23.070 WM-WorkerWrapper: Worker result SUCCESS
```

`note_items` sebelum: 3 baris; sesudah worker: baris ke-4
`workmanager notify 7b` tanpa membuka UI.

Batasan:

- WorkManager minimum periodic 15 menit; Doze dapat menunda lebih lama.
- Foreground service tidak ditambahkan.
- Reminder yang baru tiba lewat background sync belum dijadwalkan sebagai alarm
  lokal sampai app dibuka (penjadwalan masih di JS).

---

## 6. Android 13+ notification permission

- `POST_NOTIFICATIONS` dideklarasikan di manifest.
- AVD Android 15 (API 35, `google_apis`, 1536 MB) berhasil boot.
- Settings → **Enable notifications** memunculkan dialog sistem
  “Allow kurobar-mobile to send you notifications?”.
- Setelah **Allow**, test notification `id=424242` muncul di
  `dumpsys notification`.
- Pairing dan sync 6 notes di API 35 berhasil; `sync.json` tetap sealed.

API 35 dipakai untuk permission + foreground/Keystore. Background worker
end-to-end diverifikasi di API 30; worker API 35 tidak sempat ditunggu karena
emulator di-restart. WorkManager dan permission-nya sudah aktif di API 35.

---

## 7. Recovery UX

Settings sekarang:

- Kartu **This phone was revoked** saat relay mengembalikan 403 revoked.
  Menjelaskan bahwa kunci baru tidak sampai dan tombol **Reset pairing**.
- Konfirmasi unpair inline (bukan `window.confirm`): data lokal tetap, sync
  berhenti, cursor reset, device identity berputar, butuh link pairing baru.
- Bagian **Recovery** dengan tiga skenario: revoked phone, unpair, lost device.
- Baris **Key storage** dan **Background sync** di kartu Devices & sync.

E2E:

- Host revoke phone → Settings menampilkan
  `relay error 403 Forbidden: device is revoked` + kartu revoked.
- Reset pairing menghapus `sync.json`, memutar device id, lalu pairing baru
  disetujui host dan sync kembali berjalan.

Catatan CSS: WebView AOSP API 30 tidak mendukung `:where()`, sehingga aturan
descendant Svelte 5 tidak berlaku di emulator lama. Elemen recovery memakai
class eksplisit agar tetap benar di WebView lama dan baru.

---

## 8. Verifikasi

```text
kurobar-protocol: 12 tests
kurobar-store:    11 tests
kurobar-client:    9 tests  (config sealing + migration)
kurobar-core:     21 passed, 1 ignored (keyring test)
kurobar-core:     clippy clean, svelte-check 0/0
kurobar-mobile:   svelte-check 0/0, clippy clean, APK built
kurobar-relay:    tidak berubah
```

E2E:

- API 30: pairing, sync 4 notes, revoke, reset pairing, re-pair epoch terbaru.
- Background: worker menarik note tanpa UI dan memposting notifikasi.
- API 35: permission prompt, test notification, pairing, sync 6 notes,
  Keystore.
- Final APK 293 MB terpasang dan membaca config sealed setelah update.

---

## 9. Bukti

- `docs/mobile-sync/evidence/iteration7b-platform-hardening.txt`
- `docs/mobile-sync/evidence/iteration7b-keystore-settings.png`
- `docs/mobile-sync/evidence/iteration7b-unpair-warning.png`
- `docs/mobile-sync/evidence/iteration7b-recovery.png`
- `docs/mobile-sync/evidence/iteration7b-revoked.png`
- `docs/mobile-sync/evidence/iteration7b-android15-permission.png`
- `docs/mobile-sync/evidence/iteration7b-android15-paired.png`

---

## 10. Berikutnya — Iterasi 8

1. APK release signing + `versionCode`/`versionName`.
2. CI: `svelte-check`, Rust tests, APK build, relay image.
3. Crash reporting dan logging produksi tanpa ciphertext/secret.
4. Onboarding pairing (termasuk QR kamera bila perangkat tersedia).
5. Distribusi APK, dokumentasi instalasi, dan TLS relay.
6. Opsional: foreground service untuk sync real-time dan penjadwalan reminder
   dari background worker.
