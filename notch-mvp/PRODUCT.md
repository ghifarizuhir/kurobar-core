# KuroBar — Product Direction (Post-MVP)

Status: hasil diskusi, 2026-12-12. Dokumen acuan, bukan spesifikasi implementasi.
Keputusan yang sudah dikunci ditandai **KEPUTUSAN**. Usulan yang belum dikunci ditandai **USULAN**.

---

## 1. Tesis Produk

**KuroBar adalah daily driver produktivitas dengan agent sebagai antarmuka utama — intent-first, bukan conversational-first.**

User menyatakan intent singkat. Sistem mengeksekusi. Hasil muncul sebagai kartu aksi yang bisa diverifikasi dan dibatalkan. Agent mengerjakan pekerjaannya; GUI tetap ada untuk browse, edit, dan koreksi.

Bukan chatbot di dalam aplikasi CRUD. Bukan pula voice assistant yang mengharuskan percakapan bolak-balik.

---

## 2. Keputusan: Intent-First (Opsi B)

**KEPUTUSAN (2026-12-12):** model interaksi utama adalah **intent-first command surface**.

- User mengetik atau mengucapkan intent pendek: `20m jemur cucian`, `notes kopi`, `hapus note ini`, `volume 40`.
- Perintah umum diproses deterministik dan lokal.
- LLM hanya dipakai ketika intent ambigu.
- Output utama adalah **action card**, bukan transkrip percakapan.
- Voice adalah salah satu cara mengisi intent bar, bukan UI utama.

Contoh alur:

```text
> 20m jemur cucian

┌ Reminder · 19:40 ──────────────┐
│ jemur cucian                   │
│ [Snooze] [Edit] [Done]   Undo  │
└────────────────────────────────┘
```

Bukan:

```text
"Tentu! Aku sudah mengingatkanmu untuk menjemur cucian ya 😊"
```

### Mengapa B, bukan A

| Aspek | A: conversational / voice-first | B: intent-first |
|---|---|---|
| Interaksi | Ngobrol bolak-balik | Beri intent, lihat hasil |
| Latency target | 1–2 detik masih terasa natural | <300ms untuk perintah umum |
| Determinisme | Rendah | Tinggi untuk intent umum |
| Offline | Hampir mati tanpa API | Tetap berguna |
| Discoverability | Rendah | Bisa lewat suggestions dan command hints |
| Verifikasi | Sulit | Kartu + preview + undo |
| Cocok untuk | Capture saat tangan sibuk | Kerja harian di desktop |

Voice tetap penting, tetapi sebagai lapisan di atas B: tekan mic, ucapkan intent, hasilnya tetap kartu yang sama.

---

## 3. Prinsip yang Tidak Boleh Dilanggar

1. **Deterministik dulu.** Aksi umum tidak boleh bergantung pada LLM.
2. **Bisa diprediksi.** User harus tahu apa yang akan terjadi sebelum menekan Enter.
3. **Bisa dibatalkan.** Setiap aksi punya undo. Aksi destruktif punya preview + konfirmasi.
4. **Offline tetap berguna.** Notes, reminders, dan navigasi inti jalan tanpa API key.
5. **Kegagalan diucapkan.** Error, ambiguity, dan offline state harus terlihat — bukan silent failure.
6. **Proactive secukupnya.** Hanya reminder due, quota kritis, dan event yang diminta. Sisanya diam.
7. **GUI mengajari grammar.** Empty state, suggestions, dan hasil aksi menunjukkan apa yang bisa dilakukan agent.

Anti-goals:

- Chat transcript sebagai halaman utama.
- Semua aksi lewat LLM.
- Aksi destruktif tanpa undo.
- Notch yang menyela tanpa alasan.
- Menambah fitur sebelum jalur intent terasa instan dan benar.

---

## 4. Peran Notch dan Hub

### Notch (overlay 560×284, tetap seperti sekarang)

- Ambient: media, volume, battery, Bluetooth, Caps Lock, AI quota.
- Quick capture: voice dan teks singkat untuk notes/reminders.
- Menampilkan hasil aksi terakhir dan undo bila relevan.
- Pintu masuk ke Hub.
- **Tidak** lagi memuat halaman Settings penuh.

### Hub (window utama)

- **Command surface**, bukan tiga tab CRUD.
- Intent bar sebagai titik masuk utama.
- Action cards dan recent items di bawahnya.
- Notes / Reminders / Settings sebagai **views sekunder** untuk browse dan koreksi.
- Action history + undo.
- Settings tetap konvensional; tidak perlu dibuat agentic.

Anatomi awal:

```text
┌──────────────────────────────────────────────┐
│  kurobar                              — ×    │
├──────────────────────────────────────────────┤
│  > 20m jemur cucian                    ⌘K    │
├──────────────────────────────────────────────┤
│  ┌ Reminder · 19:40 ──────────────────────┐  │
│  │ jemur cucian                            │  │
│  │ [Snooze] [Edit] [Done]            Undo  │  │
│  └─────────────────────────────────────────┘  │
│                                              │
│  Recent                                      │
│  · Note "ide landing page"        2m ago     │
│  · Reminder "minum air"           14:30      │
│                                              │
│  Notes   Reminders   Settings                │
└──────────────────────────────────────────────┘
```

---

## 5. Model Aksi

Setiap intent menghasilkan satu `Action` dengan bentuk konseptual:

```ts
interface Action {
  kind: "note.add" | "note.search" | "note.delete" | "reminder.add" | ...;
  args: Record<string, unknown>;
  preview: ActionPreview;   // apa yang akan terjadi
  destructive: boolean;     // butuh konfirmasi
  undoable: boolean;
}
```

Aturan:

- **Preview** ditampilkan sebelum commit untuk aksi yang mengubah data.
- **Destructive** (delete, clear all, overwrite) wajib konfirmasi eksplisit.
- **Undo** tersedia setelah commit; action log menyimpan cukup data untuk membalikkan aksi.
- **Action history** menjadi sumber untuk recent activity dan audit.

---

## 6. Router Intent

**USULAN:** router ditempatkan di Rust agar jalur teks dan voice memakai logika yang sama.

Dua lapis:

1. **Lokal / deterministik**
   - Reminder: parser natural language yang sudah ada (`parse_reminder_input`).
   - Note: add, search, edit, delete berdasarkan pola perintah.
   - Navigasi: buka Notes/Reminders/Settings, buka Hub.
   - System: volume, mute, media action.
2. **LLM (fallback)**
   - Intent ambigu atau multi-aksi.
   - Bahasa campur / paraphrase yang tidak dikenali.
   - Tetap menghasilkan `Action` terstruktur, bukan teks bebas.

Aturan fallback:

- Jika router lokal yakin, jangan panggil LLM.
- Jika LLM gagal atau offline, tampilkan error yang jelas + saran perintah lokal.
- Voice memakai router yang sama setelah STT.

---

## 7. Roadmap Fase

**USULAN** — urutan belum dikunci, tetapi alasan urutannya sudah disepakati.

### Fase 0 — Stabilkan branch

Landing continuum, `ExpandedShell`, `IdlePill`, dan perubahan test masih uncommitted. Selesaikan, jalankan `svelte-check`, build, dan `cargo test`, lalu commit. Jangan membangun Hub di atas base yang bergerak.

**Exit:** working tree bersih; semua gate hijau.

### Fase 1 — Intent core + action model

- Router lokal untuk Notes/Reminders/system.
- `Action` model + preview/confirm/undo.
- Action log.
- Perintah inti jalan tanpa LLM.

**Exit:** top intent umum berhasil >95%; p95 <300ms; offline core berfungsi.

### Fase 2 — Hub shell

- Window Hub, intent bar, action cards, recent activity.
- Views Notes/Reminders/Settings.
- Sinkronisasi dua window lewat event backend.

**Exit:** alur capture → verifikasi → undo selesai tanpa menyentuh notch.

### Fase 3 — Proactive layer

- Reminder due, quota kritis, quiet hours.
- Notch menampilkan hasil aksi terakhir dan undo.

**Exit:** tidak ada notifikasi yang tidak diminta selain kategori di atas.

### Fase 4 — Depth

- Notes: search, tag, pin.
- Reminders: recurring, riwayat selesai, snooze preset.
- Keyboard shortcuts.

### Fase 5 — Voice 2.0

- Wake word, multi-turn, latency turun, fallback STT lokal.
- Voice tetap masuk ke router dan action model yang sama.

### Fase 6 — Ship-ready

- Installer Linux/Windows, auto-update, onboarding first-run.
- Error state, crash log, telemetry opt-in.

**Catatan:** depth diturunkan karena agent mengisi sebagian pekerjaan; namun structured views tetap wajib untuk trust.

---

## 8. Checklist Desain FigCraft

**Final.** Page `06 · Hub` di `notch-mvp.figcraft` adalah satu-satunya source Hub.
Page Holm lama dihapus. ReUI dipakai sebagai sumber anatomi visual; tidak ada
impor React dan tidak ada label “ReUI” di file.

Frame yang ada:

1. `Hub / 01 — Console` — 980×740.
2. `Hub / 02 — Settings` — 980×740.
3. `Hub / 03 — Maximized Console` — 1440×900.
4. `Hub / 04 — Maximized Settings` — 1440×900.
5. `Hub / 05 — Notes` — 980×740.
6. `Hub / 06 — Reminders` — 980×740.

**Keputusan layout:** ReUI Frame-led, sidebar 208px, content 708px pada
ukuran normal. Maximized tetap satu kolom; content melebar ke 1180px,
sidebar tidak berubah. Tidak ada bottom nav.

Maximized menambah dua hal yang harus masuk implementasi: window
`resizable`/`maximizable` dan capability maximize/unmaximize. Tidak ada
layout switch saat maximize.

Belum digambar: intent focus/dropdown, error/offline state, action history,
notch → hub handoff, dan versi maximized untuk Notes/Reminders.

State yang wajib ada di frame:

- empty / populated / loading
- keyboard focus + focus ring
- Classic dan Instrument
- destructive confirm
- undo toast/card
- offline

Batasan visual:

- Pakai variables dan text styles dari `00 · Foundations`.
- Intent bar adalah elemen paling menonjol, bukan sidebar.
- Kartu hasil harus terbaca sebagai hasil aksi, bukan pesan chat.
- Jangan menambah warna atau radius baru di luar token.

---

## 9. Metrik Keberhasilan

- **p95 intent → result:** <300ms untuk intent lokal; <1.5s untuk fallback LLM.
- **Top-10 intent success rate:** >95%.
- **Correction / undo rate:** diukur, bukan ditekan ke nol. Tinggi = intent perlu diperbaiki.
- **Offline core:** add/search note, add/snooze reminder, navigasi.
- **Trust:** tidak ada aksi destruktif tanpa confirm + undo.

---

## 10. Pertanyaan Terbuka

1. Apakah intent bar punya global hotkey di luar Hub, atau hanya aktif saat Hub fokus?
2. Seberapa agresif suggestions saat intent bar kosong?
3. Apakah action history disimpan permanen atau hanya sesi?
4. Apakah voice wake word masuk fase 3 atau tetap fase 5?
5. Apakah Hub perlu mode compact di samping 960×680?

---

## 11. Referensi

- `DESIGN.md` — token, tipografi, sistem visual.
- `ARCHITECTURE.md` — arsitektur teknis MVP.
- `PLAN.md` — checklist MVP.
- `VOICE_PLAN.md` — pipeline voice.
- `notch-mvp.figcraft` — sumber visual.
- `reference/Holm` — referensi shell window, bukan sumber fitur.
