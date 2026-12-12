# Implementation Checklist: Notch MVP (Tauri v2 + Svelte 5)

Acuan spesifikasi: [DESIGN.md](DESIGN.md) · [ARCHITECTURE.md](ARCHITECTURE.md) · [notch-mvp.figcraft](notch-mvp.figcraft)

Aturan eksekusi:
- Dikerjakan berurutan **Batch 1 -> Batch 6**.
- Setiap selesai 1 batch, wajib melalui **Independent Review Subagent** (cek kesesuaian dengan `DESIGN.md`/`ARCHITECTURE.md`, kualitas kode, dan hasil test/build) sebelum status batch ditandai `APPROVED`.

---

## Batch 1 — Overlay Shell, Design Tokens & Spring Engine
- [x] Scaffold Tauri v2 + Svelte 5 + TypeScript di `/home/ghifari/angernotch/app`
- [x] Sinkronkan `src/styles/tokens.css` dari `DESIGN.md` & copy 17 SVG icons ke `src/assets/icons/`
- [x] Konfigurasi overlay window (`560px` fixed container, transparent, always-on-top, non-focusable, skip_taskbar, top-center)
- [x] Implementasi TS Damped Spring Engine (`src/core/spring.ts`: `Bouncy`, `Snappy`, `Smooth`)
- [x] Implementasi `NotchShell.svelte` (`Mini 96×6`, `Idle 150×30`, `Expanded 520×265`, concave ears `10px`, `140ms` hover dwell, `300ms` exit grace, click-through hit region)
- [x] Verifikasi `npm run build`, `svelte-check`, `cargo check`, & smoke test launch Linux
- **Independent Review:** `APPROVED` (Batch 1 Reviewer)

## Batch 2 — Local Storage & Core Productivity (`Notes` + `Reminders`)
- [x] Setup SQLite (`rusqlite`) di `src-tauri/src/storage/` untuk tabel `notes` dan `reminders`
- [x] Implementasi Focus Guard (enable focus saat klik input, restore non-focusable saat blur/collapse)
- [x] Implementasi `ExpandedHeader.svelte` (clock + 4 tool icons `15×15px`)
- [x] Implementasi `NotesPanel.svelte` (`800ms` debounced autosave + state Empty/Typing/Saved)
- [x] Implementasi `RemindersPanel.svelte` (natural-language parser + `tokio` scheduler + `TaskBanner` `+10 min` / `OK`)
- [x] Verifikasi unit test Rust (`cargo test`) & build frontend
- **Independent Review:** `APPROVED` (Batch 2 Reviewer)

## Batch 3 — OS Bridge (`Media Play`, `Volume`, `Battery`, `Bluetooth`, `Caps Lock`)
- [x] Implementasi `trait PlatformProvider` + modul `linux.rs` (`zbus` MPRIS/UPower/BlueZ, PipeWire/Pulse volume, X11/XKB Caps Lock) & `windows.rs` (`#[cfg(target_os = "windows")]`)
- [x] Implementasi `MediaPlayerCard.svelte` (cover art, 3-line info, `MiniSlider`, 5 transport buttons) + `Compact Media`
- [x] Implementasi `StatusFooter.svelte` (Battery/Bluetooth chips + `BatteryGlyph` + mute + `84px` `MiniSlider`)
- [x] Implementasi `Volume Peek` (`250×34`) & `QuickPeek` (`320×38` untuk Caps Lock, Battery, Bluetooth)
- [x] Verifikasi unit test + integrasi Linux live / build check
- **Independent Review:** `APPROVED` (Batch 3 Reviewer)

## Batch 4 — AI Usage Monitor
- [x] Implementasi `src-tauri/src/ai_usage/` (watcher kuota Claude / Codex / Gemini CLI + threshold detector)
- [x] Implementasi `UsageRing.svelte` (`18px` / `36px`, `#00ff88` / `#f2ff00` / `#ff3f00`, inner spinner arc)
- [x] Implementasi `AiUsagePanel.svelte` (Overview, Detailed, Active Session, Critical Quota, Empty) + `QuickPeek / AI Usage`
- [x] Verifikasi unit test parser kuota + `cargo test` + `svelte-check`
- **Independent Review:** `APPROVED` (Batch 4 Reviewer)

## Batch 5 — `VectorBot` 2.5D & Voice Companion (OpenRouter)
- [x] Implementasi `VectorBot.svelte` (5-layer SVG paralaks: `Head 3D Depth`, `Head Front Bezel`, `Visor`, `Eyes` blink/glance, `Floating Ears` spring lag; 5 state; rAF pause saat collapsed)
- [x] Implementasi `src-tauri/src/voice/` (`cpal` mic capture Click/Hold-to-Talk -> OpenRouter API client + tool calling -> TTS playback + `Stop (Barge-in)`)
- [x] Implementasi panel `Voice Stage` (Idle, Listening, Thinking, Speaking, Proactive)
- [x] Verifikasi unit test voice router/OpenRouter client + build & test keseluruhan
- **Independent Review:** `APPROVED` (Batch 5 Reviewer)

## Batch 6 — Settings, Keyring & Cross-Platform Audit
- [x] Implementasi `SettingsPanel.svelte` (simpan `OPENROUTER_API_KEY` aman di backend config/keyring, toggle tema `Classic` / `Instrument`, autostart)
- [x] Audit performa idle CPU/memory & focus/click-through edge cases
- [x] Verifikasi full test suite (`cargo test`, `svelte-check`, `npm run build`, `cargo build`) & Windows target check
- **Independent Review:** `APPROVED` (Batch 6 Reviewer)
