# Release — KuroBar Android

**Status:** Iterasi 8  
**Artefak:** APK release yang ditandatangani + checksum SHA-256  
**Versi saat ini:** 1.0.0

---

## 1. Signing

Kunci release **tidak pernah** disimpan di repo. Buat sekali, simpan di
password manager dan backup offline:

```bash
keytool -genkeypair -v \
  -keystore kurobar-release.jks \
  -alias kurobar \
  -keyalg RSA -keysize 4096 -validity 10000 \
  -dname "CN=KuroBar, O=KuroBar, C=ID"
```

Pilihan konfigurasi:

1. **File lokal** `src-tauri/gen/android/keystore.properties`
   (sudah di-gitignore):

   ```properties
   storeFile=/absolute/path/kurobar-release.jks
   storePassword=…
   keyAlias=kurobar
   keyPassword=…
   ```

2. **Environment**:

   ```bash
   export KUROBAR_KEYSTORE=/path/kurobar-release.jks
   export KUROBAR_KEYSTORE_PASSWORD=…
   export KUROBAR_KEY_ALIAS=kurobar
   export KUROBAR_KEY_PASSWORD=…
   ```

Build signed APK:

```bash
cd kurobar-mobile
ANDROID_HOME=$HOME/Android/Sdk \
NDK_HOME=$HOME/Android/Sdk/ndk/27.0.12077973 \
JAVA_HOME=$HOME/.local/opt/jdk-17 \
KUROBAR_TARGETS="aarch64 armv7" \
KUROBAR_SPLIT_PER_ABI=1 \
./scripts/android-release.sh
```

Output:

```text
src-tauri/gen/android/app/build/outputs/apk/arm64/release/app-arm64-release.apk
src-tauri/gen/android/app/build/outputs/apk/arm/release/app-arm-release.apk
```

Script menjalankan `apksigner verify` dan menulis `.sha256` di samping tiap
APK. Universal APK (semua ABI, lebih besar):

```bash
KUROBAR_UNIVERSAL=1 ./scripts/android-release.sh
```

`versionCode` default dihitung dari versi (`1.0.0` → `10000`). CI memakai
`10000 + run_number` agar selalu naik.

---

## 2. CI dan release otomatis

Repo `kurobar-mobile`:

- `.github/workflows/ci.yml` — frontend check, Rust test/clippy, debug APK
  `aarch64`.
- `.github/workflows/release.yml` — dipicu tag `v*` atau manual; build APK
  `aarch64` + `armv7`, verifikasi signature, upload artifact, publish GitHub
  release.

Secrets yang dibutuhkan di repo mobile:

| Secret | Isi |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | `base64 -w0 kurobar-release.jks` |
| `ANDROID_KEYSTORE_PASSWORD` | password keystore |
| `ANDROID_KEY_ALIAS` | `kurobar` |
| `ANDROID_KEY_PASSWORD` | password key |

Contoh membuat secret base64:

```bash
base64 -w0 kurobar-release.jks
```

Tag rilis:

```bash
git tag v1.0.0
git push origin v1.0.0
```

`kurobar-core` punya CI frontend/Rust + build desktop Linux. Workflow mobile
dan core meng-checkout `ghifarizuhir/kurobar-sync` sebagai sibling karena crate
dipakai via path `../kurobar-sync`.

---

## 3. Checklist sebelum tag

```bash
# shared
cd kurobar-sync && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings

# desktop
cd kurobar-core && npm run check
cargo test --manifest-path src-tauri/Cargo.toml --offline
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --offline -- -D warnings

# relay
cd kurobar-relay && cargo test -p kurobar-relay && cargo clippy --workspace --all-targets -- -D warnings

# mobile
cd kurobar-mobile && npm run check
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings

# signed APK
./scripts/android-release.sh
```

Smoke test di perangkat/emulator:

1. Install APK release.
2. Onboarding muncul; pairing berhasil.
3. Catatan/reminder sync dua arah.
4. Background sync + notifikasi.
5. Revoke → reset pairing → re-pair.
6. Diagnostics kosong; crash report bisa dibaca/dihapus.
7. `apksigner verify` dan checksum cocok.

---

## 4. Relay produksi

Relay berjalan di belakang TLS reverse proxy (Caddy/Nginx). Jangan gunakan
`http://` untuk pairing produksi; Android release mematikan cleartext
(`usesCleartextTraffic=false`).

Contoh Caddy:

```caddy
sync.kurobar.app {
    reverse_proxy 127.0.0.1:8787
}
```

Pairing URL memakai `https://sync.kurobar.app`. Pastikan `/health` dan
WebSocket (jika dipakai) diteruskan.

---

## 5. Distribusi

- GitHub Releases: APK per ABI + `.sha256`, release notes dari tag.
- Sideload: unduh APK sesuai perangkat (`arm64-v8a` untuk mayoritas HP),
  verifikasi checksum, izinkan install dari sumber tidak dikenal.
- Play Store (opsional, belum dikerjakan): butuh AAB, Play App Signing,
  privacy policy, dan data safety form. Untuk self-hosted sync, jelaskan bahwa
  relay tidak menerima plaintext.

Jangan publikasikan keystore, `keystore.properties`, atau password.

---

## 6. Batasan yang diketahui

- APK release masih memakai satu keystore lokal; Play App Signing belum.
- Belum ada crash reporting online; laporan crash bersifat lokal dan opt-in
  untuk disalin pengguna. Tinjau isinya sebelum membagikan ke issue tracker.
- Foreground service real-time belum ada; WorkManager minimum 15 menit.
- Reminder yang tiba lewat background sync baru dijadwalkan saat app dibuka.
- Desktop release (AppImage/deb dan NSIS/MSI) belum ditandatangani; workflow
  `Release` di `kurobar-core` membangun bundle dari tag `v*` (lihat
  `docs/desktop-release.md`).
