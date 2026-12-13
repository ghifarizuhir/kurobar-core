# Iteration 0 — Laporan Spike

**Tanggal:** 13 Desember 2026  
**Status:** selesai dengan satu item ditunda (uji kamera QR di perangkat nyata)  
**Ruang lingkup:** buktikan toolchain Android, SQLite, notifikasi lokal, pairing
manual, dan relay echo sebelum menyentuh data model.

---

## 1. Hasil

| Item | Status | Bukti |
|---|---|---|
| Tauri v2 Android project | ✅ | `kurobar-mobile/src-tauri/gen/android` |
| APK debug build | ✅ | `app-universal-debug.apk` (~260 MB debug) |
| APK install + launch | ✅ | emulator API 30, screenshot UI |
| SQLite dari Rust | ✅ | note `smoke test` tersimpan |
| SQLite persist setelah restart | ✅ | screenshot + `db-inspect.txt` |
| Notifikasi lokal setelah app mati | ✅ | `dumpsys notification` + `cdp-notification.png` |
| Manual pairing code | ✅ | `cdp-manual-code.png` |
| Relay echo dari client kedua | ✅ | `cdp-relay-echo.png` |
| QR kamera di perangkat nyata | ⏸️ | plugin ter-compile + permission ada; emulator tanpa kamera |
| Relay dua client | ✅ | `cargo test` (9 test) |

Semua bukti ada di `docs/mobile-sync/evidence/`.

---

## 2. Repo dan artefak

| Repo | Isi |
|---|---|
| `kurobar-relay` | `crates/protocol` (HLC/envelope), `crates/relay` (axum WS echo), protocol v0, decisions |
| `kurobar-mobile` | Tauri Android spike: SQLite, notifikasi, QR/manual code, relay client |
| `angernotch` | Analisis + laporan ini (monorepo arsip) |

Perintah verifikasi relay:

```text
cargo fmt --all --check
cargo test          → 9 passed (7 suites)
cargo clippy --all-targets -- -D warnings → No issues found
```

Perintah verifikasi mobile:

```text
npm run check       → 0 errors, 0 warnings
npm run build       → sukses
npx tauri android build --debug --apk --target x86_64 → sukses
```

---

## 3. Temuan penting

### 3.1 WebView lama membutuhkan polyfill

Emulator API 30 memakai WebView 83. Build Svelte 5 gagal total dengan:

```text
SyntaxError: Unexpected token '='          (logical assignment `??=`)
TypeError: e.replaceAll is not a function
```

Perbaikan:

- `vite.config.js`: `build.target = ["chrome80", "safari13"]`.
- `src/routes/+layout.ts`: `core-js/stable` + `core-js/web/structured-clone`.

Tanpa ini, APK hanya menampilkan layar putih di WebView lama. Ini relevan untuk
Android 8–11 yang WebView-nya belum diperbarui.

### 3.2 Toolchain Tauri 2.13

- Template Android memakai `compileSdk 37`, `targetSdk 37`, Gradle 9.5.2.
- SDK package yang dibutuhkan: `platforms;android-37.0`, `build-tools;37.0.0`,
  `ndk;27.0.12077973`.
- Gradle default 2 GB heap membunuh daemon di mesin 7.5 GB. Profil aman:
  `-Xmx1024m`, tanpa daemon, 2 worker.
- APK debug x86_64 berukuran ~260 MB. Ukuran release akan jauh lebih kecil;
  ukur di iterasi release.

### 3.3 Notifikasi

- Plugin notifikasi resmi punya receiver `BOOT_COMPLETED`; jadwal bisa dipulihkan
  setelah reboot.
- **Jangan uji dengan `adb shell am force-stop`.** Android membatalkan alarm app
  yang di-force-stop. Uji yang benar: tekan Home, lalu `adb shell am kill`.
- Dengan `am kill`, notifikasi tetap muncul setelah proses mati. Ini bukti alur
  reminder lokal bisa diandalkan tanpa FCM.

### 3.4 Otomasi UI Android

`uiautomator` tidak mengekspos teks WebView (hanya node kosong). Solusi yang
dipakai: Chrome DevTools Protocol lewat `adb forward` ke
`webview_devtools_remote_<pid>`. Script `kurobar-mobile/scripts/cdp.mjs` sudah
bisa `eval`, `click`, `fill`, dan `wait`.

### 3.5 Emulator

- API 35 (720×1280, 1.28 GB) sempat crash/hang di mesin ini.
- API 30 (720×1280, 1 GB) stabil dan cukup untuk seluruh uji.
- Layar putih/black selama 20–30 detik pertama adalah normal di emulator ini.
- Untuk uji kamera QR, perlu perangkat nyata atau emulator dengan virtual scene
  yang memuat gambar QR.

---

## 4. Yang belum dikerjakan (sengaja)

- Sync note/reminder nyata (baru echo relay).
- E2E crypto dan pairing ECDH.
- Background sync/WorkManager.
- Layout Hub mobile sesungguhnya (Console/Notes/Reminders/Settings).
- Release signing, Play Store, update path.
- QR scan dari kamera nyata.

---

## 5. Rekomendasi untuk Iterasi 1

Iterasi 1 tetap **local-first, tanpa network**:

1. Ekstrak `storage` menjadi crate `kurobar-store` (tanpa Tauri).
2. Tambah `uuid`, `hlc`, `deleted_at`, `origin_device` ke notes/reminders.
3. Tambah `sync_outbox`, `sync_applied`, `sync_state`, `preferences`.
4. Tulis outbox dalam transaksi yang sama dengan entity.
5. Migrasi data lama + test fixture DB.
6. Tambah dev override `KUROBAR_DATA_DIR` untuk dua instance desktop.

Exit criteria: semua command lama tetap lulus test, setiap mutasi menghasilkan
outbox, dan migrasi idempotent.

---

## 6. Catatan keamanan

- `allowBackup="false"` sudah diset di AndroidManifest spike.
- Cleartext hanya aktif di build debug (template Tauri).
- Database spike masih plaintext; jangan dipakai untuk data nyata sebelum
  enkripsi/keystore masuk.
- API key OpenRouter tidak pernah dikirim ke mobile/relay.

---

## 7. Perintah reproduksi singkat

```bash
# relay
cd kurobar-relay
cargo test
cargo run -p kurobar-relay

# mobile build
cd kurobar-mobile
npm install
npx tauri android init --ci
npx tauri android build --debug --apk --target x86_64 --ci

# device/emulator
adb install -r src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk
adb shell am start -n app.kurobar.mobile/.MainActivity
adb reverse tcp:8787 tcp:8787

# smoke test (after emulator boot + relay running)
./scripts/iteration0-smoke-cdp.sh
```
