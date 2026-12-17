# Pomodoro Voice Control Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Control the Pomodoro timer with VectorBot voice commands and hear the result via the existing TTS pipeline.

**Architecture:** Add a `pomodoro_control` intent to the audio-agent prompt and `execute_agent_intent`. Pure parser/mapping/status-format helpers feed the existing `PomodoroEngine` through shared helpers in `pomodoro.rs`, so Tauri commands and voice share behavior and events.

**Tech Stack:** Rust / Tauri v2, serde_json, existing OpenRouter audio + edge-tts pipeline.

**Spec:** `docs/superpowers/specs/2026-12-17-pomodoro-voice-control-design.md`

## Global Constraints

- Overlay stays fixed `560×284`; no UI changes in `kurobar-ui`.
- `npm run check` stays at 0 errors/warnings.
- `cargo test --manifest-path src-tauri/Cargo.toml --offline` passes.
- Do not touch the pre-existing modified `src/hub/DevicesPage.svelte`.

## Review Focus

- Model returns a slightly different argument spelling (`45m`, `set_preset 50`,
  `start 45 minutes`) — parser must still resolve the right action.
- Unknown/missing argument — voice must not silently mutate the timer.
- `start <minutes>` while running or in a break — preset resets to ready focus
  then starts focus.
- Status request in Indonesian vs English — reply uses actual snapshot values.
- Config-changing voice actions (`set_preset`, `set_task`) persist and emit
  `pomodoro-config-updated` just like panel actions.

---

### Task 1: Pomodoro voice command parsing

**Files:**
- Modify: `src-tauri/src/voice/mod.rs`
- Test: `src-tauri/src/voice/mod.rs` (`mod tests`)

**Interfaces:**
- Produces: `PomodoroVoiceCommand` enum and `parse_pomodoro_command(&str) -> Option<PomodoroVoiceCommand>`
- Produces: `pomodoro_actions_for_command(PomodoroVoiceCommand) -> Vec<PomodoroAction>`

- [x] **Step 1: Write failing tests** for parser table (`start`, `start 45 minutes`, `resume`, `pause`, `toggle`, `reset`, `skip`, `status`, `set_preset 50`, `set_task Write report`, unknown) and action mapping (`start 45` → `[SetPreset{45}, Start]`, status → empty).
- [x] **Step 2: Run tests to verify failure**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --offline voice::tests`
Expected: compile failure / tests fail because helpers are missing.

- [x] **Step 3: Implement parser and mapping; derive `PartialEq, Eq` on `PomodoroAction`.**
- [x] **Step 4: Run tests to verify pass.**

### Task 2: Wire intent into audio prompt and execution

**Files:**
- Modify: `src-tauri/src/pomodoro.rs`
- Modify: `src-tauri/src/voice/mod.rs`
- Test: `src-tauri/src/voice/mod.rs` (`format_pomodoro_status` tests + payload prompt coverage)

**Interfaces:**
- Consumes: Task 1 helpers.
- Produces: `pomodoro::apply_pomodoro_action(&AppHandle, &PomodoroState, PomodoroAction) -> Result<PomodoroSnapshot, String>`
- Produces: `pomodoro::snapshot_pomodoro(&PomodoroState) -> Result<PomodoroSnapshot, String>`
- Produces: `format_pomodoro_status(&PomodoroSnapshot, bool) -> String`

- [x] **Step 1: Write failing tests** for English/Indonesian status formatting and prompt containing `pomodoro_control`.
- [x] **Step 2: Run tests to verify failure.**
- [x] **Step 3: Implement shared pomodoro helpers, delegate Tauri commands to them, update audio prompt, handle `pomodoro_control` in `execute_agent_intent`.**
- [x] **Step 4: Run full Rust tests and `npm run check`; verify 0 failures/warnings.**
- [x] **Step 5: Commit** only this feature's files (leave `src/hub/DevicesPage.svelte` unstaged).
