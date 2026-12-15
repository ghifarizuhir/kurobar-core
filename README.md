<p align="center">
  <img src="assets/kurobar-banner.svg" alt="KuroBar Banner" width="100%" />
</p>

# kurobar-core

Lightweight Dynamic Island-style desktop overlay for **Linux** and **Windows**, built with **Tauri v2 (Rust)** and **Svelte 5 (TypeScript)**.

This repository is the application core. The marketing site lives in [kurobar-landing](https://github.com/ghifarizuhir/kurobar-landing), and the shared overlay components live in [kurobar-ui](https://github.com/ghifarizuhir/kurobar-ui).

## Features

- **Weightless Desktop Overlay:** Fixed `560×284px` top-center transparent window with native click-through region masking (`gdk::Window::input_shape_combine_region` on Linux, `SetWindowRgn` on Windows) and strict focus discipline (`focusable = false` by default).
- **2.5D Voice AI Companion (`VectorBot`):** 5 semantic states (`idle`, `listening`, `thinking`, `speaking`, `proactive`) powered by **OpenRouter** audio/chat (`google/gemini-2.5-flash-lite` + `openai/gpt-4o-mini`) and **Edge-TTS** neural voice replies with barge-in support.
- **Voice-First Notes & Reminders:** SQLite-backed structured note cards (`Dictate`, 1-click copy, inline typo edit) and full-height active reminder board (`Ask Agent`, due badges, 1-click done).
- **Media Control & Cover-Art Wash:** MPRIS2 (`gdbus` on Linux) and WinRT SMTC (on Windows) with adaptive cover-art backdrop wash when expanded on the Media tab.
- **AI Usage Monitor:** Real-time OpenRouter `/api/v1/key` usage and local CLI session quotas (`Claude`, `Codex`, `Gemini`) with configurable threshold alerts.
- **Live OS Peeks:** Instant transient pills for Volume/Mute, Caps Lock, Battery charging/low, and Bluetooth devices, plus collapsible **Mini Mode** (`96×6px`) with global cursor eye-tracking on the Idle mascot.
- **Region Screenshot & Shelf:** `Ctrl+Alt+S` freezes the screen for a region selection, then previews it in the notch for Save to shelf or Discard. Drag files onto the idle or media notch to hold them in a temporary local shelf (20 items / 1 GB). Each shelf row can **Save a copy…** through a native dialog (the item stays in the shelf), alongside remove and clear.
- **Devices & Sync:** Encrypted notes/reminders sync through a self-hosted relay, with QR pairing, SAS approval, device revoke, and a local outbox that survives offline periods.

## Project Structure

- `src/`: Svelte 5 frontend (`App.svelte` state machine, Hub, styles)
- `src-tauri/`: Rust backend and Tauri configuration
- `notch-mvp/`: Design system (`DESIGN.md`), architecture (`ARCHITECTURE.md`), and FigCraft source (`notch-mvp.figcraft`)
- `kurobar-ui`: Shared overlay components, icons, tokens, and frontend helpers (pinned GitHub tag tarball)

## Prerequisites

### Common
- **Node.js** 18+ and **npm**
- **Rust** toolchain (`cargo`, `rustc`)
- **OpenRouter API Key** (configured inside the Notch **Settings** tab for cloud voice & AI quota tracking)
- *(Optional for neural TTS)* Python `edge-tts` (`pip install edge-tts`)

### Linux
- WebKitGTK & GTK3 dev libraries (for Tauri v2)
- `pw-record` (PipeWire) or `arecord` (ALSA) for mic capture
- `ffplay` (or `spd-say` fallback) for TTS playback
- `wpctl` / `gdbus` / `bluetoothctl` for OS volume, media, and Bluetooth telemetry

### Windows
- WebView2 Runtime & MSVC build tools (for Tauri v2)
- Native Win32/WinRT integration (`SetWindowRgn`, WASAPI, SMTC, `GetSystemPowerStatus`, `winmm` MCI mic capture)

## Development

```bash
npm install
npm run tauri dev
```

### Shortcuts

- `Ctrl+Alt+Space`: open or close the notch overlay.
- `Ctrl+Alt+S`: start a region screenshot and show the preview in the notch.

Capture targets the usable monitor work area using physical-pixel backends on Linux X11 (XCB) and Windows (GDI), and the selection overlay keeps pointer capture when a drag crosses the work-area edge. A global shortcut that is already in use shows a short startup notice. Windows and multi-monitor/DPI live verification is still required on that hardware; treat them as known gaps until tested.

### Two desktop instances

Use separate SQLite databases and Vite ports when testing sync or migrations:

```bash
# instance A (default port 1420)
KUROBAR_DATA_DIR=/tmp/kurobar-a npm run tauri dev

# instance B (port 1422)
KUROBAR_DATA_DIR=/tmp/kurobar-b KUROBAR_VITE_PORT=1422 \
  npm run tauri dev -- --config '{"build":{"devUrl":"http://localhost:1422"}}'
```

On PowerShell, set `$env:KUROBAR_DATA_DIR` and `$env:KUROBAR_VITE_PORT` before the command.
The data-dir override applies to SQLite, config, voice, and AI-usage files.

### Checks & Tests

```bash
# Frontend type-check & production bundle
npm run check && npm run build

# Rust backend unit tests
cargo test --manifest-path src-tauri/Cargo.toml --offline
cargo test --manifest-path ../kurobar-sync/Cargo.toml --workspace --offline
```

### Devices & Sync

The desktop sync loop polls the relay every 3 seconds, flushes the local
`sync_outbox`, and applies remote ops by HLC. Pairing is available in
**Hub → Devices & Sync**.

Start the relay first (see `kurobar-relay/README.md`), then open the Hub and
create a space or join with a pairing URI. The default dev relay is
`http://127.0.0.1:8787`.

Sync stores keys in a `sync.json` sealed with a random key in the OS keyring
(Secret Service on Linux, Credential Manager on Windows), written 0600 with an
atomic replace. If the keyring is unavailable on a fresh install, a 0600
`sync.key` device file is used instead; an existing sealed config is never
re-keyed silently. Use `KUROBAR_DATA_DIR` to isolate instances.

Sync uses the shared `../kurobar-sync` crates: `kurobar-protocol` for wire types
and crypto, `kurobar-store` for SQLite/outbox, and `kurobar-client` for the
relay client, sync engine, pairing, and encrypted presence. `src-tauri/src/sync`
is a thin Tauri adapter; the same client runs in the Android app.

While paired, the desktop publishes an encrypted notch snapshot (now playing +
volume) every 2 seconds and applies media/volume commands from paired phones.
The phone shows it in **Live from Desktop** on Home.

Revoking a device rotates the space key to a new epoch, wraps it for every
remaining active device, and deletes the revoked device's keys/status/commands.
The shared client keeps older epoch keys to decrypt history.

Panics are written to `<app-data>/crashes` with the message, location, app
version, and platform only. Hub → Settings → Diagnostics can copy or clear the
reports; nothing is uploaded automatically. Release signing and the mobile CI
live in the `kurobar-mobile` repo (see `docs/mobile-sync/release.md`).

### Releases

Push a version tag (`v*`) to build Linux (`.deb`, `.AppImage`) and Windows
(NSIS `.exe`, `.msi`) bundles and publish them to GitHub Releases. Manual
workflow runs validate packaging and upload artifacts without publishing. See
[`docs/desktop-release.md`](docs/desktop-release.md).

### Shared UI changes

Overlay components (`NotchShell`, `IdlePill`, `ExpandedShell`, panels), icons, tokens, and `src/core` helpers are not in this repository. Change them in [kurobar-ui](https://github.com/ghifarizuhir/kurobar-ui), tag a release, then bump the tarball URL here:

```bash
npm install https://github.com/ghifarizuhir/kurobar-ui/archive/refs/tags/<tag>.tar.gz
```

Use the tag archive rather than a `git+https` spec: npm normalizes git dependencies to `git+ssh`, which fails on clean CI runners without SSH keys.

## License

MIT. See [LICENSE](LICENSE).
