# Pomodoro Voice Control — Design

Date: 2026-12-17
Status: Approved (inline execution, option 1)

## Intent and why

Let users control the existing Pomodoro timer through VectorBot voice commands
("start a 45 minute focus", "pause", "skip", "how much time is left?") without
opening the Pomodoro panel. The existing voice pipeline already sends audio to
OpenRouter, executes structured intents, and speaks the reply via TTS.

## Goals

- Add a `pomodoro_control` voice intent to the OpenRouter audio agent prompt.
- Parse its `argument` into Pomodoro actions: `start`, `start <minutes>`,
  `resume`, `pause`, `toggle`, `reset`, `skip`, `set_preset <minutes>`,
  `set_task <label>`, and `status`.
- Execute actions through the existing `PomodoroEngine` logic and emit the same
  `pomodoro-updated` / `pomodoro-config-updated` events so the panel stays in
  sync.
- Answer `status` from the real snapshot, respecting the reply language.
- Reuse the existing TTS playback and barge-in behavior.

## Non-goals

- No spoken Pomodoro completion announcements (option 2, later).
- No offline speech recognition.
- No new UI components or layout changes.
- No changes to the text-only `voice_submit_prompt` path.

## Constraints

- Requires the existing OpenRouter API key; audio leaves the machine.
- `kurobar-ui` is unchanged; `voice-state` and `pomodoro-updated` already drive
  `VectorBot` and the Pomodoro panel.
- Keep `svelte-check` at 0 errors/warnings and Rust tests passing.

## Approaches considered

1. **Extend the existing audio intent handler (chosen).** Lowest risk, reuses
   audio parsing, intent execution, TTS reply, and events.
2. **Spoken completion alerts.** Separate proactive TTS feature; deferred.
3. **Both.** Deferred until option 1 lands.

## Design

- `voice/mod.rs` system prompt lists `pomodoro_control` and its argument rules.
- `parse_pomodoro_command(arg)` returns a `PomodoroVoiceCommand`; tolerant of
  whitespace, case, and minute suffixes like `45m`.
- `pomodoro_actions_for_command` maps commands to existing `PomodoroAction`s;
  `start <minutes>` applies `SetPreset` then `Start`.
- `pomodoro.rs` exposes `apply_pomodoro_action` and `snapshot_pomodoro` shared
  by the Tauri commands and the voice handler.
- `execute_agent_intent` handles `pomodoro_control`; `status` uses
  `format_pomodoro_status(snapshot, indonesian)`. Other actions return the
  model's short spoken reply.
