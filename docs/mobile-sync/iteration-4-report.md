# Iteration 4 — Mobile shell + shared sync crates

**Tanggal:** 13 Desember 2026  
**Status:** selesai (shell lokal + notifikasi; pairing/sync mobile → Iterasi 5)  
**Ruang lingkup:** `kurobar-sync` consolidation, mobile UI shell, shared SQLite,
local reminder notifications, APK/runtime verification.

---

## 1. Hasil

| Item | Status |
|---|---|
| Repo `kurobar-sync` (protocol + store) | ✅ |
| Core/relay/mobile memakai crate yang sama | ✅ |
| Mobile backend memakai `kurobar-store` | ✅ |
| Home / Notes / Reminders / Settings shell | ✅ |
| Quick capture (reminder atau note) | ✅ |
| Notes list/editor/search/soft delete | ✅ |
| Reminders snooze/dismiss + grouping | ✅ |
| Local notification scheduling | ✅ |
| Notification setelah app process mati | ✅ |
| APK build + install + render | ✅ |
| Pairing/relay sync di mobile | ❌ Iterasi 5 |
| Live notch / remote media | ❌ Iterasi 6 |

---

## 2. Repo baru: `kurobar-sync`

```text
kurobar-sync/
├── crates/protocol/   # wire types, HLC, crypto
└── crates/store/      # SQLite schema, migrations, CRUD, outbox
```

- `kurobar-relay` sekarang bergantung pada `kurobar-sync/crates/protocol`.
- `kurobar-core` dan `kurobar-mobile` bergantung pada protocol/store via path.
- Salinan protocol di relay dan salinan store/protocol di core dihapus.
- Core tetap standalone secara kode, tetapi build dev membutuhkan sibling
  `kurobar-sync` (path dependency), sesuai keputusan repo split.

Verifikasi shared crate:

```text
cargo test --workspace → 22 passed (4 suites)
cargo clippy --workspace --all-targets -- -D warnings → clean
```

Core setelah konsolidasi:

```text
cargo test --manifest-path src-tauri/Cargo.toml --offline → 19 passed
cargo build --bin kurobar → sukses
npm run check → 0 errors, 0 warnings
```

Relay tetap compile/clippy bersih; iteration-3 desktop e2e dijalankan ulang dan
tetap `PASS: desktop sync engine two-way`.

---

## 3. Mobile shell

Struktur:

```text
src/
├── lib/
│   ├── api.ts
│   ├── types.ts
│   ├── format.ts
│   ├── notifications.ts
│   ├── components/Icon.svelte
│   └── pages/{Home,Notes,Reminders,Settings}Page.svelte
└── routes/
    ├── +layout.svelte      # tokens + shared classes
    ├── +layout.ts          # core-js polyfills + no SSR
    └── +page.svelte        # app shell + bottom nav
src-tauri/src/
├── lib.rs                  # Tauri setup + shared store
└── api.rs                  # notes/reminders commands
```

Backend memakai `kurobar_store` yang sama dengan desktop:

- `init_connection` → `notch.db` di app-data Android.
- `add_note_item_db` / `update_note_item_db` / `delete_note_item_db` (soft delete).
- `add_reminder_db` / `snooze_reminder_db` / `dismiss_reminder_db`.
- `parse_reminder_input` untuk quick capture.
- Outbox dan HLC sudah tersedia, siap dipakai sync di Iterasi 5.

### Notifikasi

- Future active reminders dijadwalkan dengan `Schedule.at(..., allowWhileIdle)`.
- `cancelAll()` + reschedule saat daftar berubah.
- Permission diminta dari Settings; status ditampilkan.
- Test notification +10 detik tersedia.
- Diverifikasi dengan Home + `am kill`: notifikasi `KuroBar test` tetap muncul.

---

## 4. Verifikasi mobile

```text
npm run check  → 0 errors, 0 warnings
npm run build  → sukses
npx tauri android build --debug --apk --target x86_64 --ci → sukses
```

APK debug x86_64 (~265 MB) di-install di emulator API 30, density 320.

Uji runtime:

- Home render: "Today", 0 notes, 0 reminders.
- Quick capture `20m stretch` → reminder `stretch`, "in 20m", 1 scheduled.
- `mobile note` → note tersimpan; Notes list menampilkan 1 note.
- Edit note → `mobile note edited`; persist setelah restart.
- Snooze 10m → `05:18 PM · in 10m`.
- Dismiss → `0 active · 0 scheduled`.
- Test notification → `dumpsys notification` berisi `KuroBar test` setelah
  proses app dibunuh.

Bukti:

- `docs/mobile-sync/evidence/iteration4-home.png`
- `docs/mobile-sync/evidence/iteration4-notification.png`
- `docs/mobile-sync/evidence/iteration4-mobile-interactions.txt`
- `docs/mobile-sync/evidence/iteration4-shared-crate-e2e.log`

---

## 5. Batasan

- Mobile belum pairing/sync; Settings hanya menampilkan status "not paired".
- Belum ada background sync, device list, atau QR pairing.
- Runtime permission Android 13+ belum diuji (emulator API 30); kode sudah
  meminta izin.
- Exact alarm/Doze adalah best-effort; jadwal bisa bergeser di perangkat keras.
- APK debug besar (~265 MB); ukuran release belum diukur.
- Path dependency sibling wajib; pin tag sebelum distribusi standalone.
- Emulator API 30 mati setelah uji karena tekanan memori; screenshot tema
  navigation bar versi terakhir belum diambil.

---

## 6. Berikutnya — Iterasi 5

1. Pindahkan desktop sync client/engine ke `kurobar-sync` sebagai crate
   `client` (agar mobile memakai kode yang sama).
2. Tambah `kurobar-mobile` sync config + outbox pump + apply remote.
3. Pairing mobile: QR scanner (re-add plugin) atau manual code, SAS, approve.
4. Devices page: status, device list, revoke.
5. Notifikasi dari reminder yang tersinkron, reschedule saat remote update.
6. Uji dua arah desktop ↔ phone, offline, restart.
