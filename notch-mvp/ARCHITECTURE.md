# System & Software Architecture: Notch MVP

Dokumen ini mendefinisikan arsitektur teknis **Notch MVP** untuk target **Linux & Windows** berdasarkan spesifikasi desain di [DESIGN.md](DESIGN.md) dan prototipe di [notch-mvp.figcraft](notch-mvp.figcraft).

---

## 1. Tech Stack Final

| Layer | Pilihan Teknologi | Alasan |
|---|---|---|
| **Desktop Shell & Backend** | **Tauri v2 (Rust)** | Binary ringan, konsumsi RAM rendah, akses langsung ke OS API (D-Bus/WinRT/WASAPI) dan transparansi overlay. |
| **Frontend UI** | **Svelte 5 + TypeScript + Vite** | Tanpa Virtual DOM overhead, bundle kecil, startup cepat di `WebKitGTK` (Linux) & `WebView2` (Windows), serta reaktivitas *fine-grained* (`$state`, `$derived`) yang ideal untuk slider, timer, dan spring animation. |
| **Animation Engine** | **GPU-Composited CSS + SVG 2.5D (`requestAnimationFrame`)** | Menggunakan kurva pegas teredam (`Bouncy`, `Snappy`, `Smooth`) pada cangkang notch & paralaks 5-layer `VectorBot`; loop otomatis di-*pause* saat collapsed (`~0%` idle CPU). |
| **Local Storage** | **SQLite (`rusqlite`) + AppData Key/Config** | Menyimpan Notes (`800ms` debounced autosave), Reminders, dan preferensi user secara lokal & cepat. |
| **AI & Voice Brain** | **OpenRouter API Key** | Satu API key terpusat di Rust backend untuk Agent Brain (intent routing + tool calling ke Notes/Reminders/OS) serta model multimodal audio / fallback TTS/STT. |

---

## 2. High-Level Architecture

```mermaid
flowchart LR
  subgraph FE["Frontend (Svelte 5 + TS · Fixed 560px Transparent WebView)"]
    Shell["NotchShell + Views (Media, Voice, Notes, Reminders, AI Usage)"]
    Bot["VectorBot 2.5D SVG + TS Spring Engine"]
    Store["Svelte Stores ($state) + Tauri Event Listeners"]
    Shell --> Store
    Bot --> Store
  end

  subgraph CORE["Rust Core (Tauri v2 Backend)"]
    WinMgr["Overlay Window Manager (Click-through Mask & Focus Guard)"]
    Cmd["Tauri Commands & Event Bus"]
    Voice["Voice Pipeline (cpal Mic -> OpenRouter / Audio -> Barge-in)"]
    Data["Local Store (SQLite: Notes, Reminders + Tokio Scheduler)"]
    Usage["AI Usage Watcher (Claude / Codex / Gemini CLI)"]
  end

  subgraph OS["Platform Abstraction Layer (trait PlatformProvider)"]
    Linux["Linux: D-Bus (MPRIS, UPower, BlueZ), PipeWire/Pulse, X11/XKB"]
    Win["Windows: WinRT SMTC, WASAPI, Win32 Power/BT, Keyboard Hook"]
  end

  FE <-->|"invoke() & emit()"| Cmd
  Cmd --> WinMgr
  Cmd --> Voice
  Cmd --> Data
  Cmd --> Usage
  Cmd --> OS
  OS --> Linux
  OS --> Win
```

---

## 3. Detail Subsistem

### A. Overlay Window & Focus Guard (`window/`)
- **Fixed Bounding Frame (`560px`):** Window OS berukuran tetap (`560 × maxExpandedHeight`), transparan, `decorations: false`, `always_on_top: true`, `skip_taskbar: true`. Hanya container `NotchShell` di DOM yang berubah ukuran agar compositor Linux & Windows tidak *flicker*.
- **Dynamic Click-Through:** Area di luar bounding box notch aktif (misal `150×30` saat Idle atau `520×265` saat Expanded) meneruskan klik ke aplikasi di belakangnya (`set_ignore_cursor_events` / X11 & Win32 region mask).
- **Focus Discipline:** Default `focusable = false` agar tidak mencuri fokus ketikan user; fokus hanya diaktifkan saat user klik input `Notes` atau `Reminders`, lalu dilepas kembali saat *blur* atau *collapse*.
- **Hover & Exit Timing:** `140ms` hover dwell untuk membuka notch, `300ms` exit grace sebelum menutup (ditunda saat drag slider, mengetik, atau merekam suara).

### B. Platform Abstraction (`platform/`)
Semua integrasi OS dibungkus dalam `trait PlatformProvider` di Rust agar kode UI & core tetap seragam:

| Fitur MVP | Linux Implementation | Windows Implementation |
|---|---|---|
| **Media Play** | D-Bus `org.mpris.MediaPlayer2.Player` (`zbus`) | `GlobalSystemMediaTransportControlsSessionManager` (`windows-rs`) |
| **Volume & Mute** | PipeWire / PulseAudio (`libpulse-binding` / `wpctl`) | WASAPI `IAudioEndpointVolume` |
| **Battery** | D-Bus `UPower` | Win32 `GetSystemPowerStatus` |
| **Bluetooth** | D-Bus `BlueZ` (`Battery1` interface) | WinRT Bluetooth / PnP Battery |
| **Caps Lock** | X11 XKB state / evdev listener | `GetKeyState(VK_CAPITAL)` + keyboard hook |

### C. Local Data & Scheduler (`storage/` & `ai_usage/`)
- **Notes:** Disimpan di SQLite dengan `800ms` debounced autosave setiap perubahan teks.
- **Reminders:** Input natural-language diparsing menjadi timestamp + judul; `tokio` background timer memantau jadwal jatuh tempo dan mengirim event ke UI untuk menampilkan `TaskBanner` atau `VectorBot` state **`Proactive`**.
- **AI Usage Watcher:** Membaca status/log penggunaan lokal CLI AI (Claude, Codex, Gemini CLI) secara periodik dan meng-emit persentase kuota ke `UsageRing` (`#00ff88` → `#f2ff00` → `#ff3f00`).

### D. AI Companion & Voice Pipeline (`voice/` + OpenRouter)
- **Keamanan API Key:** `OPENROUTER_API_KEY` disimpan hanya di sisi **Rust backend** (env / OS keyring / config terenkripsi), **tidak pernah** diekspos ke frontend WebView.
- **Alur Click / Hold-to-Talk:**
  1. **Listening:** Frontend memicu `start_voice_capture` → Rust merekam audio via `cpal` dan mengirim level amplitudo ke `VectorBot`.
  2. **Thinking:** Saat tombol dilepas (`stop_voice_capture`), audio dikirim ke OpenRouter (via model audio-capable atau STT → OpenRouter Chat Completions dengan tool-calling ke Notes/Reminders/OS).
  3. **Speaking + Barge-in:** Balasan suara diputar (audio output dari OpenRouter audio model / TTS fallback) sambil mengirim *amplitude stream* ke `EqualizerBars` di visor `VectorBot`. Tombol **Stop (Barge-in)** langsung membatalkan `tokio` task & menghentikan playback seketika.

---

## 4. Struktur Folder Project

```text
angernotch/
├── notch-mvp/                     # Design System & Architecture Docs
│   ├── DESIGN.md
│   ├── ARCHITECTURE.md
│   ├── FOUNDATION.md
│   ├── tokens/
│   ├── assets/icons/
│   └── notch-mvp.figcraft
└── app/                           # Tauri v2 + Svelte 5 Application
    ├── src/
    │   ├── core/
    │   │   ├── spring.ts          # Damped spring physics (Bouncy, Snappy, Smooth)
    │   │   └── types.ts
    │   ├── stores/
    │   │   └── notch.svelte.ts    # Svelte 5 $state store + Tauri event bindings
    │   ├── components/
    │   │   ├── NotchShell.svelte
    │   │   ├── VectorBot.svelte   # 2.5D 5-layer SVG mascot + rAF parallax
    │   │   ├── ExpandedHeader.svelte
    │   │   ├── StatusFooter.svelte
    │   │   ├── MediaPlayerCard.svelte
    │   │   ├── NotesPanel.svelte
    │   │   ├── RemindersPanel.svelte
    │   │   ├── AiUsagePanel.svelte
    │   │   └── states/            # Mini, Idle, MediaCompact, VolumePeek, QuickPeek, TaskBanner
    │   ├── styles/
    │   │   └── tokens.css         # CSS variables dari DESIGN.md
    │   └── App.svelte
    └── src-tauri/
        ├── src/
        │   ├── main.rs
        │   ├── commands.rs        # Tauri invoke handlers
        │   ├── window/            # Overlay geometry, click-through, focus guard
        │   ├── platform/          # trait PlatformProvider + linux.rs + windows.rs
        │   ├── storage/           # SQLite (notes, reminders, scheduler)
        │   ├── ai_usage/          # Quota watcher
        │   └── voice/             # cpal audio capture, OpenRouter client, TTS/barge-in
        ├── Cargo.toml
        └── tauri.conf.json
```
