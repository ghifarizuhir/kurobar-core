---
name: Notch MVP
description: Lightweight Dynamic Island-style desktop notch for Windows and Linux featuring Proactive AI Voice Companion (VectorBot 2.5D), Notes, Reminders, Media Playback, AI Usage, and OS status previews.
colors:
  notch-fill: "#000000"
  panel-bg: "#1e1e20"
  sidebar-bg: "#171719"
  surface-card: "#ffffff14"
  surface-card-strong: "#ffffff1f"
  surface-hover: "#ffffff10"
  surface-selected: "#ffffff26"
  surface-pill: "#ffffff2e"
  hairline: "#ffffff1a"
  slider-track: "#ffffff38"
  ink-primary: "#ffffff"
  ink-dim: "#ffffffa6"
  ink-faint: "#ffffff66"
  accent: "#0a84ff"
  on-accent: "#ffffff"
  status-green: "#30d158"
  status-amber: "#ff9f0a"
  status-red: "#ff453a"
  bot-bezel: "#8b9d9f"
  bot-depth: "#4b585a"
  bot-visor: "#181a1d"
  bot-thinking: "#bf5af2"
  bot-thinking-eye: "#e9d5ff"
  bot-listening-eye: "#6ee7ff"
  art-fallback: "#262628"
  ring-track: "#303030"
  ring-ample: "#00ff88"
  ring-watch: "#f2ff00"
  ring-critical: "#ff3f00"
typography:
  display:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "40px"
    fontWeight: 300
    lineHeight: 1.05
    letterSpacing: "-0.02em"
  title:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 600
    lineHeight: 1.3
    letterSpacing: "-0.01em"
  body:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.4
    letterSpacing: "normal"
  body-strong:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 600
    lineHeight: 1.35
    letterSpacing: "normal"
  pill:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 600
    lineHeight: 1.2
    letterSpacing: "normal"
  caption:
    fontFamily: "Inter, system-ui, sans-serif"
    fontSize: "11px"
    fontWeight: 600
    lineHeight: 1.3
    letterSpacing: "normal"
  mono:
    fontFamily: "IBM Plex Mono, Cascadia Mono, Consolas, monospace"
    fontSize: "12px"
    fontWeight: 500
    lineHeight: 1.3
    letterSpacing: "0.02em"
rounded:
  slider: "2px"
  mini: "3px"
  compact-art: "5px"
  input: "12px"
  big-art: "12px"
  pill: "13px"
  row: "14px"
  idle: "15px"
  media: "16px"
  volume: "17px"
  peek: "19px"
  icon-btn: "22px"
  task: "26px"
  expanded: "32px"
spacing:
  xxs: "2px"
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "14px"
  xl: "16px"
  xxl: "18px"
components:
  notch-shell-idle:
    backgroundColor: "{colors.notch-fill}"
    textColor: "{colors.ink-dim}"
    typography: "{typography.caption}"
    rounded: "{rounded.idle}"
    width: "150px"
    height: "30px"
    padding: "0 14px"
  notch-shell-expanded:
    backgroundColor: "{colors.notch-fill}"
    textColor: "{colors.ink-primary}"
    typography: "{typography.body}"
    rounded: "{rounded.expanded}"
    width: "520px"
    height: "265px"
    padding: "14px 20px 18px"
  button-icon:
    backgroundColor: "transparent"
    textColor: "{colors.ink-primary}"
    rounded: "{rounded.icon-btn}"
    size: "32px"
  button-icon-hover:
    backgroundColor: "{colors.surface-card-strong}"
  button-pill:
    backgroundColor: "{colors.surface-pill}"
    textColor: "{colors.ink-primary}"
    typography: "{typography.pill}"
    rounded: "{rounded.pill}"
    height: "26px"
    padding: "0 12px"
  button-pill-primary:
    backgroundColor: "{colors.accent}"
    textColor: "{colors.on-accent}"
    typography: "{typography.pill}"
    rounded: "{rounded.pill}"
    height: "26px"
    padding: "0 12px"
  button-row:
    backgroundColor: "{colors.surface-card}"
    textColor: "{colors.ink-primary}"
    typography: "{typography.body}"
    rounded: "{rounded.row}"
    padding: "8px 12px"
  input-notch:
    backgroundColor: "{colors.surface-card}"
    textColor: "{colors.ink-primary}"
    typography: "{typography.body}"
    rounded: "{rounded.input}"
    padding: "7px 10px"
  chip-status:
    backgroundColor: "transparent"
    textColor: "{colors.ink-dim}"
    typography: "{typography.caption}"
    padding: "6px 0"
---

# Design System: Notch MVP

## Overview

**Creative North Star: "The Weightless Instrument"**

Notch MVP is a calm, tactile desktop overlay anchored to the top center of the monitor for **Windows and Linux** (built with a Tauri v2 backend and Web UI frontend, using a `Classic` monochrome-and-accent visual grammar as its day-one baseline). It behaves like physical hardware recessed into the screen bezel: virtually invisible while idle, springing open for **Media Play**, **Proactive AI Voice Companion (`VectorBot`)**, **Notes**, **Reminders**, **AI Usage**, and instant previews of **Battery**, **Bluetooth**, **Volume**, and **Caps Lock**.

Because it lives permanently above everyday work, the interface prioritizes zero visual clutter, greyscale legibility over dark surfaces, and instant spatial recognition across collapsed peeks, interactive banners, and the expanded tool deck.

**Key Characteristics:**
- Anchored top-center silhouette with concave outer "shoulders" (`10px` ear radius) that blend into the screen bezel.
- High-contrast white-on-black ink hierarchy softened with alpha layers rather than heavy borders.
- Physics-driven transitions (`140ms` hover intent, `300ms` exit grace, damped spring curves) that give weight without lag.
- Strict focus discipline: the overlay never steals keyboard focus except when actively editing a Note typo inline or entering the Settings API key.

## Colors

The baseline palette uses pure black notch hardware (`#000000`) layered with translucent white ink tokens and selective semantic highlights for status, media art wash, and AI quota thresholds.

### Primary
- **Electric Blue** (`#0a84ff`): Primary action pills (`OK`, primary confirmation), active input focus ring, and Prism/primary interactive highlights.
- **Pure White On Accent** (`#ffffff`): Text and glyphs rendered on solid accent pills.

### Secondary & Status
- **Signal Green** (`#30d158`): Active toggle switches, charging battery fill, and healthy connected state.
- **Timer Amber** (`#ff9f0a`): Upcoming reminder badges, Caps Lock ON indicator, and active attention prompts.
- **Alert Red** (`#ff453a`): Low battery (`<= 20%`), critical Bluetooth battery (`<= 15%`), and destructive/error indicators.
- **AI Ring Spectrum**: Ample Green (`#00ff88`, `< 50%` usage), Watch Yellow (`#f2ff00`, `50%–69%`), Critical Red (`#ff3f00`, `>= 70%`), drawn over Ring Track (`#303030`).

### Neutral
- **Notch Obsidian** (`#000000`): Primary closed and expanded notch background surface.
- **Panel Charcoal** (`#1e1e20`) & **Sidebar Slate** (`#171719`): Companion settings window surfaces.
- **Ink Full** (`#ffffff`): Primary titles, track names, active glyphs, and slider fill.
- **Ink Dim** (`#ffffffa6`): Secondary metadata, artist names, idle clock, and inactive tool icons (`~65%` white).
- **Ink Faint** (`#ffffff66`): Placeholders, app source labels, and muted metadata (`~40%` white).
- **Tonal White Layers**: Card surface (`#ffffff14`), Strong card (`#ffffff1f`), Hover fill (`#ffffff10`), Selected/Lit state (`#ffffff26`), Pill rest (`#ffffff2e`), Slider track (`#ffffff38`), Hairline divider (`#ffffff1a`).
- **Art Fallback** (`#262628`): Placeholder backdrop when album art is unavailable.

### Named Rules
**The One-Accent Rule.** Keep the primary Electric Blue (`#0a84ff`) reserved for the single most important confirmation pill or focused input outline; neutral alpha surfaces handle everyday chrome.
**The Adaptive Wash Rule.** When media plays, sample album art into a soft backdrop layer behind a `50%` black scrim so foreground white ink always remains readable.

## Typography

**Display & Body Font:** `Inter` (bundled locally, fallback `system-ui, sans-serif`)
**Mono Font:** `IBM Plex Mono` (bundled locally for timers, usage quotas, and tabular numbers)

**Character:** Neutral geometric sans-serif tuned for crisp small-scale legibility on translucent dark surfaces. Use greyscale antialiasing (`-webkit-font-smoothing: antialiased`) without subpixel fringes, and tabular numerals (`font-variant-numeric: tabular-nums`) on clocks, timers, percentages, and AI limits so digits never jitter while ticking.

### Hierarchy
- **Display** (`300`, `40px`, `1.05`): Large idle/home clock inside the expanded notch when music is idle.
- **Title** (`600`, `15px`, `1.3`): Current media track title (`text-overflow: ellipsis`).
- **Body Strong** (`600`, `13px`, `1.35`): Quick Peek labels/values, Task card titles, Caps Lock state (`ABC`/`abc`).
- **Body** (`400`, `13px`, `1.4`): Notes editor text, Reminder input, artist name (`ink-dim`), and row labels.
- **Pill** (`600`, `12px`, `1.2`): Action pills (`OK`, `+10 min`) and volume percentage indicator.
- **Caption** (`600`, `11px`, `1.3`): Closed notch clock, next reminder chip, device battery chips, tool page headers, and playback timestamps.
- **Mono** (`500`, `12px`, `1.3`): Tabular countdowns, AI quota percentages, and numeric readouts.

### Named Rules
**The Zero-Jitter Numerals Rule.** Any text displaying live time, volume %, battery %, or AI usage must use tabular figures so layouts never shift horizontally on update.

## Layout

The notch occupies a fixed logical overlay container (`560px` max width) pinned to the top center of the active display, never shifting underlying OS windows.

### Notch State Matrix (`02 · Notch States`, Collapsed -> Transient)
- **Mini Idle:** `96 × 6px` (`3px` radius, `0px` ears) — subtle recessed pill when minimized over idle/maximized browser tabs.
- **Idle (2 variants):** `150 × 30px` (`15px` radius, `10px` ears, `0 14px` padding) — **Default** (left clock `11px` + right next reminder chip `#ff9f0a`) and **AI Ready** (left clock + right `26 × 20px` Full Mini Mascot with periodic blink and global cursor eye-tracking).
- **Compact Media (2 variants):** `220 × 32px` (`16px` radius, `9px` left / `12px` right padding) — **Playing** (`20 × 20px` album art + 4-bar `EqualizerBars`) and **Paused** (`20 × 20px` album art + `14 × 14px` pause glyph).
- **Volume Peek (2 variants):** `250 × 34px` (`17px` radius, `0 16px` padding) — **Volume Level** (`15 × 15px` speaker icon + `MiniSlider` + `%` readout) and **Muted** (`15 × 15px` mute icon + `0%` track + `Muted` readout; `1600ms` timeout).
- **Quick Peek (4 variants):** `320 × 38px` (`19px` radius, `0 16px` padding, `16 × 16px` icon) — **Caps Lock on** (`ABC` `#ff9f0a`), **Battery Charging** (`84%` `#30d158`), **Headphones / Bluetooth** (`68%` `#0a84ff`), and **Claude Quota** (`85%` `#ff9f0a`; `3000ms` timeout).
- **Task Banner (2 variants):** `420 × 60px` (`26px` radius, `0 12px` padding) — **Reminder Due** (`34 × 34px` amber badge + `+10 min` / `OK`) and **AI Proactive** (`34 × 34px` blue badge + `Speak` / `OK`; `5000ms` timeout unless hovered).
- **Expanded MVP Deck (`03 · Notch Flows`):** Uniform **`520 × 265px`** across every flow screen (`32px` radius, `480px` content column, `14px` top / `20px` side / `18px` bottom padding).

### Expanded Vertical Stack (MVP Order)
1. **Header & Tool Bar (`ExpandedHeader`, `480 × 32px`):** Small clock/date (`11px`) on left; 5 tool toggle icon buttons (`Media/Music`, `Notes`, `Reminders`, `AI Usage`, `Settings` with `15 × 15px` icons inside `32 × 32px` circles) on right.
2. **Main Stage (`140px` slot):** Swaps seamlessly in-place between:
   - `01 · Home / AI Companion` (`VectorBot` 2.5D + Click/Hold-to-Talk + Barge-in across Idle, Listening, Thinking, Speaking, Proactive; no text chatbox)
   - `02 · Media Play` (Default, Cover-Art Wash when expanded on Media tab, Paused, Shuffle/Repeat, Borderless Empty)
   - `03 · Notes` (Voice-First `Dictate` + `Copy All`, Structured Note Cards with relative time / copy / delete / inline typo edit, Borderless Empty)
   - `04 · Reminders` (Voice-First `Ask Agent`, Full-Height Action Board with monospaced due badges & `✓` Done button, Borderless Empty)
   - `05 · AI Usage` (Real provider icons + compact `38px` rows with `24px` `UsageRing`, Active Session, Critical Quota, Borderless Empty)
   - `06 · Settings` (Theme selector, OpenRouter API Key, `AI Quota Alerts` toggle, `Mini Mode` toggle)
3. **Status Footer (`StatusFooter`, `480 × 37px`):** `1px` hairline divider (`#ffffff1a`), left device chips (**Battery** + connected **Bluetooth**), right **Volume Mute Button + `84px` `MiniSlider`**.

## Elevation & Depth

Surfaces rely on **tonal alpha layering** over pure obsidian black rather than heavy drop shadows. In `Classic` mode, depth comes from semi-transparent white fills (`8%`, `12%`, `18%` white) separated by `1px` hairlines (`10%` white) and soft corner rounding. Drop shadows are reserved exclusively for optional edge-glow themes or companion settings windows floating over bright desktop wallpapers.

### Motion & Timing Grammar
- **Expand Intent:** `140ms` hover dwell opens expanded deck; left-click opens immediately; pointer leave waits `300ms` before collapsing (pauses while dragging slider, typing in Notes/Reminders, or hovering a menu).
- **Shell Geometry (GPU CSS):** Fixed `560 × 284px` OS overlay window with `240ms` `cubic-bezier(0.22, 1, 0.36, 1)` CSS transition on inner `width`, `height`, and `border-radius` (`contain: layout paint; transform: translateZ(0)`).
- **Content Choreography:**
  - **Expand Enter:** `160ms` `opacity: 0 → 1` + `translate3d(0, 6px → 0)` on header/footer; `50ms` stagger delay on `.main-stage`.
  - **Pre-Collapse Exit:** `90ms` `ease-out` fade (`opacity: 1 → 0`, `translate3d(0, 0 → 4px)`) before capsule shrinks (cancelable on pointer re-entry).
  - **Tab Switch Crossfade:** `130ms` `cubic-bezier(0.22, 1, 0.36, 1)` `opacity` + `translate3d(0, 4px → 0)`.
  - **Transient Peek & Banner Entrance:** `180ms` vertical drop + fade (`translate3d(0, -6px → 0)`) on `QuickPeek`, `VolumePeek`, and `TaskBanner`.
- **OS Shortcut Fast-Path:** `150ms` fast-path polling for Volume & Caps Lock shortcuts; `1200ms` full snapshot for Media, Battery, and Bluetooth.
- **Spring Physics:** Opening/expansion presets `Spring.Bouncy` (`damping: 0.64`), micro-interactions `Spring.Snappy` (`damping: 0.58`), closing `Spring.Smooth` (`damping: 1.0`).

## Shapes

- **Concave Top Shoulders:** Expanded and standard closed states curve smoothly into the top screen edge using `10px` concave outer ears (`MaxEar = 10px`), visually anchoring the UI to the physical monitor bezel.
- **True Capsules for Transient States:** Every closed/transient state uses `border-radius = height / 2` (`15px`, `16px`, `17px`, `19px`) except the taller Task Banner (`26px`) and Expanded Deck (`32px`).
- **Nested Corner Harmony:** Inner elements step down proportionally—`32px` outer deck -> `14px` interactive rows -> `12px` album art & text inputs -> `2px–3.5px` slider tracks.

## Components

### NotchShell
The outer animated container with concave bezel shoulders, dynamic backdrop wash, and click-through region masking outside the active silhouette.
- **Variants:** `mini`, `idle`, `media`, `volume`, `peek`, `task`, `expanded`.

### NotchButton
Borderless, non-focus-stealing interactive button with tactile press recoil.
- **Icon Variant:** `32 × 32px` (or `42px` / `46px` for prev/next/play), `22px` radius, transparent rest, `#ffffff1f` hover, `#ffffff33` pressed with `scale(0.86)` recoil.
- **Pill Variant:** `26px` height, `min-width: 54px`, `0 12px` padding, `13px` radius, `#ffffff2e` rest (or `#0a84ff` for primary), `opacity: 0.82` hover, `scale(0.94)` pressed.
- **Row Variant:** Full-width interactive row, `14px` radius, `8px 12px` padding, `#ffffff14` rest, `#ffffff24` hover, `scale(0.98)` pressed.

### MiniSlider
Direct-drawn progress and volume scrubber (`16px` hit target height) that thickens on interaction.
- **Rest:** `4px` tall capsule track (`#ffffff38`), solid white fill (`#ffffff`).
- **Hover / Drag:** Expands smoothly to `7px` thickness (`3.5px` radius) while scrubbing.

### BatteryGlyph & StatusChip
- **BatteryGlyph:** `25 × 12px` iOS-style capsule (`21 × 11px` body + `1.8 × 4px` terminal nub), proportional inner fill (`#ffffff` normal, `#30d158` + white lightning bolt when charging, `#ff453a` when `<= 20%`).
- **StatusChip:** Horizontal `6px` gap pairing device icon (`14px`) + optional device name + `BatteryGlyph` + tabular percentage (`11px`).

### UsageRing (AI Usage)
Circular quota gauge (`18px` in closed notch wings, `36px` in expanded AI page) inspired by Codenotch.
- **Geometry:** `#303030` circular track, clockwise progress arc from 12 o'clock colored by threshold (`#00ff88` -> `#f2ff00` -> `#ff3f00`), centered tool mark (`46%` of ring size), plus optional spinning inner arc (`1.4s` loop) when an AI session is actively running.

### EqualizerBars
4 vertical capsules (`3 × 14px`, `1.5px` radius, `2px` horizontal spacing) animated smoothly (`25 fps`) when audio is playing and paused flat at low rest height when idle.

### VectorBot (2.5D AI Companion Mascot)
Solid 2.5D layered mascot (`84 × 84px` stage slot) replacing the static expanded idle clock, designed for lightweight GPU-composited SVG/CSS parallax without WebGL overhead:
- **Geometry & Palette:** Matte sage-grey front bezel (`#8b9d9f`) with right-side 3/4 depth extrusion (`#4b585a`), dark glossy visor (`#181a1d`) with subtle top-left highlight (`#ffffff26`), detached floating pebble ears (no antenna), and clean pill eyes (`#ffffff` at rest).
- **5 Semantic States (200ms Morph):**
  - `Idle`: Sage-grey bezel, white pill eyes, subtle breathing float + periodic blink (`120ms`, occasional double-blink) + `±2°` cursor micro-tilt.
  - `Listening`: Electric Blue rim (`#0a84ff`), cyan eyes & ears (`#6ee7ff`), ears lifted (`±14°`), mic-reactive.
  - `Thinking`: Violet rim (`#bf5af2`), lavender eyes (`#e9d5ff`) glancing up-right, 3 animated progress dots.
  - `Speaking`: Signal Green rim (`#30d158`), rhythmic head-bob, 4-bar `EqualizerBars` lip-sync inside visor.
  - `Proactive`: Timer Amber rim (`#ff9f0a`) & `#ffd166` eyes for visual-first alerts before optional TTS speech.
- **2.5D Parallax & Morph Rigging:** `Head 3D Depth` shifts `0.3×` opposite, `Head Front Bezel` + `Visor` shift `1.0×`, `Eyes` shift `1.35×` for interior visor depth, and `Floating Ears` follow on a lagged spring. State color transitions use `200ms cubic-bezier(0.22, 1, 0.36, 1)` while facial geometry interpolates smoothly in `rAF`. Loop pauses completely when notch is collapsed (`0%` idle CPU).

### MediaPlayerCard, NotesPanel & RemindersPanel
- **MediaPlayerCard:** `58 × 58px` rounded cover art (`12px` radius), 3-line stack (title `15px`, artist `13px`, source app `11px`), `MiniSlider` timeline (`sizingH: fill`) with `42px` left/right timestamps, and 5-button transport bar (`Shuffle 34px`, `Prev 42px`, `Play/Pause 46px`, `Next 42px`, `Repeat 34px`).
- **NotesPanel:** Voice-first header (`NOTES · N` + `Dictate` auto-listen pill + `Copy All`), scrollable structured `note_items` cards (`12px` radius, `#ffffff14`) with relative timestamp, 1-click Copy, Delete (`×`), and click-to-edit inline typo correction; borderless `Dictate Note` Empty State.
- **RemindersPanel:** Voice-first header (`REMINDERS · N ACTIVE` + `Ask Agent` auto-listen pill), full-height active reminder rows (`38px` height, `12px` radius) with monospaced due badge (`in 20m` / `14:30`) and `✓` Done action; borderless `Say a Reminder` Empty State.

## FigCraft Source of Truth (`notch-mvp.figcraft`)
- **`00 · Foundations`:** 118 DTCG variables (`color` & `dimension` with `Classic`/`Instrument` modes), 7 Text Styles, 12 Paint Styles, 26 `Icon/*` components (`24 × 24px`, including AI provider logos, `music`, `mic`, `plus`, `copy`).
- **`01 · Components`:** All reusable UI components (`NotchShell`, `NotchButton/*`, `MiniSlider`, `BatteryGlyph`, `EqualizerBars`, `UsageRing`, `StatusChip`, `QuickPeek`, `TaskBanner`, `ExpandedHeader`, `StatusFooter`, `MediaPlayerCard`, `NotesPanel`, `RemindersPanel`, `AiUsagePanel`, and `VectorBot` 10 variants with Smart Animate keyframes).
- **`02 · Notch States`:** 13 collapsed/transient state frames across 6 rows.
- **`03 · Notch Flows`:** Uniform `520 × 265px` screens across flow rows (Media, Notes, Reminders, AI Usage, and interactive `AI Companion Voice Flow` prototype with `Smart Animate` + spring easing).

## Do's and Don'ts

### Do:
- **Do** keep the OS overlay window at a fixed bounding frame (`BaseWidth = 560px`) and animate only the inner notch clip/container so desktop compositors never flicker.
- **Do** disable focus on the notch window and buttons (`Focusable = false`) by default, acquiring keyboard focus strictly when editing a Note typo inline or typing in Settings.
- **Do** bind every color, radius, and dimension to design tokens so themes (`Classic`, `Instrument`, `Light`) can swap cleanly in FigCraft and CSS variables.
- **Do** test click-through hit regions on both Windows (Win32 region) and Linux (X11/XWayland shape mask / Tauri pointer tracking).

### Don't:
- **Don't** add permanent drop shadows or opaque grey borders around collapsed notch capsules—pure `#000000` hardware contrast is the signature look.
- **Don't** expand the MVP scope with social feeds, file-transfer lobbies, or unrelated widgets before the core 8 features feel effortless.
- **Don't** use subpixel font rendering on transparent overlay surfaces; always use greyscale antialiasing to prevent color fringing on dark translucent layers.
- **Don't** hardcode Segoe system icon fonts—bundle SVG vectors or open-licensed font assets so Windows and Linux render pixel-identical icons.
