# Iterasi 8 — Release

**Tanggal:** 14 Desember 2026  
**Status:** selesai  
**Ruang lingkup:** signing APK, CI/release workflow, crash reporting lokal,
onboarding, distribusi, dokumentasi rilis.

---

## 1. Hasil

| Item | Status |
|---|---|
| Release signing Gradle (`keystore.properties`/env) | ✅ |
| Script build + `apksigner verify` + SHA-256 | ✅ |
| Versi 1.0.0, versionCode 10000 | ✅ |
| CI mobile + desktop | ✅ |
| Workflow release tag `v*` | ✅ |
| Crash reporting lokal (Rust + Kotlin) | ✅ |
| Diagnostics UI copy/clear | ✅ |
| Onboarding pertama | ✅ |
| Dokumentasi signing/distribusi/TLS | ✅ |
| Play Store/AAB | ❌ opsional, belum |

---

## 2. Signing dan artefak

`build.gradle.kts` membaca:

- `src-tauri/gen/android/keystore.properties` (gitignored), atau
- env `KUROBAR_KEYSTORE`, `KUROBAR_KEYSTORE_PASSWORD`, `KUROBAR_KEY_ALIAS`,
  `KUROBAR_KEY_PASSWORD`.

`scripts/android-release.sh`:

- memvalidasi keystore dan JDK/NDK;
- menulis `keystore.properties` sementara dari env (Gradle daemon tidak selalu
  mewarisi env baru) lalu menghapusnya;
- build `--split-per-abi` untuk `aarch64`/`armv7`;
- menjalankan `apksigner verify` dan menulis `.sha256`;
- menolak APK unsigned.

Artefak final (test keystore lokal, bukan kunci produksi):

```text
app-arm64-release.apk   10.1 MB  versionCode 10000  versionName 1.0.0
app-arm-release.apk      8.0 MB  versionCode 10000  versionName 1.0.0
```

```text
application-label: KuroBar
V2 Signer: CN=KuroBar, O=KuroBar, C=ID
arm64 SHA-256 5bc62f0f23aee9e7f2d0fde1c04c3f8e2697d4040d41c74bf926b984ee104662
arm   SHA-256 5e707c788decb7bd92c7a5f52ac268592280ca895727d3d9aa6a64d1e130f874
```

Release APK x86_64 juga dibuat dan dipasang di emulator API 30 untuk smoke test.

### Bug release yang ditemukan

Build release pertama crash saat start:

```text
java.lang.NoSuchMethodException: androidx.work.impl.WorkDatabase_Impl.<init> []
```

R8 memangkas konstruktor Room yang dipakai WorkManager secara reflektif.
Perbaikan di `proguard-rules.pro`:

- keep `androidx.work.impl.WorkDatabase_Impl`;
- keep subclass `androidx.room.RoomDatabase` dan `androidx.work.Worker`;
- keep `SyncWorker`, `SyncNative`, `KeystoreHelper`, `CrashReporter`;
- keep native method names.

Setelah perbaikan, release APK start, onboarding tampil, Settings/Diagnostics
berjalan, dan WorkManager initialization tidak crash.

---

## 3. CI dan release otomatis

- `kurobar-mobile/.github/workflows/ci.yml`: Node check, Rust test/clippy,
  debug APK `aarch64`.
- `kurobar-mobile/.github/workflows/release.yml`: tag `v*`/manual, signed APK
  `aarch64` + `armv7`, artifact upload, GitHub Release.
- `kurobar-core/.github/workflows/ci.yml`: frontend check, Rust test/clippy,
  desktop build (Linux deps).
- `kurobar-sync` dan `kurobar-relay` sudah punya CI dari iterasi sebelumnya.

Secrets release: `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`,
`ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`.

Catatan: workflow belum dieksekusi di GitHub karena repo `kurobar-mobile` dan
`kurobar-sync` belum punya remote. YAML sudah divalidasi secara lokal.

---

## 4. Crash reporting

- Rust panic hook menulis JSON ke `<app-data>/crashes` (maksimal 20 laporan,
  retensi 30 hari). Isi: message, location, thread, versi, platform.
- Kotlin `CrashReporter` menulis uncaught exception + stack ke direktori yang
  sama, lalu meneruskan ke handler sebelumnya.
- Command `crash_reports` / `crash_clear`.
- Mobile Settings dan Desktop Hub Settings punya bagian Diagnostics:
  jumlah laporan, waktu terakhir, **Copy latest**, **Clear**.
- Copy punya fallback `execCommand` untuk WebView lama.
- Tidak ada upload otomatis; pengguna meninjau sebelum membagikan.

Verifikasi:

- 2 unit test Rust (round-trip/prune + truncate) lulus di core dan mobile.
- Crash file buatan muncul sebagai `1` di Settings, copy menghasilkan
  “Latest crash report copied”, clear mengosongkan direktori.

---

## 5. Onboarding

`Onboarding.svelte` muncul saat pertama kali dan status belum paired:

- penjelasan local-first + relay ciphertext;
- shortcut pairing ke Settings;
- tombol izin notifikasi;
- tombol **Pair with desktop** / **Explore first** / **Skip**;
- localStorage `kurobar.onboarded.v1`.

WebView AOSP API 30 tidak mendukung flex `gap`/`:where()` dengan baik, jadi
layout memakai margin dan class eksplisit.

---

## 6. Verifikasi

```text
kurobar-protocol: 12 tests
kurobar-store:    11 tests
kurobar-client:    9 tests
kurobar-core:     24 passed + 1 ignored (keyring), clippy clean
kurobar-mobile:    3 tests, clippy clean, svelte-check 0/0
kurobar-desktop:  svelte-check 0/0
```

Signed APK:

```text
Verifies
Verified using v2 scheme (APK Signature Scheme v2): true
```

Release smoke test di API 30:

- APK x86_64 release terpasang dan start;
- onboarding tampil;
- Settings + Diagnostics tampil;
- WorkManager initialization tidak crash setelah keep rules.

---

## 7. Bukti

- `docs/mobile-sync/evidence/iteration8-release.txt`
- `docs/mobile-sync/evidence/iteration8-onboarding.png`
- `docs/mobile-sync/evidence/iteration8-diagnostics.png`
- `docs/mobile-sync/release.md`

---

## 8. Batasan dan berikutnya

- Play Store/AAB, Play App Signing, privacy policy, dan data safety form belum.
- CI belum dijalankan di GitHub; repo mobile/sync perlu remote.
- Desktop release (AppImage/deb) belum ditandatangani; CI hanya build.
- Crash reporting masih lokal (tanpa Sentry/endpoint).
- Foreground service dan penjadwalan reminder dari background worker belum.
- Windows Credential Manager masih belum diuji di mesin ini.
