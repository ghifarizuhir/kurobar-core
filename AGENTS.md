# AGENTS.md

KuroBar is a Linux/Windows Dynamic Island overlay. `kurobar-core` owns the Tauri app, Rust backend, Hub, and `App.svelte` state machine. Overlay components, icons, tokens, and frontend helpers live in [`kurobar-ui`](https://github.com/ghifarizuhir/kurobar-ui); the marketing site lives in [`kurobar-landing`](https://github.com/ghifarizuhir/kurobar-landing). `GEMINI.md` holds the original overlay/Svelte guardrails; the critical parts are repeated below.

## Commands

```bash
# Frontend
npm install
npm run check                       # svelte-check; the only frontend check (no Vitest suite)
npm run build
npm run tauri dev                   # Vite :1420 + Tauri overlay

# Rust backend
cargo test --manifest-path src-tauri/Cargo.toml --offline
cargo test --manifest-path ../kurobar-sync/Cargo.toml --workspace --offline
```

- The app's Vite/Tauri dev server is `:1420` and `strictPort`.
- `cargo test --offline` assumes the Cargo cache is populated; omit `--offline` on a fresh machine.

## Where things live

- `src/main.ts` mounts `App.svelte`; app state and transitions live in `src/App.svelte`.
- `src-tauri/src/lib.rs` registers every Tauri command in `invoke_handler!`; a new command must be added there or `invoke()` rejects.
- Backend modules: `window/` (overlay + input region), `platform/` (`PlatformProvider`, Linux vs Windows), `storage/` (Tauri commands over `kurobar-store`), `sync/` (thin Tauri adapter over `kurobar-client`), `voice/`, `ai_usage/`, `config/`.
- Rust crates: `../kurobar-sync/crates/{protocol,store,client}` (wire types/crypto, SQLite schema/outbox, relay client + sync engine + pairing). Core and mobile consume them via path dependencies.
- OS behavior is split by `#[cfg]`: `platform/linux.rs` shells out to `gdbus`, `wpctl`, `pw-record`, `ffplay`; `platform/windows.rs` uses the `windows` crate (SMTC, WASAPI, Win32). Keep both in sync when adding OS behavior.
- `src/App.svelte`, `src/main.ts`, `src/hub/`, and `src/styles/base.css` are the frontend that stays here.
- `src/components/**`, `src/core/{types,tauri,perf,spring}.ts`, `src/assets/icons/**`, and overlay tokens now live in `kurobar-ui`. Change them there, tag a release, then bump the tag in the tarball URL in `package.json` (see README).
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
- `NOTCH_GEOMETRY` is canonical in `kurobar-ui`; the landing mirrors it in `kurobar-landing/src/lib/pill.ts`. Update both when adding or changing a state.

## Skill routing

- `brainstorming` is reserved for **new features only** — new capability, new state, new command, or a behavior/scope change worth questioning. Skip it for bugfixes, refactors, and doc updates.
- **Never use `brainstorming` for frontend or visual work**: landing pages, overlay UI, layout, typography, color, motion, or anything designed in FigCraft. Go straight to `impeccable` (shape/critique) or `frontend-design`, with FigCraft as the visual source of truth.
- Bugs go through `systematic-debugging` first; implementation goes through `test-driven-development`.

## Agent ownership

Subagents live in `.claude/agents/`. Ownership is by code area, not by feature. The main session is the lead: it integrates diffs and commits; agents never commit.

| Agent | Owns | Do not touch |
|---|---|---|
| `overlay-guard` | `src-tauri/src/window/`, `tauri.conf.json`, `capabilities/` | backend modules, Hub window, `kurobar-ui` components |
| `rust-core` | `src-tauri/src/{storage,platform,voice,ai_usage,config}`, command registration | `window/`, Svelte components |
| `svelte-ui` | `src/App.svelte`, app wiring, `src/styles/base.css` | `src-tauri/**`, Hub window, `kurobar-ui` components |
| `hub` | Hub `WebviewWindow`, `src/hub/**`, hub capabilities | notch overlay, backend modules, `kurobar-ui` components |

Rules:

- Overlay shell and panel components live in `kurobar-ui`. A change there is made in that repo and lands here as a tarball tag bump; do not duplicate them under `src/`.
- Spawn an agent only for parallel independent work or context isolation (large reference reads). Inline small edits yourself.
- Two agents can run in parallel only on disjoint areas. `App.svelte`, `tauri.conf.json`, and `lib.rs` are shared — serialize those.
- `overlay-guard` doubles as cross-area reviewer for window, focus, DPI, and Linux/Windows parity.
- Every agent must run its verify commands and quote real output before reporting done.

## Conventions

- No CI, lint, or formatter is configured, so run `svelte-check` and the relevant tests/build yourself. Keep `svelte-check` at 0 errors/warnings.
- Commit style is conventional with a scope: `feat(window): ...`, `fix(hub): ...`, `docs: ...`; recent history is linear on `main`.
