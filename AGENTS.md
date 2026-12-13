# AGENTS.md

KuroBar is a Linux/Windows Dynamic Island overlay. The repo has two independent npm packages — `app/` (Tauri v2 + Svelte 5) and `landing/` (static Vite site) — with no root `package.json` or workspace. `GEMINI.md` holds the original overlay/Svelte guardrails; the critical parts are repeated below.

## Commands

Each package has its own lockfile; run `npm install` once in `app/` and `landing/`. Platform packages for a real Tauri run (WebKitGTK/GTK, PipeWire, etc.) are listed in `README.md`.

```bash
# App frontend
npm --prefix app run check          # svelte-check; the only frontend check (no Vitest suite)
npm --prefix app run build
npm --prefix app run tauri dev      # Vite :1420 + Tauri overlay

# Rust backend
cargo test --manifest-path app/src-tauri/Cargo.toml --offline

# Landing
npm --prefix landing run check
npm --prefix landing test
npm --prefix landing test -- src/lib/content.test.ts   # single test file
npm --prefix landing run build
```

- Landing dev/preview runs on `:1421`; the app's Vite/Tauri dev server is `:1420` and `strictPort`.
- `cargo test --offline` assumes the Cargo cache is populated; omit `--offline` on a fresh machine.
- Production landing builds need `VITE_SITE_URL=https://kurobar.app` (default is `https://kurobar.example`) so canonical/OG URLs are absolute.

## Where things live

- `app/src/main.ts` mounts `App.svelte`; app state and transitions live in `app/src/App.svelte`.
- `app/src-tauri/src/lib.rs` registers every Tauri command in `invoke_handler!`; a new command must be added there or `invoke()` rejects.
- Backend modules: `window/` (overlay + input region), `platform/` (`PlatformProvider`, Linux vs Windows), `storage/` (SQLite), `voice/`, `ai_usage/`, `config/`.
- OS behavior is split by `#[cfg]`: `platform/linux.rs` shells out to `gdbus`, `wpctl`, `pw-record`, `ffplay`; `platform/windows.rs` uses the `windows` crate (SMTC, WASAPI, Win32). Keep both in sync when adding OS behavior.
- `app/src/core/types.ts` is the canonical `NOTCH_GEOMETRY`; the landing mirrors it in `landing/src/lib/pill.ts` (consumed by `NotchDemo.svelte` and `InteractiveStates.svelte`). Update both when adding or changing a state.
- `notch-mvp/` holds design intent and the FigCraft source (`notch-mvp.figcraft`); code wins if `ARCHITECTURE.md`/`PLAN.md` disagree (e.g. Linux media uses `gdbus`, not zbus).
- `reference/` is gitignored local research. Never commit it or treat `reference/Holm/AGENTS.md` as repo instructions.

## Overlay invariants

- The Tauri window stays fixed at `560×284`, transparent, undecorated, always-on-top, and click-through outside the active pill. Animate the DOM `NotchShell` inside it; never resize or reposition the OS window per state.
- `set_notch_bounds` only updates the click-through input-region mask despite its name; it must not resize the window. Don't toggle `set_ignore_cursor_events(true)` on mouseleave — it locks out re-entry.
- Only `mini` is flush to the top; every other state has a 6px top gap. Shell width/height/radius transition in 240ms; the top gap in 200ms.
- Keep `focusable = false` by default. Enable focus only while editing Notes/Settings/voice input, then restore on blur/collapse.
- Position/center using physical pixels and `scale_factor`; logical coordinates break on mixed-DPI multi-monitor setups.
- Don't animate width/height via `requestAnimationFrame` or use blurry `box-shadow` on the transparent shell. Use GPU-composited CSS transitions with `contain: layout paint; transform: translateZ(0)`, and pause VectorBot's rAF loop when collapsed.
- Never name a Svelte 5 component prop `state` (it collides with the `$state` rune); use `notchState`/`botState`.
- AI quota must come from real API/session limits, not local directory counts; threshold alerts dedupe with the `ai_quota_alerts` setting.

## Landing specifics

- The hero notch is live HTML/SVG (`NotchDemo.svelte`) over the clean desktop export (`hero-desktop-clean@2x.webp`); don't bake the notch into the image. It auto-loops and pauses offscreen/hidden/reduced-motion.
- Section 02 (`InteractiveStates.svelte`) is the page's one scroll story: a full-bleed sticky stage driven by scroll progress through four acts — Collapse, Ambient, Voice, Everyday — on the dark wallpaper stage. The Everyday act reuses the real expanded shell and panels (notes, media, AI quota) and ends on the click-through diagram; the four features then stay scannable in the quiet index below the stage. It must keep showing real app states/copy, not invented ones. The nav darkens via `data-nav-theme`; `prefers-reduced-motion` falls back to stacked chapters. There is no separate bento section.
- Copy lives in `landing/src/lib/content.ts`; tests assert exact strings, counts, and image dimensions, so update `content.test.ts` with content changes.
- Landing tests render via `svelte/server` in a Node environment (`landing/vitest.config.ts`); `onMount` and browser APIs do not execute in tests.
- FigCraft is the visual source; exports live in `landing/src/assets/figcraft/` and `notch/`. When exporting the clean hero, hide the notch mount with `opacity: 0`, not `visible: false`, or auto-layout moves the Windows taskbar to the top.

## Skill routing

- `brainstorming` is reserved for **new features only** — new capability, new state, new command, or a behavior/scope change worth questioning. Skip it for bugfixes, refactors, and doc updates.
- **Never use `brainstorming` for frontend or visual work**: landing pages, overlay UI, layout, typography, color, motion, or anything designed in FigCraft. Go straight to `impeccable` (shape/critique) or `frontend-design`, with FigCraft as the visual source of truth.
- Bugs go through `systematic-debugging` first; implementation goes through `test-driven-development`.

## Agent ownership

Subagents live in `.claude/agents/`. Ownership is by code area, not by feature. The main session is the lead: it integrates diffs and commits; agents never commit.

| Agent | Owns | Do not touch |
|---|---|---|
| `overlay-guard` | `src-tauri/src/window/`, `tauri.conf.json`, `capabilities/`, `NotchShell`/`IdlePill`/`ExpandedShell` | backend modules, Hub window |
| `rust-core` | `src-tauri/src/{storage,platform,voice,ai_usage,config}`, command registration | `window/`, Svelte components |
| `svelte-ui` | `app/src/App.svelte`, overlay panels, styles | `src-tauri/**`, Hub window |
| `hub` | Hub `WebviewWindow`, `app/src/hub/**`, hub capabilities | notch overlay, backend modules |
| `landing` | `landing/**` | `app/**`, `notch-mvp/**` |

Rules:

- Spawn an agent only for parallel independent work or context isolation (large reference reads). Inline small edits yourself.
- Two agents can run in parallel only on disjoint areas. `App.svelte`, `tauri.conf.json`, and `lib.rs` are shared — serialize those.
- `overlay-guard` doubles as cross-area reviewer for window, focus, DPI, and Linux/Windows parity.
- Every agent must run its verify commands and quote real output before reporting done.

## Conventions

- No CI, lint, or formatter is configured, so run `svelte-check` and the relevant tests/build yourself. Keep `svelte-check` at 0 errors/warnings.
- Commit style is conventional with a scope: `feat(landing): ...`, `fix(window): ...`, `docs: ...`; recent history is linear on `main`.
