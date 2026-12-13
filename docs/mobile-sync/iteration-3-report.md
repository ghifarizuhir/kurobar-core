# Iteration 3 — Desktop sync runtime + Devices UI

**Tanggal:** 13 Desember 2026  
**Status:** selesai (runtime engine terverifikasi; pairing UI compile-checked)  
**Ruang lingkup:** sync runtime desktop, pairing/join, outbox pump, apply remote,
Devices & Sync page, event refresh.

---

## 1. Hasil

| Item | Status |
|---|---|
| Modul `sync/` di `kurobar-core` | ✅ |
| Config `sync.json` (0600) + device identity | ✅ |
| Relay client terautentikasi | ✅ |
| Host pairing: create space + pairing + QR | ✅ |
| Join pairing: SAS + poll approval + unwrap key | ✅ |
| Outbox pump dari `sync_outbox` | ✅ |
| Apply remote note/reminder/preference + HLC LWW | ✅ |
| Event `sync-status`, `sync-updated`, `sync-paired` | ✅ |
| Hub Devices & Sync page | ✅ |
| Device list + revoke | ✅ |
| Refresh Notes/Reminders/Console saat sync | ✅ |
| Headless dua DB desktop sync | ✅ |
| Desktop WebSocket realtime | ❌ (polling 3 detik) |

---

## 2. Arsitektur desktop

```text
Hub / overlay
   │ invoke/event
   ▼
sync::SyncState + 3s loop
   │
   ├── SyncEngine.flush_outbox() ── POST /ops
   ├── SyncEngine.pull_ops()     ── GET /ops?since=
   └── apply_remote_*()          ── kurobar-store (SQLite)
```

File baru:

```text
src-tauri/src/sync/
├── mod.rs      # state, commands, sync loop, pairing, QR
├── config.rs   # sync.json + view types
├── client.rs   # authenticated relay client
└── engine.rs   # outbox encryption/sign, pull, LWW apply
src-tauri/src/bin/sync-smoke.rs
src/hub/DevicesPage.svelte
src-tauri/crates/kurobar-protocol/   # vendored from kurobar-relay
```

`kurobar-store` sekarang memakai `Hlc` dari `kurobar-protocol`, sehingga tidak
ada dua tipe HLC yang berbeda antara DB dan wire.

---

## 3. Alur

### Host (desktop A)

1. `sync_pair_start` membaca/membuat `sync.json`; jika belum ada, membuat space
   lewat relay dan memakai `device_id` dari SQLite store.
2. Relay mengembalikan pairing token; UI menampilkan QR + URI.
3. Device B join; UI polling `sync_pair_status` menampilkan nama device + SAS.
4. User klik Approve; `sync_pair_approve` membungkus space key dan mengirim ke
   relay.

### Join (desktop B / phone)

1. `sync_join_start(uri)` join dengan token.
2. UI menampilkan SAS; background task poll sampai approved.
3. Wrapped key di-unwrap, `sync.json` disimpan, event `sync-paired`.
4. Sync loop mengambil alih: flush outbox, backfill, apply.

### Runtime

- Setiap 3 detik: `flush_outbox` lalu `pull_ops`.
- Outbox lokal dienkripsi XChaCha20 dan ditandatangani Ed25519 sebelum dikirim.
- Remote op diverifikasi, didekripsi, dibandingkan HLC; hanya versi lebih baru
  yang masuk. Apply remote **tidak** menulis outbox (tidak ada echo).
- Setelah apply, `sync-updated` dikirim; Notes/Reminders/Console reload.

---

## 4. Verifikasi

```text
cargo test --manifest-path src-tauri/Cargo.toml --workspace --offline
→ 41 passed (8 suites)

npm run check
→ 0 errors, 0 warnings

npm run build
→ sukses

cargo build --manifest-path src-tauri/Cargo.toml --bin kurobar
→ sukses

cargo run --bin sync-smoke -- ...
→ PASS: desktop sync engine two-way
```

`sync-smoke` membuat dua database SQLite `kurobar-store`, memakai keys/pairing
yang dibuat lewat relay v1 + CLI, lalu:

- A menambah note → `SyncEngine` A push → B pull → B melihat note.
- B menambah note → B push → A pull → A melihat note.

Log: `docs/mobile-sync/evidence/iteration3-sync-smoke.log`.

Reproduksi penuh (Postgres + relay + CLI pairing + dua DB desktop):

```bash
./scripts/iteration3-desktop-e2e.sh
# PASS: iteration 3 desktop e2e
```

Log: `docs/mobile-sync/evidence/iteration3-desktop-e2e.log`.

UI test: `svelte-check` + build lulus. Pairing/join Tauri commands belum diuji
lewat otomasi UI; engine dan relay flow sudah teruji headless.

---

## 5. Keputusan teknis

1. **Polling 3 detik dulu.** WebSocket relay sudah ada dan diuji CLI, tetapi
   desktop memakai polling agar iterasi ini fokus pada correctness outbox/apply.
2. **`device_id` store = `device_id` relay.** Outbox HLC dari Iterasi 1 tetap
   valid; pairing memakai identitas yang sama.
3. **Remote apply tidak menulis outbox.** Mencegah loop op.
4. **`sync.json` terpisah dari `config.json`.** Secret sync tidak bercampur
   dengan API key/UI settings; permission 0600.
5. **Protocol di-vendor ke core.** Core tetap standalone; sebelum mobile
   memakai protocol, ekstrak ke `kurobar-sync` agar tidak ada dua copy.
6. **QR dibuat di Rust** (`qrcode`), bukan dependency frontend baru.

---

## 6. Batasan

- Desktop belum memakai WebSocket; latency sync sampai ~3 detik.
- Pairing UI belum diuji end-to-end otomatis; baru compile/build.
- Belum ada unpair/reset space.
- Belum ada key rotation/epoch; sama dengan relay v1.
- Protocol copy di core dan relay bisa drift; harus dikonsolidasikan.
- `sync.json` menyimpan private key/space key dalam file 0600 (belum OS keyring).
- Revoke device tidak menutup WebSocket yang sudah terbuka (relay v1).

---

## 7. Berikutnya — Iterasi 4

Sebelum mobile shell, konsolidasikan shared crate:

1. Buat `kurobar-sync` dengan `protocol`, `store`, dan `client`.
2. Pindahkan `kurobar-store` + protocol copy keluar dari core/relay.
3. Pin core/relay/mobile ke crate yang sama.

Lalu Iterasi 4:

1. Tauri v2 Android shell memakai `kurobar-store`.
2. Hub mobile: Console/Notes/Reminders/Devices/Settings.
3. Pairing via QR/manual code.
4. Notifikasi reminder lokal.
5. Belum live notch; itu Iterasi 6.
