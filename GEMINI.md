---
description: Guardrails for Tauri v2 transparent desktop overlay (Linux/Windows) and Svelte 5 UI in Notch MVP.
---

# Notch MVP Workspace Rules

## Tauri v2 Transparent Overlay (Linux X11 & Windows)
- **Fixed Window Geometry:** Keep the OS overlay window fixed at `560 × 284px` and position it once at top-center on startup. Never call `set_position` + `set_size` dynamically during expand/collapse (causes 1-frame X11 horizontal teleport/glitch).
- **Click-Through Masking:** On Linux, use `gdk::Window::input_shape_combine_region` around the active pill bounding box so areas beside the collapsed pill pass clicks natively. Do not call `set_ignore_cursor_events(true)` on `mouseleave` (locks out re-entry).
- **WebKitGTK Animation Performance:** Do not animate `width`/`height` via JS `requestAnimationFrame` or use `box-shadow` blur on transparent overlay shells. Use GPU-composited CSS `transition` with `contain: layout paint; transform: translateZ(0)`, and pause/unmount `VectorBot` `rAF` loops when collapsed.
- **Focus Discipline:** Keep the overlay `focusable = false` by default; enable focusability strictly on input focus (`Notes`, `Reminders`, `Settings`, `Voice` ask input) and restore on blur/destroy.

## Skill Routing
- **Brainstorming is for new features only:** new capability, new state, new command, or a scope/behavior change worth questioning. Skip it for bugfixes, refactors, and doc edits.
- **Never brainstorm frontend or visual work:** landing pages, overlay UI, layout, type, color, motion, or anything designed in FigCraft. Go straight to `impeccable` (shape/critique) or `frontend-design`, with FigCraft as the visual source of truth.

## Svelte 5 & AI Quota Hygiene
- Never name a Svelte 5 component prop `state` (conflicts with the `$state` rune); use `notchState` or `botState`.
- Never infer critical quota (`>= 70%`) from local directory counts; use real API limits (e.g. OpenRouter `/api/v1/key`) and deduplicate threshold alerts with a user toggle (`ai_quota_alerts`).
