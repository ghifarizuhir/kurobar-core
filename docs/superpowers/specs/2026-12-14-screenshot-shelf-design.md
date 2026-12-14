# Screenshot Capture and Temporary Shelf

Status: draft for approval
Date: 2026-12-14
Repos: `kurobar-core`, `kurobar-ui`, `kurobar-sync`, `kurobar-landing` (geometry mirror)

## 1. Intent

Add two transient utilities to the notch:

1. **Region screenshot** — a global shortcut freezes the screen, lets the user drag a rectangle, and shows the result in the notch with **Save to shelf** and **Discard**.
2. **Drag-to-shelf** — dropping one or more files on the idle or media notch copies them into a temporary shelf.

The shelf is the single holding area for both. It is temporary by definition: files stay until the user removes them, and it becomes the source for the future relay to `kurobar-mobile`. Neither utility gets a button or a tab in the expanded panel.

## 2. Why now

The notch already owns glanceable, in-flow actions (media, volume, notes, reminders). Screenshot and file holding are the same kind of action: short, interruptive, and best done without opening a full panel. Building the shelf now gives the relay a concrete local model instead of inventing one later.

## 3. Goals

- `Ctrl+Alt+S` starts a region capture on the monitor under the cursor.
- A frozen-screen overlay lets the user drag a rectangle. Mouse release confirms; `Esc` or right-click cancels.
- The capture appears as a preview in the notch with Save and Discard.
- Save writes the final PNG into the shelf; Discard deletes it after a five-second undo window.
- Dragging files onto the idle or media notch expands a drop target and copies the files into the shelf.
- The shelf survives restarts, shows images as thumbnails, and can remove or clear items.
- The idle and media pills expose the shelf through a small badge; no expanded-panel entry.
- Shelf files live under the app data directory with restrictive permissions.
- The data model leaves room for the future relay without implementing it.

## 4. Non-goals

- Cross-monitor selection. v1 selects on one monitor: the one under the cursor.
- Wayland-specific capture. Linux remains X11, matching the existing input-shape implementation.
- Relay, cloud upload, or mobile sync. Only the local shelf is built.
- Export to `Pictures` or a file manager. Save means “keep in the shelf”; export is a later secondary action.
- Window capture, scrolling capture, annotation, OCR, video, or clipboard copy.
- Drag-out from the shelf.
- Automatic expiry or TTL.
- A drop target in mini mode.
- A second global hotkey for the shelf or drop target.

## 5. Anti-goals

- A permanent Screenshot/Shelf button in the expanded panel.
- Silent deletion of shelf items to make room. When the shelf is full, adding fails with a visible reason.
- Losing an unsaved capture because the preview closed, the app blurred, or a key was pressed.
- Making the OS window larger, moving it per state, or enabling click-through across the whole 560×284 window.
- A dependency that requires PipeWire development headers to build on X11.
- Logging absolute user file paths or file contents.
- A shelf that appears to sync when no relay exists.

## 6. Constraints and invariants

- The Tauri window stays fixed at 560×284, transparent, undecorated, always on top, and click-through outside the active pill. Only the input-shape mask changes.
- `NOTCH_GEOMETRY` is canonical in `kurobar-ui`; `kurobar-landing/src/lib/pill.ts` mirrors it.
- Shell width/height/radius transitions stay at 240ms. New states use the same transition machinery.
- `NotchShell` currently opens `expanded` on hover for every state except `task` and `expanded`. The new utility states must opt out.
- `focusable` stays false by default. It becomes true only while a text input, capture preview, or shelf is interactive, and is restored on close.
- OS behavior stays split by platform. Linux is X11; Windows must be implemented and tested in the same pass.
- `kurobar-ui` is an external package. Component work lands there, is tagged, and is consumed through the tarball in `package.json`.
- `kurobar-sync` owns the shared SQLite schema. The shelf table is added there so mobile can reuse it later.
- No CI or formatter is configured. `svelte-check`, Vitest, `cargo test`, and the production build are run manually.

## 7. Spike findings

Run on 2026-12-14, Linux X11, Cinnamon, one monitor 2048×1152 at scale 1.

- `screenshots 0.8.10` captures the monitor in **~52ms** with correct colors and no PipeWire dependency.
- `xcap 0.10.1` does not build without `libpipewire-0.3-dev`; rejected.
- `xcap 0.0.14` works (~65ms) but is older; `screenshots` is simpler and has `capture_area`.
- Drag and drop works from the idle pill: `enter` arrives at the pill, the input region expands mid-drag, and `over`/`drop` deliver the file path.
- The mini pill (96×6) receives no drag on Cinnamon: the panel covers the strip. Even where visible, six pixels is not a usable target.
- Multi-monitor and DPI other than 1× were not available; they remain a verification item, not a proven behavior.

## 8. User flows

### 8.1 Screenshot

1. User presses `Ctrl+Alt+S`.
2. The frontend checks that no text input is focused and the notch is not in `task`, `expanded`, `capture`, or `shelf`. If busy, the shortcut is ignored.
3. The frontend invokes `capture_start`.
4. Rust hides the main window, waits ~80ms for the compositor, captures the monitor under the cursor, writes `capture/buffer.png`, and opens a fullscreen `capture-overlay` window.
5. The overlay shows the frozen screen dimmed. The user drags a rectangle.
6. On mouse release, the overlay sends the physical rectangle to `capture_finish`.
7. Rust crops and rewrites the buffer, closes the overlay, shows the main window, focuses it, and emits `capture-ready`.
8. The notch enters `capture` with the preview. Save and Discard are available; `Esc` discards.
9. Save moves the buffer into the shelf and returns to the resting state with the shelf badge updated. Discard shows a five-second undo card, then deletes the buffer and returns to resting.

If the user cancels with `Esc` or right-click, the overlay calls `capture_cancel`; Rust closes it, shows the main window, and deletes the buffer.

### 8.2 Drag to shelf

1. The notch is resting in idle or media (mini mode off). The user drags one or more files from a file manager.
2. The drag enters the idle/media pill. The frontend enters `capture` in drop mode, which expands the shell and sets a generous input region.
3. The drop card shows the file count and validates the batch.
4. On drop, `shelf_add_files` copies the batch atomically. On success the notch enters `shelf` and shows the new items; on failure it stays on the drop card with the reason.
5. Leaving the drop card without dropping returns to the state it came from. Dropping while the shelf is open adds to the existing shelf.
6. Mini mode has no drop target. The shelf and the badge are also unavailable until mini mode is turned off. This is an accepted trade-off, not an error state.
7. The `task` banner and `capture`/`expanded` states do not accept drops; the banner is not interrupted.

### 8.3 Shelf

- When the shelf has items, the idle pill shows a small file-stack button and a count alongside the clock; the robot stays when there is room, and the next-reminder label stays visible. Clicking the badge opens `shelf`; the rest of the pill still opens `expanded`.
- The media pill also carries the badge when the shelf is non-empty. Its 220×32 layout has room for a 16px glyph at the trailing edge; the badge is a secondary element, not a replacement for the art or equalizer.
- The shelf lists newest first, with a thumbnail for images and a type glyph otherwise. Each row can be removed. Clear all asks for an inline confirmation.
- `Esc`, clicking the close affordance, or moving the pointer away collapses the shelf to resting.
- If a reminder is due while a capture or shelf is open, it is queued and shown again after the utility closes.

## 9. State model

Add two states to `NotchState`:

```ts
type NotchState =
  | "mini" | "idle" | "media" | "volume" | "peek" | "task" | "expanded"
  | "capture" | "shelf";
```

Geometry, both 420 wide to align with the task banner:

```ts
capture: { width: 420, height: 240, radius: 28, earSize: 10 },
shelf:   { width: 420, height: 240, radius: 28, earSize: 10 },
```

`capture` hosts four internal modes in `App.svelte`:

- `preview` — one screenshot awaiting Save/Discard.
- `drop` — drag target; no screenshot.
- `discarded` — five-second undo card.
- `error` — save/drop failure with Retry or Dismiss.

`shelf` hosts the item list.

State sketch:

```text
idle/media ──Ctrl+Alt+S──▶ capture_start ──▶ overlay ──selection──▶ capture(preview)
overlay ──Esc/right-click──▶ resting
capture(preview) ──Save──▶ resting (badge updated)
capture(preview) ──Discard──▶ capture(discarded) ──5s──▶ resting
capture(discarded) ──Undo──▶ capture(preview)
idle/media ──drag enter──▶ capture(drop) ──drop──▶ shelf
capture(drop) ──leave──▶ previous resting state
idle/media ──badge click──▶ shelf
shelf ──Esc/leave──▶ resting
resting = miniMode ? mini : (media playing ? media : idle)
```

Rules:

- `capture` and `shelf` are not hover-expanded by `NotchShell`. Entering either state clears hover/exit timers.
- A capture preview does not auto-collapse on blur. It stays until Save, Discard, or Undo timeout.
- The shelf collapses on pointer leave and on blur.
- `Ctrl+Alt+S` is ignored while a text input is focused, while `expanded` is open, while `task` is showing, or while `capture`/`shelf` is active. This prevents losing an in-progress note, losing a due reminder, and overlapping captures.
- `Ctrl+Alt+Space`, OS peek events, and AI-quota alerts do not replace `capture` or `shelf`. Peeks are dropped while a utility is active; the utility stays.
- While the `capture-overlay` window exists, both global shortcuts are ignored in Rust before they focus or show the main window. Otherwise `Ctrl+Alt+Space` would reveal the hidden notch over the overlay.
- `NotchShell` background clicks do nothing in `capture`/`shelf`; they must not fall through to `expanded`.
- A new capture while `preview` or `discarded` is active is ignored. The five-second undo is never cut short by a new capture.
- A due reminder that arrives during `capture`/`shelf` is queued in `dueQueue` and is not presented until the utility closes. `enqueueDue` must not replace an unsaved preview.
- After capture or shelf closes, `showNextDue()` runs so a queued reminder is not lost.

## 10. UI specification

### 10.1 Capture preview (`capture`, preview mode)

```text
┌──────────────────────────────────────┐
│ Screenshot                 1280 × 720│
│ ┌──────────────────────────────────┐ │
│ │                                  │ │
│ │              image               │ │
│ │                                  │ │
│ └──────────────────────────────────┘ │
│ 1.4 MB                 Discard  Save │
└──────────────────────────────────────┘
```

- Header 12px semibold, dimensions 11px dim mono.
- Image area 388×148, `object-fit: contain`, 1px `--line`, radius 12, surface `--surface-2`.
- Footer: Discard ghost, Save primary accent. 28px height, 8px gap.
- Save is disabled when the shelf is full, with a one-line reason replacing the size: “Shelf full — clear items first”.
- Save failure keeps the preview and changes the label to “Couldn’t save · Retry” with an error line.
- Focus Save after the preview mounts; Tab moves to Discard; `Esc` discards.

### 10.2 Discarded undo

```text
┌──────────────────────────────────────┐
│ Screenshot discarded           Undo  │
│ The file will be deleted in 5s.      │
└──────────────────────────────────────┘
```

- Same geometry, no image.
- A thin countdown line or the text countdown is enough; do not add a second animation.
- Undo returns to preview and focuses Save.
- Timeout deletes the buffer and returns to resting.

### 10.3 Shelf (`shelf`)

```text
┌──────────────────────────────────────┐
│ Shelf · 3 items              Clear   │
│ [thumb] shot-2026-12-14.png   1.4 MB ×│
│ [icon]  report.pdf            820 KB ×│
│ [thumb] shot-2026-12-14-2.png 980 KB ×│
│ 3 items · 3.2 MB of 1 GB             │
└──────────────────────────────────────┘
```

- Header 32px, footer 20px, rows 44px, three and a half rows visible with scroll.
- Thumbnail 32×24, radius 4; otherwise a category glyph.
- Name 12px, truncated with ellipsis; meta 10px `size · relative age`.
- Remove is a 24×24 icon button with an accessible label.
- Clear turns into “Clear all?” + Cancel on first click; second click clears.
- Empty state: “Shelf is empty” plus “Drag files to the notch”; collapses after two seconds.
- Missing file rows are removed at startup; if detected later, show “Missing” and a remove action.

### 10.4 Drop target (`capture`, drop mode)

```text
┌──────────────────────────────────────┐
│           ┌──────────────────┐       │
│           │   Drop to hold   │       │
│           └──────────────────┘       │
│      Release to add 2 files          │
│      Up to 10 files · 1 GB total     │
└──────────────────────────────────────┘
```

- Dashed 1.5px border; accent when the batch is valid, amber/red with the reason when not.
- Title 13px, subtitle 11px.
- While over, the count comes from the drag `enter` paths; `over` only updates position.
- Validation failure stays on the card for four seconds, then collapses on leave.
- The drop card is not shown in mini mode.

### 10.5 Idle and media badge

- When the shelf is empty, the idle robot glyph and the media art/equalizer stay as they are.
- When non-empty, add an 18×18 file-stack button with a 9px count at the trailing edge of the idle pill and the media pill.
- The idle pill keeps the clock and, when present, the next-reminder label. The badge is a third element; at 150px the content is tight, so use an 8px gap and let the reminder label truncate before the badge.
- In media, the badge sits after the equalizer and is visually quieter than the art.
- The button has `aria-label="Open shelf, N items"` and stops propagation so the pill still opens `expanded` everywhere else.
- No badge in mini mode.

### 10.6 Selection overlay

- Fullscreen frozen screenshot, dimmed 45%.
- Selection reveals the bright image; 1px accent border and 6px corner handles.
- Dimension pill above the selection, 11px mono, shows physical pixels.
- Hint at the top: “Drag to select · Esc to cancel”.
- Crosshair cursor; right-click cancels.
- Fade in 120ms; honor reduced motion.
- Minimum selection 8×8 physical pixels; smaller releases reset the selection.

## 11. Data model and storage

### 11.1 Paths

```text
{data_dir}/notch.db
{data_dir}/shelf/{uuid}.{ext}
{data_dir}/shelf/thumbs/{uuid}.png
{data_dir}/capture/buffer.png
```

`data_dir` is the existing `resolve_data_dir(app)` (`KUROBAR_DATA_DIR` override or app data dir).

### 11.2 SQLite table (`kurobar-store`)

```sql
CREATE TABLE IF NOT EXISTS shelf_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    uuid TEXT NOT NULL UNIQUE,
    kind TEXT NOT NULL CHECK (kind IN ('screenshot', 'file')),
    stored_name TEXT NOT NULL,
    display_name TEXT NOT NULL,
    thumb_name TEXT,
    mime TEXT,
    size_bytes INTEGER NOT NULL,
    width INTEGER,
    height INTEGER,
    created_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_shelf_items_created
    ON shelf_items(created_at DESC);
```

This is local-only. It deliberately omits HLC, `origin_device`, `deleted_at`, and outbox entries until the relay protocol defines shelf entities. The future migration will add those columns and start writing outbox rows; deletion will become soft deletion at that point.

### 11.3 Limits

```text
MAX_ITEMS       = 20
MAX_TOTAL_BYTES = 1 GiB
MAX_FILE_BYTES  = 512 MiB
MAX_DROP_FILES  = 10
MAX_THUMB_BYTES = 20 MiB (source image cap for thumbnailing)
```

- Batch add is atomic: all files fit the count, total, and per-file limits, or none are added.
- No eviction. Full shelf means Save is disabled and drops are rejected with a reason.
- Screenshots count toward the same limits.
- Reject directories, symlinks, and non-regular files.

### 11.4 Startup reconciliation

- Ensure `shelf/`, `shelf/thumbs/`, and `capture/` exist.
- Delete stale `capture/buffer.png`.
- Remove rows whose stored file is missing.
- Delete shelf files and thumbnails not referenced by a row.
- Never delete a referenced file during reconciliation.

### 11.5 Permissions

- On Unix, create the shelf directories with `0700` and files with `0600`.
- On Windows, inherit the app data ACL; do not place shelf files in a world-readable temp directory.

## 12. Backend architecture

### 12.1 Crates

- `screenshots 0.8.10` for monitor capture. It supports Linux X11 and Windows and avoids the PipeWire build dependency.
- `image` for crop, thumbnails, and PNG encoding. It is already pulled in transitively; add it explicitly.
- `uuid` for item ids.
- `mime_guess` for category and MIME labels.
- Existing `serde`, `tauri`, and `rusqlite` dependencies.

### 12.2 New Rust modules

`src-tauri/src/capture/mod.rs`:

- `CaptureState { pending: Mutex<Option<PendingCapture>> }` with `PendingCapture { buffer_path, width, height }`.
- `monitor_under_cursor(app) -> Result<Screen, String>` using `Screen::from_point`.
- `start_capture(app, state) -> Result<(), String>`: hide main, wait, capture, write buffer, store pending, open overlay.
- `overlay_info(state) -> Result<OverlayInfo, String>`: the overlay fetches its image path and dimensions; no data travels in a URL.
- `finish_capture(app, state, rect) -> Result<(), String>`: validate, crop, rewrite buffer, close overlay, show main, emit `capture-ready`.
- `cancel_capture(app, state)`: close overlay, show main, delete buffer.
- Overlay window creation, `overlay_ready` handling, and cleanup when the window is destroyed.
- Pure `normalize_rect(rect, image_size) -> Option<Rect>` with tests.

`src-tauri/src/shelf/mod.rs`:

- `ShelfState { data_dir: PathBuf }`.
- Commands listed below.
- `validate_drop_paths`, `copy_batch`, `save_capture`, `remove_item`, `clear`, `reconcile`.

`src-tauri/src/storage/mod.rs` re-exports the new store functions; keep the Tauri adapter pattern.

`src-tauri/src/lib.rs`:

- Manage `CaptureState` and `ShelfState`.
- Ensure shelf dirs and reconcile on setup.
- Register the screenshot shortcut and the new commands.
- Emit `capture-hotkey` on shortcut press.
- In both shortcut handlers, return before focusing/showing anything if `capture-overlay` exists.

`src-tauri/capabilities/capture.json`:

```json
{
  "identifier": "capture-overlay",
  "description": "Capability for the fullscreen capture overlay",
  "windows": ["capture-overlay"],
  "permissions": ["core:default"]
}
```

### 12.3 Commands

| Command | Caller | Behavior |
|---|---|---|
| `capture_start` | main | Hide, capture, store pending, open overlay. Returns error to the frontend on failure. |
| `capture_overlay_info` | overlay | Return the pending image path and dimensions. |
| `overlay_ready` | overlay | Show and focus the overlay after its image loads. |
| `capture_finish` | overlay | Crop and save the buffer; close overlay; show main; emit `capture-ready`. |
| `capture_cancel` | overlay | Close overlay; show main; delete buffer. |
| `shelf_list` | main | Rows newest first. |
| `shelf_stats` | main | Count, bytes, limits. |
| `shelf_save_capture` | main | Move buffer into shelf; thumbnail; insert row. |
| `shelf_discard_capture` | main | Delete buffer. |
| `shelf_validate_drop` | main | Validate a path batch without copying. |
| `shelf_add_files` | main | Atomic copy + rows; returns added/rejected. |
| `shelf_remove_item` | main | Delete row and files. |
| `shelf_clear` | main | Delete all rows and files. |

Events:

- `capture-hotkey` — Rust → main, after `Ctrl+Alt+S`.
- `capture-ready` — Rust → main: `{ path, width, height, size_bytes }`.
- `capture-error` — Rust → main: `{ message }`, after a capture/crop/overlay failure.
- `shelf-updated` — optional; the main refetches after mutations.

### 12.4 Overlay lifecycle

- `capture_start` refuses if an overlay is already open.
- Create the overlay hidden, at the monitor’s physical bounds, with `decorations(false)`, `always_on_top`, `skip_taskbar`, `resizable(false)`, `shadow(false)`.
- The overlay page is `capture.html`. On mount it calls `capture_overlay_info`, loads the image, then calls `overlay_ready`. No path or dimensions travel in the URL.
- `overlay_ready` shows and focuses the window. A 700ms fallback timer shows it even if the image event never fires; an image load error calls `capture_cancel` instead of showing a black screen.
- On `capture_finish`/`capture_cancel`, always close the overlay and show the main window, including on error.
- If the WM destroys the overlay, show the main window, clear pending state, and delete the buffer.
- Only the notch main window is hidden before capture; the Hub and other app windows are ordinary screen content and remain in the capture. The notch must not photograph itself, but the app must not silently remove windows the user can see.
- The main window is hidden for ~80ms before capture so the notch is not photographed. If a capture still contains the notch, increase the wait; do not crop it out by guessing.

### 12.5 Asset protocol

- Enable the Tauri asset protocol with the `protocol-asset` feature and config scope `["$APPDATA/shelf/**", "$APPDATA/capture/**"]`.
- At setup, also allow the resolved runtime directories through `app.asset_protocol_scope().allow_directory(...)`. This keeps `KUROBAR_DATA_DIR` usable in development without a custom image-delivery path.
- If the runtime scope API is unavailable, fall back to a narrow `read_shelf_image` command that returns a data URL; do not broaden the static scope to the whole filesystem.

### 12.6 Focus

- Before showing the preview, call `set_notch_focusable(true)` and focus the main webview.
- While the shelf is open, keep it focusable.
- On close, call `set_notch_focusable(false)` unless a text input is focused.
- The overlay is its own focusable window; it takes focus while open and returns it to the main window on close.

## 13. Frontend architecture

### 13.1 `kurobar-ui`

- `src/core/types.ts`: add `capture` and `shelf` to `NotchState` and `NOTCH_GEOMETRY`; update the geometry test.
- `src/components/NotchShell.svelte`: utility-state hover exclusion; clear hover timers on entry; collapse utility states on leave unless `pauseCollapse`; background clicks do not fall through to `expanded`.
- `src/components/IdlePill.svelte`: shelf count/button alongside the clock and reminder label.
- `src/components/MediaCompact.svelte`: shelf count/button at the trailing edge.
- `src/components/CapturePreview.svelte`: preview, discarded, and error modes.
- `src/components/ShelfPanel.svelte`: list, remove, clear, empty, missing.
- `src/components/DropTarget.svelte`: valid/invalid batch states.
- `src/components/CaptureOverlay.svelte`: frozen image, selection, dimensions, cancel.
- `src/core/format.ts` (or existing helper file): `formatBytes`, `relativeAge`, `categoryForMime`; unit-tested.
- `src/index.ts`: export the new components.
- Tests: geometry, hover exclusion, idle badge, preview actions/undo, shelf rows/clear, drop validation, overlay selection math, formatting helpers.

### 13.2 `kurobar-core`

- `src/App.svelte`: capture/shelf state, drag listeners, hotkey guard, undo timer, focusability, due-banner restore.
- `src/capture.ts` + `capture.html`: mount `CaptureOverlay`; call `capture_overlay_info`; call `overlay_ready`, `capture_finish`, `capture_cancel`.
- `vite.config.ts`: add `capture.html` to `build.rollupOptions.input`.
- `tauri.conf.json`: enable the asset protocol with scope `["$APPDATA/shelf/**", "$APPDATA/capture/**"]`.
- `src-tauri/capabilities/capture.json`.
- `package.json`: bump `kurobar-ui` to the new tag.
- `src-tauri/src/lib.rs`: shortcut, commands, setup reconciliation.

### 13.3 `kurobar-landing`

Mirror the new geometry if its state map is exhaustive. Do not add the feature to the landing copy.

## 14. Error handling and edge cases

- Shortcut registration fails: log once and emit a one-time peek/toast “Screenshot shortcut unavailable”; keep the rest of the app running.
- Capture fails: show the main window, emit `capture-error`, show a three-second error peek; no preview.
- Overlay fails to open: same as capture failure; delete the buffer.
- Selection smaller than 8×8: stay in the overlay and reset the selection.
- Save fails: keep the preview and buffer; show “Couldn’t save · Retry”.
- Shelf full: Save disabled with a reason; drop rejected atomically with the reason.
- Drop contains a folder, symlink, too-large file, or too many files: reject the batch with a specific message.
- Copy fails midway: delete all partial files from the batch; no rows.
- Remove/clear fails: keep the row; show the error; do not hide the item.
- Missing file at startup: remove the row. Orphan file: delete it.
- App quits during capture: the stale buffer is deleted at next startup; no row exists.
- App quits during the discard undo window: the stale buffer is deleted at next startup; no row exists.
- Reminder due during capture/shelf: queue it and restore the banner after the utility closes.
- Text input focused when the shortcut is pressed: ignore the shortcut; do not lose the draft.
- `task` banner showing when the shortcut is pressed: ignore the shortcut; do not replace or lose the reminder.
- New capture while preview/discarded is active: ignore; the undo window is never cut short.
- OS peek or AI-quota alert while capture/shelf is active: drop the peek; keep the utility.
- Background click in capture/shelf: do nothing; do not open `expanded`.
- Drag in mini mode: ignore; no partial UI.
- Drag in task/preview/expanded: ignore for v1; only idle, media, and shelf accept drops.
- Hub open during capture: it is captured like any other visible window; only the notch overlay is hidden.

## 15. Security and privacy

- Screenshots may contain secrets. Files stay local, under app data, with `0600`/`0700` permissions.
- No network upload, clipboard write, or logging of file contents in v1.
- The future relay must add explicit consent and encryption; this design does not imply sync.
- Asset protocol is restricted to the two shelf/capture directories.
- Path validation rejects traversal, symlinks, directories, and files outside the picked paths. Use canonicalized paths and compare them to the source path.
- Do not log absolute paths; log counts, uuids, and error categories.

## 16. Testing and verification

Automated:

```bash
cd /home/ghifari/kurobar-sync && cargo test --workspace --offline
cd /home/ghifari/kurobar-ui && npm run check && npm test
cd /home/ghifari/kurobar-core && npm run check && npm run build
cd /home/ghifari/kurobar-core && cargo test --manifest-path src-tauri/Cargo.toml --offline
```

Manual on X11:

- Hotkey → overlay → select → preview → Save → badge → shelf.
- Discard → Undo → preview; discard → timeout → buffer gone.
- Drag one file and multiple files from idle; drop; shelf shows new items.
- Drag from media (music playing) into the drop card; after drop, shelf; after close, media returns.
- Badge visible when a next-reminder label is present, and in media.
- Invalid batch (folder, oversized, over count) leaves the shelf unchanged and shows the reason.
- Remove one item and clear all; files disappear from disk.
- Mini mode: hotkey capture works; drag and badge do not.
- Task banner showing: `Ctrl+Alt+S` and drag are ignored; the reminder is not lost.
- OS volume/caps-lock peek and AI-quota alert do not replace an open preview or shelf.
- Background click in preview/shelf does not open expanded.
- Keyboard: focus ring, Tab, Enter, Esc; focus restored after close.
- Due reminder arrives during preview/shelf and appears after close.
- Restart: shelf persists; stale buffer is gone; orphan files are cleaned.
- Full shelf: Save disabled; drop rejected.
- Capture contains no notch; an open Hub is captured as visible.

Windows and multi-monitor are required before shipping: build, capture, overlay bounds, DPI mapping, drag, and focus. If multi-monitor hardware is unavailable, record it as an explicit known gap rather than claiming support.

## 17. Rollout

1. `kurobar-sync`: add the table, store functions, and tests. Push first; core depends on it.
2. `kurobar-ui`: add states/components/tests; tag `v0.5.0`; push tag.
3. `kurobar-core`: bump the tarball, implement backend/frontend, verify, push after `kurobar-sync`.
4. `kurobar-landing`: mirror geometry if needed.

Do not push `kurobar-core` before `kurobar-sync`.

## 18. Decisions left to the builder

- Exact thumbnail encoding and category mapping; PNG is fine.
- Exact error copy, following the existing Settings/Reminders voice.
- Overlay `overlay_ready` fallback timing and whether to fade the overlay in.
- Windows-specific focus and DPI details, verified during implementation.
- Whether to add a Copy action later. It is explicitly out of v1.
- Whether the landing’s state map needs the new entries or only the existing ones.
