# Local Shelf & Capture Closure

Status: draft for approval
Date: 2026-12-15
Repos: `kurobar-core`, `kurobar-ui` (tarball release). `kurobar-sync` and `kurobar-relay` are untouched.

## 1. Intent

Close the screenshot and shelf loop on the desktop before starting any
relay or mobile sync work. Today a file can enter the shelf (screenshot or
drag-and-drop) and be removed, but it cannot leave the shelf except by
deleting it. Several lifecycle paths are also racy, and capture coordinates
mix physical and logical pixels on scaled displays.

This pass adds one exit action — **Save a copy…** — and hardens the
existing screenshot, drop, shelf, and removal flows. It does not add a new
utility, a new tool tab, or a second hotkey.

## 2. Why now

- The original shelf spec deliberately deferred export, leaving "Save to
  shelf" as a dead end.
- Final review left concrete lifecycle gaps: double-click Save, discard
  races, stale drop validation, file/DB delete ordering, and long DB lock
  holds during large file copies.
- Capture uses `screenshots 0.8.10`, whose Windows and X11 area capture
  multiplies coordinates by `scale_factor`; Tauri supplies physical pixels.
  Scaled displays can therefore crop the wrong area. The overlay also lacks
  pointer capture, and a failed shortcut registration is only printed to
  stderr.
- Relay to mobile is a separate project blocked on protocol/relay file
  storage and mobile UI; it is out of scope here.

## 3. Goals

1. A shelf row exposes **Save a copy…**: a native save dialog, sensible
   default directory and filename, safe copy, item kept in the shelf.
2. Export never blocks or closes the shelf because the dialog steals focus
   or the pointer leaves the notch.
3. Shelf/capture lifecycle is race-safe:
   - DB first, files best-effort second for remove/clear.
   - Save and discard have busy state and stale-response guards.
   - Drop validation ignores stale async responses.
   - Large copies no longer hold the global SQLite mutex.
   - Preview image cannot be served from a stale cache across captures.
   - Capture buffer is created with restrictive permissions.
   - Empty shelf auto-collapses; missing files are pruned when detected.
4. Capture is correct in physical pixels on Linux X11 and Windows,
   without a second scale-factor multiplication.
5. Selection overlay keeps the drag when the pointer leaves the window
   (pointer capture) and recovers on pointer cancel/blur.
6. A failed global shortcut registration is visible to the user once, not
   only in stderr.
7. Verification is documented honestly: live X11 checks performed, UI/Rust
   tests added, and any platform that cannot be live-tested recorded as a
   known gap rather than claimed working.

## 4. Non-goals

- Relay, cloud upload, or `kurobar-mobile` shelf sync.
- TTL/auto-expiry, silent eviction, or changing the 20 items / 1 GB / 512 MB
  limits.
- Export all, ZIP export, drag-out to a file manager, copy-to-clipboard,
  "open in folder", or opening the file from the shelf.
- Screenshot annotation, OCR, window capture, scrolling capture, video.
- Wayland-specific capture or dropping X11 support.
- Tabs or buttons in the expanded panel; changes to mini mode; a second
  global hotkey.
- Changing notes, reminders, media, AI usage, or sync behavior.
- Changing `NOTCH_GEOMETRY`.

## 5. Anti-goals

- Clicking **Save a copy…** must never remove or modify the shelf item.
- A canceled or failed export must leave the shelf open and usable.
- A failed discard must never lose the pending screenshot buffer.
- A failed/overwritten export must never corrupt an existing destination
  file; write to a temp file in the destination directory first.
- Never hold the SQLite mutex across a file copy, thumbnail, or dialog.
- Never log absolute user file paths or file contents.
- Do not claim Windows/multi-monitor verified without a live run.

## 6. Constraints and invariants

- Tauri window stays fixed at 560×284 with click-through input mask; only
  DOM `NotchShell` transitions and the existing shell states change.
- `kurobar-ui` changes land in that repo, are tested there, tagged, and
  consumed via the tarball URL in `kurobar-core/package.json`.
- `focusable` stays false except while an interactive utility needs it;
  focus release uses the existing `release_notch_focus` path.
- Shelf assets stay under `data_dir/shelf`; capture buffer under
  `data_dir/capture`; both remain scoped for the asset protocol.
- Work directly on `main` in both repos (existing project decision). No new
  CI/formatter. Run `svelte-check`, Vitest (`kurobar-ui`), `cargo test`, and
  the production build manually.
- Network is available to fetch the new crates (`tauri-plugin-dialog`, and
  `xcb` if it is not already a direct dependency); after fetching, offline
  cargo builds/tests must still work.

## 7. Approaches considered

### 7.1 Getting files out of the shelf

- **A. Per-item "Save a copy…" with a native save dialog (chosen).**
  - Adds `tauri-plugin-dialog` and one row action. User picks destination,
    sees overwrite confirmation from the OS, and can save anywhere writable.
  - Cost: one extra dependency and icon; slightly slower than one click.
- **B. One-click export to a fixed folder** (`~/Pictures/KuroBar`,
  `~/Downloads/KuroBar`) with a toast.
  - Faster and very notch-like, no dialog.
  - Hidden destination causes "where did it go?" confusion; collisions and
    reserved names must be handled silently; user cannot choose a folder.
- **C. Drag out of the shelf to a file manager.**
  - Most natural physically, but native drag-out from a WebView is
    platform-specific and high-risk; rejected for this pass.

Chosen: **A**, because it closes the loop with an explicit destination and
standard overwrite/name safety while keeping one action per row. Exporting
does not delete the shelf item.

### 7.2 Capture pixels

- **A. Keep `screenshots` and compensate per-OS for `scale_factor`.**
  - Smallest diff, but the crate has inconsistent coordinate rules across
    X11/Windows and calls `capture_area_ignore_area_check` only on Windows;
    compensating relies on fragile display-info behavior.
- **B. Platform physical-pixel backends, remove `screenshots` (chosen).**
  - Linux X11: XCB `GetImage` on the root window at Tauri's physical work
    rectangle. Windows: GDI `BitBlt` from the desktop DC at the physical
    virtual-screen work rectangle. Tauri monitors already provide physical
    rects and scale.
  - Cost: a small platform module and Windows code that cannot be compiled
    or live-tested on this Linux machine; it removes the crate's
    future-incompat warning and a whole coordinate space.
- **C. Switch to `xcap` or portal/PipeWire.**
  - Previously rejected: PipeWire dev headers on X11, and Wayland is out of
    scope.

Chosen: **B**.

### 7.3 Shelf concurrency

- **A. Dedicated shelf operation lock, DB mutex only for short DB work
  (chosen).**
  - All shelf mutations serialize on one `Arc<Mutex<()>>`; file IO and
    thumbnails happen outside the DB mutex. Notes, reminders, and sync keep
    using the DB while a large copy runs.
- **B. Keep the DB mutex across copies.**
  - Simplest, but a 512 MB copy stalls the sync loop and storage commands.
- **C. Optimistic DB reservations.**
  - More complex state/cleanup for a single desktop instance; unnecessary.

Chosen: **A**.

## 8. Design

### 8.1 Shelf export — "Save a copy…"

#### Flow

1. User clicks the export control on one shelf row.
2. Frontend guards against re-entry (`exportingUuid` set), shows a busy
   state, and invokes `shelf_export_item(uuid)`.
3. Rust reads the item (short DB lock) to compute the default filename and
   directory, then opens a native save dialog with that default name and
   starting directory.
4. If the dialog is canceled: return `{ saved: false }`. Shelf stays open
   and focused.
5. If a destination is chosen: acquire the shelf operation lock, re-read
   the item and source path, reject destinations inside `data_dir/shelf` or
   `data_dir/capture`, copy the stored file to a temp file in the
   destination directory, replace the destination safely, and return
   `{ saved: true, file_name }`. The source and DB row are untouched.
6. Frontend clears busy, shows a short neutral status "Saved a copy" for
   about 2.5 s, refetches the shelf if the item was found missing, and
   restores focus to the shelf. Errors show in the existing shelf error line
   and keep the shelf open.

#### Dialog and default path

- Add `tauri-plugin-dialog = "2"` and initialize it in the Tauri builder. The
  dialog is opened from the Rust command with its non-blocking save-file API
  (never a blocking GTK/Win32 call on the webview main thread); no JS dialog
  package or capability is required.
- Default directory:
  - `kind == "screenshot"`: Tauri `picture_dir()`, then `download_dir()`,
    then `home_dir()`.
  - `kind == "file"`: `download_dir()`, then `home_dir()`.
  - If the resolved directory does not exist, fall back to the next one.
- Default filename is the sanitized `display_name`:
  - Replace `<>:"/\|?*` and control characters with `_`.
  - Trim trailing dots/spaces; empty, `.` or `..` becomes `file`.
  - Prefix `_` for Windows reserved base names (`CON`, `PRN`, `AUX`, `NUL`,
    `COM1`–`COM9`, `LPT1`–`LPT9`, case-insensitive, stem before the first
    dot).
  - Truncate to at most 120 characters preserving the extension when
    possible.
  - Keep the user's exact dialog-chosen name; do not force or strip an
    extension.

#### Copy safety

- Destination is chosen by the OS dialog; the user may overwrite an existing
  file after the dialog's own confirmation.
- Write to a hidden temp file in the destination directory
  (`.<name>.<uuid>.part`, created with `create_new`), stream-copy, flush,
  then replace the destination:
  - Unix: `rename`, which atomically replaces an existing file.
  - Windows: `MoveFileExW(..., MOVEFILE_REPLACE_EXISTING)` (add the needed
    `windows` crate feature) or an equivalent replace; never truncate the
    destination before the temp copy is complete.
- Clean up the temp file on any error. Preserve the shelf item privacy
  posture: on Unix set the exported copy to `0600`.
- Reject a destination whose parent is under the app's `shelf/` or
  `capture/` directory ("Choose a folder outside KuroBar.").
- Missing source file: delete the DB row (DB-first) and return "That file
  is missing from the shelf." so the frontend refetch removes it.
- Do not return or log the full destination path; return only whether it
  saved and the final file name for status copy.

#### Shelf UI

Add an export icon button per row, immediately before remove. Add a new
`export` SVG icon to `kurobar-ui` (tray/arrow-out style matching existing
stroke icons). Icon-only button with title "Save a copy…" and
`aria-label="Save a copy of {display_name}"`. A busy state disables row
export/remove, Clear, and Close while a dialog/copy is active.

```text
┌──────────────────────────────────────┐
│ Shelf · 3 items              Clear   │
│ [thumb] shot-2026-12-14.png  1.4 MB  │
│                                  [⤓] [×]│
│ [icon]  report.pdf            820 KB │
│                                  [⤓] [×]│
│ 3 items · 3.2 MB of 1 GB             │
└──────────────────────────────────────┘
```

- While exporting: export button shows disabled state; other row actions
  disabled. No spinner animation is required (avoid new motion).
- On success, show "Saved a copy" in a neutral inline status line for
  2.5 s. On error, reuse the shelf error line. Keep status/error in the
  existing message slot so the layout does not jump permanently.

#### Focus and dialog interaction

- The native dialog steals OS focus and the pointer leaves the notch. While
  `exportingUuid` is set:
  - `pauseCollapse` on `NotchShell` is true;
  - `handleWindowBlur` does not close the shelf;
  - `Esc`, close, drag-drop, and remove/clear actions are ignored/disabled
    in the UI;
  - the shelf remains mounted underneath.
- When the command settles (saved, canceled, or error), clear busy. If the
  shelf is still open, restore notch focusability and focus the shelf close
  button (or the row's export button). Closing via `release_notch_focus`
  still returns focus to the previous app.

### 8.2 Shelf and capture lifecycle

#### Operation lock and DB-first deletion

- `ShelfState` gains an `Arc<Mutex<()>>` operation lock. Invariant: always
  acquire the shelf op lock before the DB mutex, never the reverse.
- `add_files`:
  1. Acquire op lock; short DB read for stats.
  2. Validate paths/metadata and copy to `.part` + build thumbnails outside
     DB lock (same atomic batch behavior as today).
  3. Lock DB, re-check limits, insert rows in one transaction, unlock.
  4. On any failure remove copied files/thumbs as today.
- `save_capture`:
  1. Acquire op lock; short DB check for limits.
  2. Copy buffer + make thumbnail outside DB lock.
  3. Lock DB, re-check limits, insert row; on failure remove dest/thumb and
     keep buffer; on success remove buffer.
- `export` holds the op lock only during the post-dialog copy.
- `remove_item`: delete the DB row first (single atomic DELETE), then
  best-effort remove file and thumb outside DB lock. A filesystem cleanup
  error is logged and not surfaced as a failed removal; startup `reconcile`
  sweeps orphans.
- `clear`: clear rows in DB first, then best-effort remove the shelf
  directory and recreate dirs. Cleanup failure is logged, still returns Ok;
  startup reconcile cleans leftovers. Capture buffer is untouched.

#### Save / discard state machine

- Add `captureSaving` and `captureDiscarding` booleans.
- `handleSaveCapture`: return early if saving/discarding or no item; set
  saving; invoke; on error keep preview with "Couldn't save — try again.";
  on success `returnToResting()`; clear saving on all exits.
- `handleDiscardCapture` and Esc are ignored while saving/discarding. Esc
  while previewing also calls the discard path.
- Discard timer: clear existing timer, start a 5 s timer that starts
  `finishDiscard()`.
- `finishDiscard`:
  - Clear timer; if already discarding, return.
  - Set discarding; invoke `shelf_discard_capture`; on success call
    `returnToResting()` only if the discard is still the active action;
    on failure stay in `discarded`, clear timeout, and show "Couldn't
    discard — Esc to retry." in the card; Undo remains available.
  - `handleUndoDiscard` is ignored while discarding; on Undo clear timer,
    clear discard error, return to preview.
- `CapturePreview` uses `saving` as a busy prop for both modes:
  - preview: Save label becomes "Saving…", both buttons disabled when busy;
  - discarded: Undo disabled when busy; when `error` is set in discarded
    mode show it in place of "You can still bring it back.".
- Return to resting always clears pending timers, capture error, and busy
  flags.

#### Drop validation

- Keep a monotonically increasing `dropValidationSeq`; entering/leaving/
  dropping increments it. `validateDrop(paths, seq)` only applies a result
  when the response seq matches the current seq and the card is still in
  drop mode. Errors use the same guard.

#### Empty shelf and missing rows

- If the shelf is opened and has zero items (e.g., after a prune), show the
  empty state and auto-close after 2 s, cancelling the timer if items appear
  or the shelf closes.
- Removing the last item and Clear still close immediately.
- Export of a missing source row prunes it in the backend; frontend
  refetches after every export result so the row disappears.

#### Preview image cache

- Include the capture generation in `CaptureReady`. Preview image URL uses
  `captureUrl(path)` plus `?v=<generation>` so two consecutive captures of
  `capture/buffer.png` cannot show a cached old image. Verify this works
  through Tauri's asset protocol in the live check; if the protocol rejects
  the query, switch the buffer to a per-generation filename (e.g.
  `buffer-<generation>.png`) with cleanup, keeping the same user-facing
  behavior.

#### Buffer permissions

- After writing the capture buffer, set `0600` on Unix (reuse/expose the
  shelf file-mode helper). Window/menu permissions are unchanged.

### 8.3 Capture backend and overlay

#### Physical-pixel capture

- Remove the `screenshots` dependency. Resolve the target monitor from
  Tauri's `available_monitors` using the physical cursor position (fallback
  to current/primary monitor). Use the monitor's physical `work_area` rect
  as both the capture rectangle and the overlay window's
  position/size (already physical).
- Backends:
  - **Linux X11** (`#[cfg(target_os = "linux")]`): direct XCB `GetImage` from
    the root window at the physical work rect, convert to RGBA. Add `xcb`
    as a direct Linux dependency (already present transitively in the lock
    file). Return a clear error when no X11 display is available.
  - **Windows** (`#[cfg(target_os = "windows")]`): Win32 GDI capture from the
    desktop DC (`GetDC(None)`) at the physical virtual-screen work rect via
    `BitBlt` into a top-down 32-bit DIB, convert BGRA to RGBA. Use the
    existing `windows` crate `Win32_Graphics_Gdi` bindings; add only the
    features actually needed (e.g. `Win32_Storage_FileSystem` for export
    replace).
  - Other targets return "Screen capture is not supported on this platform."
- Factor pure helpers for testability: monitor-under-cursor selection, work
  rect clamping/cropping, and pixel format conversion. Keep PNG encoding
  and `image::open`/crop work in `spawn_blocking` as today.
- Overlay selection continues to scale from CSS viewport to the physical
  work image through `physicalRect`; because the overlay window is created
  at physical work size and position, DPR no longer enters capture
  coordinates.

#### Overlay pointer capture

- Switch `CaptureOverlay` drag handling to pointer events:
  - On left pointer down, call `setPointerCapture(pointerId)` (guarded for
    test environments that lack it), start selection, prevent default.
  - On pointer move/up (on the root or window), update/finish as today.
  - On `pointercancel`, `lostpointercapture`, or window blur: stop dragging
    and clear the selection, stay open for a new drag.
  - Release capture on pointer up/cancel/unmount; right-click/Esc still
    cancel the capture.
- Existing mouse-based tests may keep working through compatibility or be
  updated to pointer events; add a drag-outside-window/cancel test and
  pointer-capture assertions.

#### Shortcut registration feedback

- Store shortcut registration results in a managed state when registering
  `ctrl+alt+space` and `ctrl+alt+s` (both currently log only on failure).
- Add a `shortcut_status` command returning which shortcuts failed.
- On mount, the frontend queries it once. If a registration failed, show a
  transient peek for 3 s in a resting state:
  - screenshot failed: label "Screenshot shortcut unavailable", value
    "Ctrl+Alt+S in use";
  - notch hotkey failed: label "Notch shortcut unavailable", value
    "Ctrl+Alt+Space in use".
  If both fail, show the screenshot notice first (or a combined "2
  shortcuts unavailable" with the screenshot mention); keep it one notice.
  Do not persist a dismissal.

### 8.4 `kurobar-ui` release

Changes in `kurobar-ui`, released as the next tag (`v0.5.3`):

- `ShelfPanel`: new `onExport`, `exportingUuid`/busy and `status` props;
  export button with new icon; disabled states; tests.
- `CapturePreview`: saving label/disabled behavior; discarded error line;
  tests.
- `CaptureOverlay`: pointer capture/cancel robustness; tests.
- New export icon asset and `Icon` registration.

`kurobar-core/package.json` bumps the tarball URL to `v0.5.3`, then
`npm install` refreshes the lockfile/node_modules. `kurobar-sync` and
`kurobar-landing` need no changes (geometry unchanged). Pushing the UI tag
and any core push follow the existing approval checkpoint; do not push core
without explicit approval.

## 9. Error copy (UI stays English)

- Export status: `Saved a copy`
- Export failures: from command, e.g. `Couldn't save a copy.`,
  `That file is missing from the shelf.`,
  `Choose a folder outside KuroBar.`
- Export save failure in shelf: show backend message in the shelf error
  line.
- Save capture failure: `Couldn't save — try again.` (existing)
- Discard failure: `Couldn't discard — Esc to retry.`
- Shortcut notices as in 8.3.

## 10. Verification

### Automated

- `kurobar-ui`: `npm run check`, `npm test`:
  - ShelfPanel renders export action, emits correct uuid, disabled while
    busy, shows status and error.
  - CapturePreview saving disables both actions/label; discarded error
    shows and Undo disabled while busy.
  - CaptureOverlay drag mapping still passes, pointer capture invoked when
    available, pointer cancel/blur clears selection, cancel paths unchanged.
- `kurobar-core`: `npm run check`, `npm run build`,
  `cargo test --manifest-path src-tauri/Cargo.toml --offline`:
  - Export filename sanitization (invalid chars, reserved names, empty,
    trailing dots/spaces, Unicode/length, extension preservation).
  - Export copy: content matches, source + DB row preserved, destination
    existing file replaced safely, temp cleaned on error, destination
    inside app data rejected, missing source prunes row.
  - Lock/error invariants: save failure keeps buffer (existing test);
    batch add remains atomic; remove/clear delete rows even when the file is
    already missing; reconcile cleans orphan files/thumbs.
  - Capture pure helpers: monitor selection under cursor (including
    multi-monitor/negative coordinates), rect clamp/crop, pixel conversion;
    `normalize_rect` existing tests.
  - Unix buffer mode test where feasible.
- `cargo build`/tests after adding `tauri-plugin-dialog`/`xcb`; offline works
  once cache is populated.

### Live/manual

On the local Linux X11 single monitor:

1. Capture → preview → Save; then capture again and verify the preview is
   the new image (cache-busting).
2. Open shelf; click Save a copy… on a screenshot and on a dropped file:
   dialog defaults, save to `~/Pictures`/`~/Downloads` (or chosen temp dir),
   verify checksum/content, shelf row unchanged, status shown, focus
   usable. Cancel dialog: shelf stays open, no status error.
3. While dialog is open, move pointer off the notch / blur; shelf must
   remain until dialog closes. Overwrite an existing file and verify only
   the intended file changes; save into a read-only folder shows an error
   and keeps the shelf item.
4. Remove and Clear; verify item gone and no ghost rows (restart check).
5. Double-click Save; button disables, only one item added.
6. Discard → Undo within 5 s; timeout deletes buffer. Simulate discard
   failure if feasible and verify card error/retry/Undo.
7. Drag a file; leave/re-enter quickly with different files; card info
   matches the latest drag. Drop invalid folder/symlink still rejected.
8. Start capture and drag the selection past the work-area edge into the
   panel/taskbar; selection completes or clears without sticking.
9. Trigger a shortcut registration conflict (e.g. another client grabbing
   `Ctrl+Alt+S` first) and verify the startup notice; normal shortcut still
   works when free.
10. Empty shelf auto-collapse after 2 s when opened empty.

Multi-monitor/DPI and Windows:

- Attempt nested X11 multi-monitor verification (e.g. Xephyr/Xvfb with
  `xrandr --setmonitor`) for monitor-under-cursor and physical rectangle
  mapping; record whether simulated monitors were seen by Tauri.
- Build-check the Windows cfg path if a Windows target/toolchain is
  available; a live Windows scaling test is still required for a verified
  claim. On this Linux host, if Windows hardware is unavailable, update
  README to state the new physical-pixel path is implemented but live
  Windows/DPI verification remains open. Never claim verified from unit
  tests alone.

## 11. Deferred after this pass

- Relay/mobile shelf sync (protocol/relay blob storage, mobile UI/storage,
  retention/TTL, conflicts).
- Drag-out, export all, clipboard copy, open-in-folder.
- Valid-drop accent/pill visual polish, Save/Tab DOM order, image crate
  feature tuning (default features currently also provide non-PNG
  thumbnails), broader App integration test harness.
- Wayland capture.
