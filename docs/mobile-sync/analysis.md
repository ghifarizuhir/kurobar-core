# Analisis: KuroBar Mobile + Relay Sync

**Tanggal:** 13 Desember 2026  
**Status:** Analisis pra-desain — Iterasi 0–7b sudah dieksekusi  
**Ruang lingkup:** sinkronisasi Notes/Reminders, mirror status notch, remote control, aplikasi Android, relay  
**Basis kode:** `angernotch` (monorepo arsip; identik dengan `kurobar-core` sebelum split)

> **Iterasi 0–7b selesai.** Relay echo/APK, data model local-first, relay v1,
> sync runtime desktop, shared `kurobar-sync`, mobile shell, pairing + sync dua
> arah, live notch status + remote media/volume, key rotation + revoke cleanup,
> OS keyring/Android Keystore, dan background sync sudah terverifikasi. Bukti
> ada di laporan tiap iterasi; scanner QR kamera dan release masih menunggu
> Iterasi 8.

> **Catatan repo.** Analisis ini ditulis saat kode masih berada di monorepo
> `angernotch` (identik dengan `kurobar-core` sebelum split). Implementasi
> berada di `kurobar-core` dan repo baru; salinan dokumen ini disimpan di
> `kurobar-core/docs/mobile-sync` setelah Iterasi 0.

---

## 1. Ringkasan eksekutif

Yang dibangun bukan sekadar "Hub di Android". Ada tiga produk yang saling terhubung:

1. **Relay** — server Rust yang menyimpan log operasi terenkripsi, mengatur device,
   pairing, presence, dan fan-out real-time.
2. **KuroBar Mobile** — aplikasi Android (APK) berisi Hub versi mobile: Console,
   Notes, Reminders, Settings, plus status notch desktop dan remote control.
3. **Desktop sync** — modul baru di `kurobar-core` yang menghubungkan SQLite lokal
   ke relay, menerima perubahan dari HP, dan mengirim status notch.

Rekomendasi utama:

- **Mobile:** Tauri v2 Android + Svelte 5, bukan Flutter/React Native. Ini
  memaksimalkan reuse Rust (parser reminder, storage, crypto) dan Svelte/token
  visual yang sudah ada.
- **Relay:** Rust `axum` + PostgreSQL, deploy Docker di VPS. Relay bersifat
  **dumb encrypted log**: tidak pernah membaca isi notes/reminders.
- **Sync:** op-log terenkripsi, idempotent, dengan HLC + last-write-wins per entity.
  Bukan CRDT, bukan sekadar "kirim state terakhir".
- **E2E:** aktif sejak awal dengan satu space key; rotasi key dan revocation
  masuk iterasi hardening, bukan retrofit.
- **Notch di Android:** bukan overlay sistem. Bentuknya kartu Live Status di dalam
  app + notification/Live Update. Overlay `SYSTEM_ALERT_WINDOW` ditunda karena
  risiko izin, baterai, dan kebijakan Play Store.
- **Push:** tidak wajib untuk v1. Reminder dijadwalkan lokal di HP; FCM hanya
  ditambahkan jika benar-benar butuh event saat app mati.
- **Urutan:** validasi sync dengan dua instance desktop lebih dulu, baru mobile.
  Ini menghemat waktu debug karena tidak perlu menebak apakah bug ada di relay,
  desktop, atau Android.

Estimasi kasar: **9 iterasi, 16–22 minggu part-time** (atau 9–12 minggu full-time)
sampai v1.0 yang layak dipakai sendiri.

---

## 2. Definisi "sync notch"

Frasa "notch desktop ter-sync ke mobile" bisa berarti empat hal berbeda. Memisahkannya
mencegah scope membengkak.

| Layer | Data | Arah | Sifat | Contoh |
|---|---|---|---|---|
| **1. Data durable** | Notes, reminders, preferensi | dua arah | offline, tahan restart | tambah note di HP → muncul di desktop |
| **2. Presence** | Media, volume, baterai, AI quota, jumlah reminder due | desktop → mobile | ephemeral, TTL | kartu "Now playing" di HP |
| **3. Remote control** | Play/pause, next, volume, snooze, dismiss | mobile → desktop | ephemeral / durable | tekan pause di HP → media desktop pause |
| **4. Surface** | Tampilan notch di HP | desktop → mobile | UI | pill/card, notification, widget |

**Yang dimaksud "Hub versi mobile"** adalah layer 1 + 4 dalam bentuk aplikasi:
Console, Notes, Reminders, Settings, pairing, device management, dan Live Status.
Bukan menyalin window 980×740 ke layar 6 inci.

### 2.1 Tujuan v1

- HP dan desktop bisa dipakai offline; perubahan tetap tersimpan dan tersinkron
  saat online.
- Notes dan reminders dua arah, tidak ada data hilang saat edit bersamaan.
- Reminder berbunyi di HP walaupun app sedang tertutup.
- HP bisa melihat status desktop (media, volume, baterai, AI quota) saat app dibuka.
- HP bisa mengontrol media/volume desktop saat desktop online.
- Relay tidak bisa membaca isi data.
- APK bisa di-install dan dipakai tanpa Play Store.
- Device bisa dicabut (revoke) dan tidak bisa menulis lagi.

### 2.2 Non-goals v1

- Overlay menggantung di atas aplikasi lain (system overlay).
- Mirror semua notifikasi Android ke desktop.
- Voice assistant di HP (cukup text intent).
- iOS.
- Multi-user, family sharing, atau kolaborasi real-time.
- Sinkronisasi API key OpenRouter atau secret apa pun.
- Push notification FCM (ditunda sampai ada kebutuhan nyata).
- Full CRDT untuk edit teks bersamaan.

---

## 3. Audit kondisi saat ini

### 3.1 Yang sudah ada dan bisa dipakai

| Area | Kondisi | Nilai untuk mobile sync |
|---|---|---|
| Desktop shell | Tauri v2 + Svelte 5, Rust backend | Bisa jadi basis mobile Tauri; command pattern sudah jelas |
| Hub | `WebviewWindow` kedua, satu Vite build, `?window=hub` | Informasi & komponen Console/Notes/Reminders/Settings bisa diadaptasi |
| Storage | SQLite `rusqlite`, schema notes/reminders, scheduler 5 detik | Bisa diekstrak jadi crate bersama; parser reminder sudah bagus |
| Reminder parser | Relatif (`20 min`, `5 menit lagi`) dan jam (`14:30`) | Reuse langsung di HP, deterministik, offline |
| Visual | Token warna/tipe, `Icon.svelte`, `hub.css` | Reuse token; layout harus dibuat mobile-first, bukan dipaksa |
| Events | `reminder-due`, `os-snapshot`, `ai-usage-updated`, `os-peek` | Sumber data presence desktop |
| Tauri mobile | `#[cfg_attr(mobile, tauri::mobile_entry_point)]` sudah ada | Titik masuk Android sudah disiapkan, tapi belum ada project Android |

### 3.2 Gap yang harus dibereskan sebelum sync

| Gap | Dampak | Perbaikan |
|---|---|---|
| ID memakai `AUTOINCREMENT` lokal | ID note/reminder berbeda di tiap device | Tambah `uuid` (UUIDv7) sebagai identitas sync |
| Tidak ada tombstone | Delete tidak bisa disinkronkan; item bisa "hidup lagi" | Kolom `deleted_at` + op delete |
| Tidak ada outbox | Perubahan lokal hilang jika offline atau app mati | Tabel `sync_outbox` ditulis dalam transaksi yang sama |
| Timestamp hanya detik | Konflik edit dalam detik yang sama tidak bisa diurutkan | HLC (wall ms + counter + device) |
| `status = 'due'` disimpan | Status turunan ikut disinkronkan → konflik palsu | Simpan `active`/`dismissed`; `due` dihitung lokal |
| Hub fetch hanya saat mount | Perubahan dari HP tidak muncul tanpa reload | Event `sync-updated` + refresh reaktif |
| Config JSON berisi API key | Kalau ikut sync, secret bocor ke HP/relay | Pisahkan config device-local vs preferensi syncable |
| `Arc<Mutex<Connection>>` blocking | Sync task dan command bisa saling menunggu | WAL, `busy_timeout`, transaksi pendek; pertimbangkan pool |
| Hub desktop-only | `WebviewWindowBuilder`, titlebar, drag, sidebar | Entry mobile terpisah + layout bottom-nav |
| Tidak ada Android project | Belum ada APK, signing, notification, QR | Scaffold Tauri Android di iterasi awal |
| Tidak ada CI | Regresi sync sulit dicegah | GitHub Actions untuk core/relay/mobile |

### 3.3 Yang **tidak** boleh ikut disinkronkan

- `openrouter_api_key` dan secret lain.
- `autostart`, posisi window, geometri overlay, state fokus.
- Path file lokal, daftar proses, isi voice recording.
- Posisi playback media secara detail (cukup presence ephemeral).
- Data device-local seperti versi Android, model HP, atau pengaturan baterai.

Prinsipnya: **secret dan state perangkat tidak pernah masuk op-log.**

---

## 4. Opsi arsitektur dan keputusan

### 4.1 Relay: bangun sendiri vs beli

| Opsi | Kelebihan | Kekurangan | Cocok untuk |
|---|---|---|---|
| **Axum + Postgres (rekomendasi)** | Rust, kontrol penuh, E2E mudah, bisa self-host, biaya kecil | Perlu deploy, backup, monitoring | Produk personal/self-hosted |
| Supabase Realtime | Cepat, auth/DB/realtime jadi | Data terlihat server, vendor lock-in, biaya naik | Prototype cepat |
| Cloudflare Durable Objects | WS per space rapi, tanpa server | Rust via WASM, ekosistem terbatas, vendor | Skala besar |
| Matrix/Synapse | E2E dan device sudah matang | Berat, kompleks, overkill untuk notes | Federasi |
| ntfy/UnifiedPush | Push murah | Bukan data sync | Notifikasi saja |

**Rekomendasi:** axum + Postgres. Relay hanya menyimpan ciphertext dan metadata
minimum. Ini menjaga model ancaman tetap sederhana dan memberi ruang untuk
self-host.

### 4.2 Mobile: Tauri vs alternatif

| Opsi | Reuse | Android | Risiko |
|---|---|---|---|
| **Tauri v2 Android (rekomendasi)** | Rust parser/storage/crypto, Svelte, token | WebView, plugin background/push belum matang | Plugin native untuk notification/QR/WorkManager |
| Flutter | UI baru, logic harus ditulis ulang | Sangat matang | Duplikasi parser/storage; dua bahasa |
| React Native | UI baru | Matang | Sama; Svelte tidak terpakai |
| PWA | Paling murah | Tidak bisa APK native, notification terbatas | Tidak memenuhi "APK" |

**Rekomendasi:** Tauri v2 Android. Risiko utamanya bukan UI, tetapi background
execution dan notifikasi; keduanya perlu spike di Iterasi 0.

### 4.3 Model sync

| Model | Kelebihan | Kekurangan | Putusan |
|---|---|---|---|
| Kirim state terakhir | Paling simple | Delete hilang, konflik tidak jelas | Tidak |
| Op-log + LWW/HLC (rekomendasi) | Idempotent, offline, audit, murah | Perlu UUID, tombstone, outbox | **Ya** |
| CRDT (Automerge/Yjs) | Edit bersamaan mulus | Berat, kompleks, overkill untuk notes | Nanti jika perlu |

**Rekomendasi:** op-log dengan **full-state upsert per entity** dan LWW berdasarkan
HLC. Karena setiap op membawa state lengkap, op bersifat komutatif: update yang
datang sebelum create tetap bisa membuat entity; create yang lebih tua diabaikan.
Tidak perlu buffering causal yang rumit.

### 4.4 Notch di Android

| Opsi | Izin | Risiko | Putusan |
|---|---|---|---|
| In-app Live Status card | Tidak ada | Hanya terlihat saat app dibuka | **v1** |
| Ongoing notification / Live Update | `POST_NOTIFICATIONS` | Tidak bisa benar-benar meniru island | **v1.5** |
| Home screen widget | Tidak ada | Perlu Glance/Kotlin, update terbatas | v2 |
| System overlay `SYSTEM_ALERT_WINDOW` | Sensitif | Baterai, UX, kebijakan Play Store | Tidak untuk v1 |

**Rekomendasi:** kartu Live Status di dalam app + notifikasi ongoing untuk media
atau reminder. Jangan janjikan overlay sistem sebelum ada kebutuhan yang jelas.

### 4.5 Keputusan yang direkomendasikan

| ID | Keputusan | Rekomendasi |
|---|---|---|
| D1 | Relay | Rust axum + PostgreSQL, Docker, TLS |
| D2 | Mobile | Tauri v2 Android + Svelte 5 |
| D3 | Sync | Encrypted op-log + HLC + LWW per entity |
| D4 | E2E | Ya, satu space key; epoch/rotasi di hardening |
| D5 | Akun | Pairing-only v1; akun email nanti jika jadi produk publik |
| D6 | Push | Local notification v1; FCM opsional nanti |
| D7 | Notch mobile | In-app card + notification; tanpa overlay |
| D8 | Repo | `kurobar-core`, `kurobar-relay`, `kurobar-mobile`, crate sync bersama |
| D9 | Background | Sync saat buka/resume + WorkManager; foreground service opsional |
| D10 | Distribusi | GitHub Releases/APK dulu; Play Store setelah stabil |

---

## 5. Arsitektur target

```mermaid
flowchart LR
  subgraph Desktop["Desktop · kurobar-core (Tauri v2)"]
    DUI["Notch + Hub"]
    DStore["SQLite + outbox"]
    DSync["Sync runtime"]
  end

  subgraph Mobile["Mobile · kurobar-mobile (Tauri v2 Android)"]
    MUI["Mobile Hub + Live Status"]
    MStore["SQLite + outbox"]
    MSync["Sync runtime"]
  end

  subgraph Relay["Relay · kurobar-relay (axum)"]
    API["HTTP + WebSocket"]
    PRES["Presence hub"]
    KEYS["Device & key registry"]
  end

  PG[("PostgreSQL\nciphertext ops")]

  DUI <--> DStore
  DStore <--> DSync
  DSync <-->|"HTTPS + WSS"| API
  MUI <--> MStore
  MStore <--> MSync
  MSync <-->|"HTTPS + WSS"| API
  API --> PG
  API --> PRES
  API --> KEYS
```

### 5.1 Tanggung jawab

**Desktop (`kurobar-core`)**

- Menulis perubahan lokal + outbox dalam satu transaksi.
- Mengirim op terenkripsi ke relay.
- Menerima op, mendekripsi, menerapkan jika HLC lebih baru.
- Mengirim presence (media, volume, baterai, AI quota) ke relay.
- Menjalankan remote command dari HP (media/volume).
- Menampilkan device list, pairing QR, status sync di Hub.
- Memberi event `sync-updated` ke Hub/overlay.

**Mobile (`kurobar-mobile`)**

- Menyimpan notes/reminders lokal (SQLite) dan outbox.
- Pairing lewat QR/manual code.
- Sinkron saat app dibuka/resume dan periodik.
- Menjadwalkan notifikasi reminder lokal.
- Menampilkan Live Status desktop dan mengirim remote command.
- Tetap berguna sebagai app standalone tanpa desktop.

**Relay (`kurobar-relay`)**

- Registrasi space/device, pairing, approval.
- Menyimpan op ciphertext berurutan per space.
- Fan-out op ke device online.
- Presence ephemeral dan routing command.
- Rate limit, ukuran pesan, auth, revoke.
- **Tidak pernah** melihat plaintext notes/reminders.

### 5.2 Alur tulis (local-first)

1. User mengubah note di HP.
2. Satu transaksi SQLite: update `note_items` + insert `sync_outbox`
   (payload JSON plaintext lokal, UUID, HLC).
3. Sync task mengambil outbox, mengenkripsi, menandatangani, lalu
   `POST /v1/spaces/{space}/ops`.
4. Relay menyimpan ciphertext, memberi `seq`, dan push ke desktop lewat WS.
5. Desktop mendekripsi, memverifikasi signature, membandingkan HLC, menerapkan.
6. Desktop update cursor, emit `sync-updated`; Hub/overlay refresh.

Jika offline di langkah 3, outbox tetap ada. Retry memakai backoff. Tidak ada op
yang dibuang hanya karena jaringan gagal.

### 5.3 Alur pairing

```mermaid
sequenceDiagram
  participant D as Desktop
  participant R as Relay
  participant M as Mobile

  D->>R: POST /v1/spaces (device key)
  D->>R: POST /v1/spaces/{id}/pairings
  D-->>M: QR (relay, space, pairing, token, fingerprint)
  M->>R: POST /v1/pairings/{id}/join (Ed25519 + X25519 pubkeys)
  R-->>D: WS pairing.requested
  D->>D: user compares 6-digit code / fingerprint
  D->>R: POST /v1/pairings/{id}/approve (wrapped space key)
  M->>R: GET /v1/pairings/{id}
  R-->>M: wrapped key
  M->>M: unwrap + simpan
  M->>R: GET /v1/spaces/{id}/ops?since=0
```

Pairing memakai:

- **Token** sekali pakai, TTL 2 menit, disimpan sebagai hash di relay.
- **Ed25519** untuk identitas dan signature request/op.
- **X25519** untuk ECDH pembungkus space key.
- **SAS 6 digit** untuk membandingkan kunci di kedua layar (mencegah relay MITM).
- **Approval desktop**; pairing tidak selesai tanpa persetujuan.

---

## 6. Desain sinkronisasi

### 6.1 Identitas dan versi

- `entity_id`: UUIDv7 (time-ordered, tidak bertabrakan antar device).
- `device_id`: UUIDv7 saat instalasi pertama, bahkan sebelum pairing.
- `op_id`: UUIDv7 per operasi, untuk idempotency.
- `hlc`: `{ wall_ms, counter, device_id }`.
- `deleted_at`: tombstone; entity tidak dihapus fisik selama masa retensi.
- `origin_device`: device yang membuat versi terakhir.

HLC dibandingkan sebagai tuple `(wall_ms, counter, device_id)`. Jika wall sama,
counter menentukan; jika masih sama, device ID menjadi tie-breaker deterministik.
Jangan memakai `created_at` atau `updated_at` untuk merge.

### 6.2 Perubahan schema lokal

| Tabel | Kolom baru | Catatan |
|---|---|---|
| `note_items` | `uuid`, `hlc_wall`, `hlc_counter`, `hlc_device`, `deleted_at`, `origin_device` | `id` integer tetap untuk UI lokal |
| `reminders` | sama | `status` hanya `active`/`dismissed`; `due` dihitung |
| `sync_outbox` | baru | `op_id`, entity, kind, payload JSON, HLC, sent/acked |
| `sync_applied` | baru | dedupe `op_id` yang sudah diterapkan |
| `sync_state` | baru | `space_id`, `device_id`, `cursor`, `epoch`, `last_sync` |
| `sync_devices` | baru | cache device list untuk UI |
| `preferences` | baru | preferensi syncable (`theme`, dll), bukan secret |
| `notes` (legacy) | tidak diubah | hanya untuk migrasi; bukan source of truth |

Semua penulisan entity harus menulis outbox di transaksi yang sama. Ini bagian
paling berisiko dan harus dikerjakan sebelum ada network layer.

### 6.3 Contoh op

Header (dilihat relay, ikut ditandatangani):

```json
{
  "v": 1,
  "op_id": "01JQ8Z6K3M4N5P6Q7R8S9T0V1W",
  "space_id": "spc_01JQ8...",
  "device_id": "dev_01JQ8...",
  "epoch": 1,
  "entity": "note",
  "entity_id": "0192f3a4-...",
  "kind": "upsert",
  "hlc": { "wall_ms": 1765670400123, "counter": 0, "device_id": "dev_01JQ8..." },
  "created_at": 1765670400,
  "nonce": "base64-24-bytes",
  "ciphertext": "base64...",
  "sig": "base64-ed25519..."
}
```

Payload sebelum dienkripsi:

```json
{
  "content": "ide landing page",
  "created_at": 1765670400,
  "updated_at": 1765670400,
  "deleted": false
}
```

Enkripsi: XChaCha20-Poly1305 dengan space key. AAD adalah header kanonik tanpa
`ciphertext` dan `sig`. Signature Ed25519 menutup `SHA-256(header || ciphertext)`.
Relay tidak bisa memalsukan isi, dan device lain bisa memverifikasi asal op.

### 6.4 Aturan merge

| Entity | Aturan | Catatan |
|---|---|---|
| Note | Full-state LWW by HLC | Edit bersamaan: yang HLC lebih besar menang; versi kalah bisa disimpan sebagai konflik opsional |
| Reminder | Full-state LWW by HLC | `snooze` mengubah `due_at` + status; `dismiss` mengubah status |
| Delete | Tombstone LWW | Tombstone tidak boleh kalah oleh update yang lebih tua |
| Preference | Per-key LWW | Hanya key yang di-whitelist |
| Device | Relay-managed | Tidak masuk op-log |
| Presence | Ephemeral, last message wins | TTL 10–30 detik; tidak disimpan |
| Secret | Tidak pernah | API key, token, path lokal |

`status = 'due'` **tidak** disinkronkan. Setiap device menghitung due dari
`due_at <= now && status == active`. Ini menghilangkan konflik status yang tidak
perlu dan membuat notifikasi tetap jalan offline.

### 6.5 Offline, reconnect, dan backfill

- Semua perubahan masuk outbox; UI tetap responsif.
- Sync task flush outbox secara berurutan; jika satu op gagal, retry dengan
  exponential backoff + jitter.
- Setelah connect, client memanggil `GET /ops?since=cursor` untuk menutup gap,
  lalu berlangganan WS. Op yang datang saat backfill didedupe by `op_id`.
- Cursor hanya maju setelah op diterapkan dalam transaksi.
- Jika relay restart, client reconnect dan backfill; tidak ada state di memori
  relay yang diperlukan untuk kebenaran data.
- Jika device lama tidak online, op tetap tersimpan; saat online, backfill penuh.
- V1 menyimpan seluruh log. Snapshot/compaction ditambahkan hanya jika jumlah op
  sudah besar (misalnya > 50.000 per space).

### 6.6 Konflik yang perlu diuji

1. Dua device edit note yang sama saat offline → HLC menang, tidak crash.
2. Snooze di HP dan dismiss di desktop → status akhir konsisten di kedua device.
3. Delete di desktop, edit di HP → tombstone menang jika HLC lebih baru.
4. Op datang out-of-order (update sebelum create) → entity tetap terbentuk.
5. Op duplikat dikirim ulang → relay mengembalikan `seq` yang sama; client dedupe.
6. Clock HP 1 jam ke depan → HLC tetap monoton; beri warning jika drift besar.
7. Device di-revoke saat offline → op ditolak setelah reconnect; UI menjelaskan.

---

## 7. Protokol relay v1

### 7.1 Endpoint HTTP

| Method | Path | Fungsi |
|---|---|---|
| `POST` | `/v1/spaces` | Buat space + device pertama |
| `POST` | `/v1/spaces/{space}/pairings` | Buat pairing token (auth) |
| `POST` | `/v1/pairings/{id}/join` | HP join dengan token + pubkey |
| `GET` | `/v1/pairings/{id}` | Status pairing (poll HP) |
| `POST` | `/v1/pairings/{id}/approve` | Desktop setujui + upload wrapped key |
| `GET` | `/v1/spaces/{space}/keys` | Ambil wrapped key untuk device |
| `POST` | `/v1/spaces/{space}/ops` | Upload batch op (idempotent) |
| `GET` | `/v1/spaces/{space}/ops?since=&limit=` | Backfill |
| `GET` | `/v1/spaces/{space}/devices` | Daftar device |
| `POST` | `/v1/spaces/{space}/devices/{id}/revoke` | Revoke device |
| `GET` | `/health` | Health check |
| `GET` | `/metrics` | Metrics (admin token) |

### 7.2 WebSocket

Satu koneksi per device. Auth sebagai pesan pertama, bukan query string, agar
signature tidak bocor di log proxy.

| Arah | Message | Isi |
|---|---|---|
| C→S | `auth` | device_id, timestamp, nonce, signature |
| S→C | `auth_ok` | server_time, latest_seq |
| S→C | `op` | seq + envelope |
| C→S | `ack` | seq |
| C→S | `presence` | snapshot desktop (rate-limited) |
| S→C | `presence` | snapshot device lain |
| C→S | `command` | target device, command, args |
| S→C | `command` | command dari device lain |
| C→S/S→C | `ping`/`pong` | keepalive |

Upload op lewat HTTP, bukan WS. Ini membuat retry/idempotency lebih sederhana;
WS hanya untuk push, presence, dan command.

### 7.3 Auth

Setiap request ditandatangani Ed25519:

```
X-Kurobar-Device: dev_...
X-Kurobar-Timestamp: 1765670400
X-Kurobar-Nonce: base64...
X-Kurobar-Signature: base64(sig(method + path + sha256(body) + timestamp + nonce))
```

Server:

- Cek timestamp ±300 detik.
- Cek nonce belum pernah dipakai (LRU/DB).
- Cek device tidak revoked.
- Cek signature dengan public key device.
- Rate limit per device dan per IP.

Tidak ada bearer token jangka panjang yang bisa dicuri. Kunci privat tetap di
device.

### 7.4 Batas dan retensi

- Ukuran op maksimum: 64 KiB.
- Batch maksimum: 100 op.
- Rate limit: 10 request/detik/device, 100 op/detik/space.
- Koneksi WS idle timeout: 60 detik; ping setiap 25 detik.
- Retensi op: default selamanya untuk v1; snapshot/compaction nanti.
- Log relay tidak boleh berisi ciphertext penuh atau header sensitif; cukup
  metadata operasional.

### 7.5 Error code

`unauthorized`, `forbidden`, `not_found`, `conflict`, `rate_limited`,
`payload_too_large`, `unsupported_version`, `device_revoked`, `pairing_expired`.

Versi protokol ada di envelope (`v`) dan di `hello`. Relay menolak versi major
yang tidak dikenal; client menampilkan pesan upgrade.

---

## 8. Aplikasi mobile

### 8.1 Peta layar

| Layar | Isi | Catatan |
|---|---|---|
| Onboarding | Pair desktop / pakai standalone | Jangan paksa pairing |
| Home | Live Status desktop, quick intent, reminder berikutnya, recent notes | Kartu notch mini |
| Notes | List, detail, edit, search, offline badge | Reuse parser/command Rust |
| Reminders | List, add, snooze, dismiss, notification status | Due dihitung lokal |
| Settings | Space/device, sync status, notification permission, theme, about | Device revoke |
| Pairing | QR scanner, manual code, waiting approval, error | State machine jelas |

Navigasi: bottom tab (Home, Notes, Reminders, Settings), bukan sidebar 208 px.
Touch target minimal 44 px; tidak ada hover; safe area notch/gesture bar.

### 8.2 Reuse vs tulis baru

**Reuse:**

- Rust: parser reminder, schema/migration, sync client, crypto, command semantics.
- Svelte: token warna/tipe, ikon, komponen kecil yang tidak desktop-specific.
- Informasi & copy: Console/Notes/Reminders/Settings.

**Tulis baru:**

- Layout mobile, bottom nav, safe area.
- Pairing/QR.
- Live Status card.
- Notification scheduling.
- Offline/sync state UI.

Jangan memaksakan `Hub.svelte` (sidebar, titlebar, drag region) ke HP. Lebih cepat
dan lebih aman membuat shell mobile baru yang memakai logic yang sama.

### 8.3 Realita Android

| Masalah | Dampak | Rencana |
|---|---|---|
| Background process dibunuh | Sync real-time mati saat app di background | Sync saat resume + WorkManager; foreground service opsional |
| `POST_NOTIFICATIONS` (Android 13+) | Notifikasi tidak muncul tanpa izin | Minta izin saat onboarding, dengan penjelasan |
| Exact alarm (Android 12+) | Reminder bisa meleset | Gunakan exact alarm jika diizinkan; fallback inexact + warning |
| Doze/battery optimization | Sync tertunda | Jelaskan; minta exemption hanya jika user memilih always-on |
| WebView version | WebView 83 memecahkan `??=` dan `replaceAll` | Build target Chrome 80 + `core-js/stable`; diuji di API 30 |
| Auto backup | DB/keys bisa ikut Google backup | `allowBackup=false` atau backup rules yang mengecualikan DB/key |
| APK signing | Update harus key sama | Simpan keystore di tempat aman; dokumentasikan |
| QR scanner | Kamera/izin/plugin | Sediakan manual code sebagai fallback |

### 8.4 Notifikasi reminder

Rekomendasi v1: **local notification**, bukan push.

- Saat sync menerima reminder baru, HP menjadwalkan notifikasi lokal pada
  `due_at`.
- Saat snooze/dismiss, jadwal diperbarui/dibatalkan.
- Saat boot/timezone berubah, jadwal di-reschedule.
- Tidak butuh FCM, tidak butuh Google Services, tetap jalan offline.
- Jika nanti butuh event saat app benar-benar mati, relay bisa mengirim FCM
  **data message tanpa isi** (“wake up and sync”); isi tetap diambil lewat sync.

Catatan: `tauri-plugin-notification` mendukung schedule di mobile, tetapi
reschedule-on-boot dan action button kemungkinan perlu Kotlin/AlarmManager.
Ini harus di-spike di Iterasi 0/4, bukan diasumsikan.

### 8.5 Build APK

- `tauri android init`, target `aarch64` + `armv7` (dan `x86_64` untuk emulator).
- `minSdk` 26 (Android 8) agar notification channel dan API modern tersedia.
- Signing keystore terpisah dari desktop.
- Output: APK universal + AAB (untuk Play Store nanti).
- Distribusi awal: GitHub Releases + instruksi sideload; Play Store setelah
  stabil dan kebijakan privasi siap.
- Update: manual download dulu; updater in-app/Play later.

---

## 9. Perubahan di desktop

### 9.1 Modul baru

```
src-tauri/src/sync/
  mod.rs        # state, command, event
  client.rs     # HTTP + WS, reconnect, backoff
  crypto.rs     # key, envelope, signature
  outbox.rs     # enqueue, flush, retry
  apply.rs      # merge remote ops ke SQLite
  pairing.rs    # QR payload, approval, SAS
  presence.rs   # publish snapshot, handle remote command
```

Modul ini harus **pure Rust** sebisa mungkin, tanpa `AppHandle`, agar bisa dites
dan dipakai mobile. Bungkus Tauri command di lapisan tipis.

### 9.2 Command dan event baru

| Command | Fungsi |
|---|---|
| `sync_status` | Status koneksi, cursor, device, error |
| `sync_pair_start` | Buat pairing + QR payload |
| `sync_pair_approve` | Setujui device + upload wrapped key |
| `sync_pair_cancel` | Batalkan pairing |
| `sync_now` | Paksa flush + backfill |
| `sync_list_devices` | Daftar device |
| `sync_revoke_device` | Revoke |
| `sync_unpair` | Hapus space dari device |

| Event | Fungsi |
|---|---|
| `sync-status` | connected/offline/syncing/error |
| `sync-updated` | entity type berubah; Hub/overlay refresh |
| `sync-pairing-request` | Ada HP minta pairing |
| `sync-device-changed` | Device list berubah |
| `sync-remote-command` | Command dari HP (opsional; bisa langsung dieksekusi) |

### 9.3 Hub

Tambahkan section **Devices & Sync** di Settings:

- Status relay (connected/offline), last sync.
- Tombol "Pair a phone" → QR + kode 6 digit + countdown.
- Daftar device: nama, platform, last seen, revoke.
- "Sync now", "Unpair".
- Penjelasan bahwa API key tidak pernah dikirim.

Console/Notes/Reminders harus mendengarkan `sync-updated` dan refresh. Saat ini
halaman hanya fetch saat mount, jadi ini perubahan wajib.

### 9.4 Migrasi data lama

1. Tambah kolom baru dengan default.
2. Isi `uuid` untuk semua row lama.
3. Isi HLC dari `updated_at` (wall ms) + counter 0 + device lokal.
4. `status='due'` dimigrasikan menjadi `active`; due dihitung ulang.
5. Saat space pertama dibuat, enqueue upsert untuk semua entity lama agar HP
   menerima data awal.
6. Saat device lain join, tawarkan:
   - **Gunakan data desktop** (HP mulai dari snapshot desktop), atau
   - **Gabungkan data HP** (entity HP masuk dengan UUID baru; tidak menimpa
     desktop).
7. Migrasi harus idempotent dan diuji dengan fixture DB lama.

---

## 10. Keamanan dan privasi

### 10.1 Model ancaman

| Ancaman | Dampak | Mitigasi |
|---|---|---|
| Relay dikompromikan | Isi notes/reminders bocor | E2E; relay hanya ciphertext |
| Relay jahat mengganti key | MITM saat pairing | SAS 6 digit + fingerprint |
| HP hilang | Data lokal dibaca | Sandbox Android; revoke; app lock/biometric nanti |
| QR difoto | Device asing join | Token sekali pakai + TTL + approval desktop |
| Replay op | Duplikasi data | `op_id` unik + dedupe + timestamp/nonce |
| Device revoked | Masih menulis | Relay tolak; rotasi key (epoch) |
| API key bocor | Biaya/kuota | Tidak pernah disync; tetap di desktop |
| Backup Android | DB/key ikut cloud | Exclude dari backup; `allowBackup=false` |
| Spam/DoS | Relay down | Auth, rate limit, ukuran pesan, IP limit |
| Metadata leakage | Relay tahu pola aktivitas | Terima di v1; padding/batching nanti |

### 10.2 Penyimpanan kunci

- Desktop: private key di app data dengan permission 0600; idealnya OS keyring.
- Android: app sandbox; enkripsi key dengan kunci di Android Keystore; jangan
  simpan di plain SharedPreferences.
- Jangan pernah menaruh private key di log, crash report, atau analytics.
- Sediakan **export/recovery** space key (file/QR terenkripsi) di iterasi
  hardening; tanpa itu, kehilangan semua device = data hilang.

### 10.3 Privasi relay

Relay melihat: space ID, device ID, tipe entity, ukuran op, waktu, dan pola
online. Relay tidak melihat: isi note, judul reminder, due date, preferensi.
Dokumentasikan ini di privacy policy jika dipublikasikan.

---

## 11. Deployment dan operasi

### 11.1 Relay

```text
docker-compose:
  caddy      → TLS, reverse proxy, WS
  relay      → axum, port internal
  postgres   → volume persisten
```

- Hosting awal: VPS 2 vCPU / 2 GB (Hetzner/Fly/Railway).
- Domain: `relay.kurobar.app`; staging `relay.staging.kurobar.app`.
- Migrasi DB dijalankan saat startup atau job terpisah.
- Backup `pg_dump` harian + tes restore berkala.
- Metrics: koneksi aktif, op/detik, sync lag, error rate, latency.
- Log terstruktur; jangan log body/ciphertext.
- Health check untuk uptime monitor.
- Biaya kasar: VPS €4–8/bulan + domain; Postgres managed opsional.

### 11.2 Android

- GitHub Actions: setup JDK, Android SDK/NDK, Rust targets, `tauri android build`.
- Simpan keystore di secret GitHub (base64) atau lokal; jangan commit.
- Release artifact: APK + checksum + changelog.
- Play Store kemudian: privacy policy, data safety form, target API terbaru.
- F-Droid/Obtainium opsional; cocok dengan self-hosted relay.

### 11.3 Dev loop

- Relay lokal: `docker compose up` atau `cargo run`.
- Emulator: `10.0.2.2` untuk host; physical device: `adb reverse tcp:8080 tcp:8080`.
- Dua instance desktop: tambahkan env `KUROBAR_DATA_DIR` (dev-only) agar bisa
  dijalankan dengan dua database terpisah.
- CLI client (`kurobar-sync-cli`) untuk tes relay tanpa UI.

---

## 12. Strategi pengujian

| Layer | Yang diuji | Alat |
|---|---|---|
| Protocol | Serialisasi, HLC ordering, crypto roundtrip, signature | `cargo test` |
| Storage | Migrasi, CRUD, outbox transaksional, tombstone | `cargo test` + fixture DB |
| Relay | Auth, pairing, idempotency, fan-out, rate limit | axum test + Postgres |
| Sync | Konvergensi N device, offline, out-of-order, duplicate | Simulator property test |
| Desktop | Dua instance, restart, reconnect, event refresh | Integration test + manual |
| Mobile | Pairing, CRUD offline, notification, background | Emulator + device nyata |
| E2E | Desktop ↔ HP, relay restart, revoke | Checklist manual + script |

Pengujian konvergensi sangat penting: buat simulator yang menghasilkan op acak
di beberapa device, memutus jaringan, lalu reconnect, dan memastikan semua device
memiliki state yang sama. Ini lebih murah daripada menemukan bug sync di HP.

Gerbang verifikasi per iterasi:

- `cargo test --manifest-path ...`
- `npm --prefix app run check`
- `npm --prefix app run build`
- `cargo clippy` (tambahkan di repo baru)
- Android build + install di device
- Manual checklist sync

---

## 13. Roadmap multi-iterasi

Setiap iterasi harus menghasilkan sesuatu yang bisa didemokan dan diverifikasi.
Jangan memulai iterasi berikutnya sebelum exit criteria terpenuhi.

| Iterasi | Fokus | Deliverable | Exit criteria | Estimasi |
|---|---|---|---|---|
| **0** | Fondasi & spike | Project Android hello-world, SQLite, notification, QR scan; relay echo; protocol spec v0 | Kedua spike jalan di device nyata; keputusan D1–D10 dikunci | 1–2 minggu |
| **1** | Local-first data | UUID, HLC, tombstone, outbox, preferences, migrasi, dev data-dir | Semua command lama tetap lulus test; setiap mutasi menghasilkan outbox | 1–2 minggu |
| **2** | Relay v1 + CLI | Auth, space/device, pairing, op log, WS, backfill, Docker; CLI client | Dua CLI sync note/reminder lewat relay staging; offline + restart converge | 2–3 minggu |
| **3** | Desktop sync | Sync runtime, pairing UI, devices page, apply + events, presence stub | Dua desktop sync dua arah; edit offline; restart; konflik terkontrol | 2–3 minggu |
| **4** | Mobile shell | Tauri Android app, bottom nav, Notes/Reminders/Console, local DB, offline | APK terpasang; CRUD offline; reminder lokal berbunyi | 2–3 minggu |
| **5** | Mobile sync + notification | Pairing, outbox/inbox, sync on resume, WorkManager, notifikasi dari reminder tersinkron | HP ↔ desktop <2 dtk online; offline dua sisi; notifikasi tetap jalan | 2 minggu |
| **6** | Live Status + remote | Presence desktop → HP, kartu notch, media/volume control, online/offline state | Status tampil; kontrol media/volume bekerja; desktop offline ditangani | 2–3 minggu |
| **7** | Hardening | Rotasi key/epoch, revoke, key storage, backup exclusion, security test, recovery | Relay DB tanpa plaintext; device revoked ditolak; SAS teruji | 2 minggu |
| **8** | Release | Signing, CI, crash reporting, onboarding, docs, distribusi | APK v1.0 + relay prod + rollback/backup terdokumentasi | 2 minggu |

**Total:** 16–22 minggu part-time; 9–12 minggu full-time. Estimasi ini mengasumsikan
satu orang yang sudah familiar dengan Rust/Svelte; Android native plugin bisa
menambah 1–2 minggu jika banyak masalah.

### 13.1 Iterasi 0 — rincian

Tujuan: membunuh asumsi paling berbahaya sebelum menulis banyak kode.

- [ ] Scaffold Tauri Android; build APK; install di device/emulator.
- [ ] Buka SQLite dari Rust di Android; baca/tulis note.
- [ ] Tampilkan local notification terjadwal; uji setelah app ditutup.
- [ ] Scan QR (plugin atau library); fallback manual code.
- [ ] Relay axum echo: dua client, WS connect, kirim/terima pesan.
- [ ] Tulis `protocol.md` v0: envelope, auth, pairing, error.
- [ ] Tulis threat model singkat dan keputusan D1–D10.
- [ ] Putuskan struktur repo dan dependency crate.

Jika salah satu spike gagal (misalnya notifikasi lokal tidak bisa dijadwalkan
setelah app ditutup), ubah rencana **sekarang**, bukan setelah mobile shell jadi.

### 13.2 Iterasi 1 — rincian

- [ ] Ekstrak storage/parser menjadi crate `kurobar-store` (tanpa Tauri).
- [ ] Migrasi schema: UUID, HLC, tombstone, preferences.
- [ ] `sync_outbox` ditulis dalam transaksi yang sama dengan entity.
- [ ] `sync_applied` + `sync_state`.
- [ ] Backfill UUID untuk data lama; migrasi `due` → `active`.
- [ ] Test migrasi dari DB lama; test outbox untuk setiap command.
- [ ] Dev-only `KUROBAR_DATA_DIR` untuk dua instance.

Exit: desktop masih 100% lokal, tetapi semua data siap disinkronkan.

---

## 14. Risiko dan mitigasi

| Risiko | Probabilitas | Dampak | Mitigasi |
|---|---|---|---|
| Plugin Android (notification/QR/background) tidak matang | Tinggi | Tinggi | Spike Iterasi 0; siapkan Kotlin native |
| Refactor storage merusak overlay | Sedang | Tinggi | Test ketat; migrasi bertahap; feature flag |
| Konflik sync menghilangkan data | Sedang | Tinggi | Op-log + tombstone + convergence test + backup |
| Key hilang = data hilang | Sedang | Tinggi | Recovery/export key; dokumentasi |
| Baterai boros karena WS terus hidup | Sedang | Sedang | Sync on resume, backoff, foreground opsional |
| Relay down saat butuh | Rendah | Sedang | Outbox lokal; retry; status jelas |
| Scope creep (voice, widget, iOS) | Tinggi | Tinggi | Non-goals; phase gate |
| Play Store menolak overlay | Sedang | Sedang | Tidak pakai overlay; sideload dulu |
| Cross-repo dependency menyakitkan | Sedang | Rendah | Crate bersama + tag; atau monorepo baru |
| Clock skew | Rendah | Sedang | HLC + server time; warning drift |
| Metadata bocor | Rendah | Rendah | Terima v1; padding nanti |

---

## 15. Keputusan yang perlu dikunci sebelum Iterasi 0

| # | Pertanyaan | Rekomendasi |
|---|---|---|
| 1 | Scope "sync notch": status saja, atau + remote control? | Status + remote control, bertahap |
| 2 | Relay self-hosted atau layanan publik? | Self-hosted dulu |
| 3 | Akun email atau pairing-only? | Pairing-only |
| 4 | E2E sejak awal? | Ya, satu epoch; rotasi nanti |
| 5 | Push FCM atau local notification? | Local notification |
| 6 | Distribusi APK? | GitHub Releases dulu |
| 7 | iOS kapan? | Tidak di v1; arsitektur tidak mengunci |
| 8 | UI mobile: port Hub atau baru? | Baru, mobile-first, reuse logic/token |
| 9 | Always-on background sync? | Opsional, off by default |
| 10 | Multi-user/family? | Tidak di v1 |
| 11 | Data HP yang sudah ada saat pairing? | Tawarkan merge atau replace |
| 12 | Android minimum? | API 26 (Android 8) |

Jika kamu belum punya jawaban untuk semuanya, minimal kunci 1–5 sebelum menulis
kode sync. Sisanya bisa diputuskan saat iterasi terkait.

---

## 16. Definisi selesai v1

- [ ] Pairing HP ↔ desktop < 60 detik lewat QR/manual code.
- [ ] Notes dan reminders sync dua arah; p95 < 2 detik saat online.
- [ ] Perubahan offline tersimpan dan terkirim otomatis saat online.
- [ ] Tidak ada data hilang pada test konflik/restart/duplikat.
- [ ] Reminder berbunyi di HP meski app tertutup.
- [ ] Live Status desktop tampil di HP (media, volume, baterai, AI quota).
- [ ] Media/volume desktop bisa dikontrol dari HP saat online.
- [ ] Relay hanya menyimpan ciphertext; device revoke bekerja.
- [ ] APK signed, installable, jalan di Android 8+.
- [ ] Hub punya halaman Devices & Sync.
- [ ] Test, check, build, dan manual checklist lulus.
- [ ] Dokumentasi pairing, recovery, dan troubleshooting tersedia.

---

## 17. Rekomendasi struktur repo

Minimal tiga repo + satu crate bersama:

```text
kurobar-core      (existing)  desktop Tauri; sync module + Hub devices UI
kurobar-relay     (new)       axum server + Docker + protocol docs
kurobar-mobile    (new)       Tauri v2 Android app
kurobar-sync      (new)       crate: protocol, store, client (dipakai core/mobile/relay)
```

Alternatif yang lebih sederhana: taruh `protocol` + `client` + `store` sebagai
workspace member di `kurobar-relay`, lalu core/mobile memakai git dependency
dengan tag. Ini mengurangi satu repo, tetapi membuat build desktop/mobile
bergantung pada repo server. Untuk jangka panjang, crate terpisah lebih bersih.

Yang penting: **jangan menduplikasi schema/parser di mobile.** Itu sumber bug
sync yang paling mahal.

---

## 18. Ringkasan keputusan akhir

1. Bangun relay sendiri dengan axum + Postgres, simpan ciphertext saja.
2. Mobile pakai Tauri v2 Android; port Hub secara mobile-first, bukan copy layout.
3. Sync pakai op-log + HLC + LWW + tombstone + outbox.
4. E2E sejak awal; pairing lewat QR + ECDH + approval + SAS.
5. Notifikasi reminder lokal; FCM ditunda.
6. Notch di HP berupa kartu Live Status + notification, bukan overlay.
7. Validasi dengan dua desktop sebelum mobile.
8. Kerjakan dalam 9 iterasi dengan exit criteria; jangan gabung jadi satu.
9. Jangan pernah sync secret atau state device-local.
10. Mulai dari data model, bukan UI.
```
