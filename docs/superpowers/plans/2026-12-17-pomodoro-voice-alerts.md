# Pomodoro Spoken Completion Alerts Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Speak Pomodoro phase completion announcements through the existing TTS pipeline without clobbering active voice interactions.

**Architecture:** Add a busy flag to `VoiceRuntime` with a guard owned by TTS playback threads; expose `announce_pomodoro_completion` and call it from the Pomodoro ticker alongside `pomodoro-completed`.

**Tech Stack:** Rust / Tauri v2, existing edge-tts/ffplay/spd-say TTS.

**Spec:** `docs/superpowers/specs/2026-12-17-pomodoro-voice-alerts-design.md`

## Global Constraints

- Overlay stays fixed `560×284`; no `kurobar-ui` changes.
- `npm run check` 0 errors/warnings.
- `cargo test --manifest-path src-tauri/Cargo.toml --offline` passes.
- Do not touch pre-existing modified `src/hub/DevicesPage.svelte`.

## Review Focus

- Action starts while recording — announcement must skip.
- Action starts while previous TTS is playing or thinking — announcement must skip.
- Announcement finishes/cancels/errors — busy must return to false.
- Completion occurs with overlay collapsed — audio still plays; existing visual peek still fires.
- Completion without OpenRouter key — announcement still plays via local TTS.

---

### Task 1: Busy tracking + announcement helpers

**Files:**
- Modify: `src-tauri/src/voice/mod.rs`
- Test: `src-tauri/src/voice/mod.rs` (`mod tests`)

**Interfaces:**
- Produces: `VoiceRuntime.busy: Arc<AtomicBool>`, `VoiceRuntime::is_busy(&self) -> bool`
- Produces: `pomodoro_completion_message(&PomodoroCompletion) -> String`
- Produces: `announce_pomodoro_completion(&AppHandle, &PomodoroCompletion) -> bool`
- Produces: `spawn_tts_playback(..., busy: Arc<AtomicBool>, text: String)`

- [x] **Step 1: Write failing tests** for `is_busy()` (true with occupied tts slot or busy flag, false after clearing) and completion messages for all four phase transitions.
- [x] **Step 2: Run tests to verify failure.**
- [x] **Step 3: Implement busy flag, guard, TTS signature update, announcement helpers.**
- [x] **Step 4: Run voice tests to verify pass.**

### Task 2: Wire ticker + startup ordering

**Files:**
- Modify: `src-tauri/src/pomodoro.rs`
- Modify: `src-tauri/src/lib.rs`

**Interfaces:**
- Consumes: `voice::announce_pomodoro_completion(&AppHandle, &PomodoroCompletion) -> bool`

- [x] **Step 1: Call announcement after `pomodoro-completed` emit in `spawn_pomodoro_ticker`.**
- [x] **Step 2: Manage `VoiceRuntime` before spawning the Pomodoro ticker in `lib.rs`.**
- [x] **Step 3: Run full `cargo test --offline` and `npm run check`; verify 0 failures/warnings.**
- [x] **Step 4: Commit** only feature files (leave `src/hub/DevicesPage.svelte` unstaged).
