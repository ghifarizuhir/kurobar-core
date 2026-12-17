# Pomodoro Spoken Completion Alerts — Design

Date: 2026-12-17
Status: Approved (inline execution, option 2)

## Intent and why

When a Pomodoro phase finishes, announce the next phase by voice using the
existing TTS pipeline, so the user notices the transition even when the notch
is collapsed or another tab is open.

## Goals

- On `pomodoro-completed`, speak a short English message describing what
  finished and what comes next (short break, long break, or next focus).
- Work with the overlay collapsed (backend ticker drives audio; no DOM mount
  needed); existing visual `peek` stays unchanged.
- Do not require an OpenRouter key (TTS path only).
- Never interrupt active voice interactions (recording, thinking, speaking) or
  an in-progress reply: skip the announcement while voice is busy.
- Barge-in via starting a new voice interaction cuts off the announcement;
  `voice_stop_barge_in` also cancels it.

## Non-goals

- No new settings toggle in Hub.
- No `kurobar-ui` changes or proactive VectorBot color state (current
  `VoiceStage` has no proactive button branch).
- No task-label narration.

## Constraints

- `kurobar-ui` unchanged.
- `npm run check` 0 errors/warnings; Rust tests pass offline.
- Leave pre-existing `src/hub/DevicesPage.svelte` untouched.

## Design

- `PomodoroCompletion` gets a pure message formatter in `voice/mod.rs`.
- `VoiceRuntime` gains a `busy` atomic flag plus `is_busy()` combining the flag,
  recording path/process, and TTS process.
- `spawn_tts_playback` owns a busy guard for the lifetime of its playback thread
  so busy clears on completion, cancellation, or error.
- `voice::announce_pomodoro_completion` checks `is_busy()`, clears the cancel
  flag, and spawns the normal TTS playback without emitting `voice-state`.
- `spawn_pomodoro_ticker` calls it after emitting `pomodoro-completed`.
- `lib.rs` manages `VoiceRuntime` before spawning the Pomodoro ticker.
