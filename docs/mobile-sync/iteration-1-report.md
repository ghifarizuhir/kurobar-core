# Iteration 1 — Local-first data model

**Tanggal:** 13 Desember 2026  
**Status:** selesai  
**Ruang lingkup:** ekstrak storage, schema sync metadata, outbox transaksional,
migrasi data lama, dan dua instance desktop.

---

## 1. Hasil

| Item | Status |
|---|---|
| Crate `kurobar-store` tanpa Tauri | ✅ |
| UUIDv7 untuk notes/reminders | ✅ |
| HLC (wall ms + counter + device) | ✅ |
| Tombstone `deleted_at` untuk notes | ✅ |
| `sync_outbox` ditulis dalam transaksi entity | ✅ |
| Outbox awal untuk data lama (sekali) | ✅ |
| `sync_applied`, `sync_state`, `preferences` | ✅ |
| Migrasi tabel lama + due status | ✅ |
| Data lama tetap terbaca | ✅ |
| Dua instance desktop via `KUROBAR_DATA_DIR` | ✅ |
| Vite port override untuk instance kedua | ✅ |

Semua test lulus; detail di bagian verifikasi.

---

## 2. Struktur baru

```text
src-tauri/
├── Cargo.toml                  # workspace root + package kurobar
├── src/
│   ├── storage/mod.rs          # adapter Tauri: state, commands, scheduler
│   ├── voice/mod.rs            # call site disesuaikan ke &mut Connection
│   └── lib.rs                  # KUROBAR_DATA_DIR
└── crates/
    └── kurobar-store/
        ├── Cargo.toml
        └── src/lib.rs          # schema, migrasi, CRUD, HLC, outbox, parser
```

`kurobar-store` tidak bergantung pada Tauri. Desktop sekarang memakai crate ini;
Android akan memakai crate yang sama saat integrasi mobile.

---

## 3. Schema

### `note_items`

Kolom baru:

- `uuid TEXT NOT NULL UNIQUE`
- `deleted_at INTEGER NULL`
- `hlc_wall INTEGER NOT NULL`
- `hlc_counter INTEGER NOT NULL`
- `hlc_device TEXT NOT NULL`
- `origin_device TEXT NOT NULL`

Delete adalah soft delete. List hanya menampilkan `deleted_at IS NULL`.

### `reminders`

Kolom baru:

- `uuid`, `deleted_at`, `hlc_*`, `origin_device`
- `notified_at INTEGER NULL` — state lokal, **tidak** disinkronkan

`status` disimpan hanya `active` atau `dismissed`. Status `due` adalah turunan:
`active && due_at <= now`. Ini menghilangkan konflik status yang tidak perlu.
Scheduler memakai `notified_at` agar reminder yang sudah ditampilkan tidak
diulang setiap 5 detik.

### Tabel sync

| Tabel | Fungsi |
|---|---|
| `sync_outbox` | Antrean op lokal; payload JSON plaintext lokal, nanti dienkripsi sync client |
| `sync_applied` | Dedupe `op_id` saat apply remote op |
| `sync_state` | `device_id`, `hlc_wall`, `hlc_counter`, flag migrasi |
| `preferences` | Preferensi syncable (bukan secret) |

Setiap penulisan note/reminder/preference menulis entity + outbox dalam satu
transaksi SQLite. Jika transaksi gagal, keduanya batal.

---

## 4. Migrasi

Urutan `init_schema`:

1. Buat tabel lama yang belum ada (`notes`) dan tabel baru.
2. Pastikan `device_id` stabil.
3. Rebuild `note_items` lama → schema baru, isi UUID/HLC/origin.
4. Rebuild `reminders` lama → schema baru; `due` → `active` +
   `notified_at = now`.
5. Migrasi baris legacy `notes` ke `note_items` sekali saja.
6. Naikkan floor HLC ke HLC maksimum data lama.
7. Seed outbox awal untuk semua entity lama, sekali saja.

Rebuild tabel berjalan di dalam transaksi, jadi crash di tengah migrasi tidak
meninggalkan tabel setengah jadi. Flag migrasi mencegah data legacy masuk dua
kali.

---

## 5. Dua instance desktop

```bash
# instance A
KUROBAR_DATA_DIR=/tmp/kurobar-a npm run tauri dev

# instance B
KUROBAR_DATA_DIR=/tmp/kurobar-b KUROBAR_VITE_PORT=1422 \
  npm run tauri dev -- --config '{"build":{"devUrl":"http://localhost:1422"}}'
```

Override `KUROBAR_DATA_DIR` berlaku untuk SQLite, config, voice, dan AI usage.
`KUROBAR_VITE_PORT` mencegah benturan port 1420.

---

## 6. Verifikasi

```text
cargo test --manifest-path src-tauri/Cargo.toml --workspace --offline
→ 26 passed (5 suites)

cargo clippy --manifest-path src-tauri/Cargo.toml -p kurobar-store --all-targets -- -D warnings
→ No issues found

npm run check
→ 0 errors, 0 warnings

npm run build
→ sukses

KUROBAR_VITE_PORT=1422 npm run dev
→ HTTP/1.1 200 OK di localhost:1422
```

Test yang relevan:

- `notes_write_outbox_and_soft_delete`
- `note_mutations_are_rejected_when_missing`
- `reminders_derive_due_without_persisting_due_status`
- `legacy_single_note_migrates_once`
- `migrates_old_note_and_reminder_rows`
- `file_backed_migration_and_reopen_is_idempotent`
- `device_id_is_stable_and_hlc_is_monotonic`
- `preferences_roundtrip_and_enqueue`
- `outbox_sent_and_acked_markers`

Catatan: `cargo clippy` untuk seluruh workspace masih memunculkan warning lama
di modul core (`platform`, `voice`, dll). Itu tidak diperbaiki di iterasi ini;
crate baru `kurobar-store` bersih dengan `-D warnings`.

---

## 7. Keputusan teknis

1. **Satu transaksi untuk entity + outbox.** Tidak ada jalur tulis yang hanya
   menyentuh entity.
2. **Outbox plaintext lokal.** Enkripsi dilakukan sync client sebelum keluar
   device. DB lokal memang plaintext pada fase ini.
3. **Tombstone note.** `DELETE` fisik tidak dipakai agar delete bisa disinkronkan.
4. **`due` turunan.** DB tidak menyimpan `due`; scheduler memakai `notified_at`.
5. **HLC di store.** Untuk sementara HLC ada di `kurobar-store` dan
   `kurobar-protocol`. Saat crate sync bersama dibuat, satukan implementasinya.
6. **Seed outbox sekali.** Data lama langsung siap diunggah saat pairing pertama;
   tidak menunggu user mengedit satu per satu.

---

## 8. Yang belum

- Apply remote op (masih Iterasi 3).
- Enkripsi outbox dan signature.
- Sync client/relay auth.
- Pairing UI.
- Mobile memakai `kurobar-store` (masih spike DB sendiri).
- Snapshot/compaction outbox.

---

## 9. Berikutnya — Iterasi 2

Iterasi 2 adalah relay v1 + CLI:

1. Ganti echo room dengan `spaces`/`devices`/auth Ed25519.
2. Endpoint pairing + wrapped key.
3. `POST /ops` idempotent + `GET /ops?since=`.
4. PostgreSQL + migrasi.
5. CLI client (`init`, `pair`, `note add`, `sync`, `watch`).
6. Dua CLI sync lewat relay staging; offline + restart converge.

Setelah itu Iterasi 3 memasang sync runtime di desktop dan memakai outbox yang
sudah disiapkan di iterasi ini.
