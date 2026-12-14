# Local Shelf & Capture Closure Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Close the desktop screenshot/shelf loop by adding native "Save a copy…" export, hardening shelf/capture lifecycle races, and moving capture to physical-pixel backends with pointer capture and shortcut failure feedback.

**Architecture:** `kurobar-ui` gains export/busy/error controls and pointer-safe overlay events, released as `v0.5.3`. `kurobar-core` serializes shelf mutations with a dedicated op lock (short DB locks), adds an export submodule around `tauri-plugin-dialog`, replaces `screenshots` with X11 XCB / Windows GDI capture, and wires lifecycle guards in `App.svelte`. `kurobar-sync`, `kurobar-relay`, and `kurobar-landing` are untouched.

**Tech Stack:** Tauri v2, Rust (rusqlite, xcb on Linux X11, windows GDI on Windows, tauri-plugin-dialog), Svelte 5 / TypeScript, Vitest, cargo test.

**Spec:** `docs/superpowers/specs/2026-12-15-local-shelf-capture-closure-design.md`

## Global Constraints

- Tauri window stays fixed `560×284`, transparent, undecorated, always-on-top; only DOM `NotchShell` changes. No `NOTCH_GEOMETRY` changes.
- `focusable = false` except interactive utility states; field/OS focus release uses `release_notch_focus`.
- No relay/mobile sync, no TTL/eviction, no drag-out/export-all/clipboard/open-folder, no expanded-panel buttons, no mini-mode drop target, no Wayland work.
- Shelf limits remain 20 items, `1_073_741_824` bytes total, `512 * 1024 * 1024` bytes/file, 10 files/drop.
- Exact timing/copy values: discard undo 5 s; empty shelf auto-close 2 s; export status 2.5 s; shortcut notice 3 s; export filename max 120 chars; exported copy `0600` on Unix.
- `kurobar-ui` must be released as tag `v0.5.3` and pinned by tarball URL in `kurobar-core/package.json`.
- Never push `kurobar-core` without explicit user approval; ask if UI tag push needs approval before running it.
- Work directly on `main`; conventional commits with scope; no new CI/formatter. Run `svelte-check`, Vitest (`kurobar-ui`), `cargo test`, and production build manually.
- Network is available to fetch `tauri-plugin-dialog = "2"` and `xcb = "1"`; after fetching, offline cargo tests/builds must work.
- No absolute user file paths or file contents in logs.

## Review Focus

1. Export names with path separators, illegal/reserved/very long/Unicode names: must stay inside the chosen folder, remain usable, and preserve the extension — Task 5 `sanitize_export_name` tests.
2. Existing destination/read-only destination/failed copy: must not corrupt the destination or leave `.part` files — Task 5 `export_item_to` replace/error tests.
3. Missing shelf source or destination inside KuroBar data dirs: must prune the missing row or reject the destination without deleting valid items — Task 5 `export_item_to` tests.
4. Scaled/multi-monitor/negative-coordinate monitors and pointer leaving the overlay mid-drag: must capture the right monitor and never leave a stuck selection — Task 3 `monitor_under_cursor`/`bgrx_to_rgba` tests, Task 2 pointercancel/blur tests.
5. Double-click Save, discard timer/Undo race, failed discard, stale drop validation, and dialog-triggered blur/leave: must not duplicate saves, lose the buffer, show wrong drop metadata, or collapse the shelf — Task 1 busy/status tests, Task 2 busy/discarded-error tests, Task 8 guards + manual checks.

---

### Task 1: `kurobar-ui` ShelfPanel export action

**Files:**
- Create: `/home/ghifari/kurobar-ui/src/assets/icons/export.svg`
- Modify: `/home/ghifari/kurobar-ui/src/components/Icon.svelte`
- Modify: `/home/ghifari/kurobar-ui/src/components/ShelfPanel.svelte`
- Test: `/home/ghifari/kurobar-ui/src/components/ShelfPanel.test.ts`

**Interfaces:**
- Consumes: existing `ShelfRow`, `ShelfStatsView`, `Icon`.
- Produces: `ShelfPanel` props `status?: string`, `exportingUuid?: string | null`, `onExport: (uuid: string) => void`; `IconName` includes `"export"`.

- [ ] **Step 1: Add failing ShelfPanel tests**

Update every existing `render(ShelfPanel, ...)` call to pass `onExport: vi.fn()`. Add tests asserting:
- clicking `getByRole("button", { name: "Save a copy of report.pdf" })` calls `onExport("b")`;
- with `exportingUuid: "a"`, buttons `Save a copy of report.pdf`, `Remove report.pdf`, `Clear all`, `Close shelf` are disabled;
- `status: "Saved a copy"` renders that text; `error` text renders when set (existing error behavior preserved).

Run: `cd /home/ghifari/kurobar-ui && npx vitest run src/components/ShelfPanel.test.ts`
Expected: FAIL (missing `onExport` prop / button).

- [ ] **Step 2: Implement export button, icon, status, and busy states**

Add `export.svg` using the existing 24×24 stroke style (`stroke="currentColor"`, width `1.8`, round caps) with a tray-and-out-arrow glyph. Import/register it as `export` in `Icon.svelte`.

In `ShelfPanel.svelte`:
- Props defaults: `status = ""`, `exportingUuid = null`.
- `const busy = $derived(exportingUuid !== null);` (`exportingUuid` may be undefined from old callers only if default handles; type is `string | null | undefined` or default null; type it as `string | null` with default `null`).
- Each row adds a 24×24 export button immediately before remove:
  - `aria-label={`Save a copy of ${item.display_name}`}`, `title="Save a copy…"`, `onclick={() => onExport(item.uuid)}`, `disabled={busy}`, `Icon name="export" size={13}`.
- Disable Clear all/Confirm clear/Cancel/Close and row remove/export buttons while `busy`.
- Render `error` first, else `status` in a neutral `.status` line (`color: var(--ink-dim)`); do not show both.
- Add `:disabled { opacity: 0.45; cursor: default; }` to button styles; keep hover rules guarded by `:not(:disabled)`.

- [ ] **Step 3: Verify and commit**

Run: `cd /home/ghifari/kurobar-ui && npx vitest run src/components/ShelfPanel.test.ts && npm run check`
Expected: PASS, 0 errors/warnings.

```bash
cd /home/ghifari/kurobar-ui
git add src/assets/icons/export.svg src/components/Icon.svelte src/components/ShelfPanel.svelte src/components/ShelfPanel.test.ts
git commit -m "feat(ui): add shelf save-a-copy action"
```

---

### Task 2: `kurobar-ui` capture controls, pointer capture, and v0.5.3

**Files:**
- Modify: `/home/ghifari/kurobar-ui/src/components/CapturePreview.svelte`
- Test: `/home/ghifari/kurobar-ui/src/components/CapturePreview.test.ts`
- Modify: `/home/ghifari/kurobar-ui/src/components/CaptureOverlay.svelte`
- Test: `/home/ghifari/kurobar-ui/src/components/CaptureOverlay.test.ts`
- Modify: `/home/ghifari/kurobar-ui/src/core/types.ts`
- Modify: `/home/ghifari/kurobar-ui/package.json`

**Interfaces:**
- Consumes: existing `CapturePreview` props including `saving`; existing `CaptureOverlay` props.
- Produces: `CaptureReadyPayload.generation: number`; `CapturePreview` uses `saving` as busy for preview and discarded modes; `CaptureOverlay` uses pointer events with capture.

- [ ] **Step 1: Add failing UI tests**

In `CapturePreview.test.ts`, add:
- `saving: true` in preview makes the primary button accessible name `"Saving…"`, disables it and `Discard`.
- `mode: "discarded"`, `error: "Couldn't discard — Esc to retry."`, `saving: true`: shows the error text and disables `Undo`.

In `CaptureOverlay.test.ts`, replace mouse-drag test events with pointer events (`fireEvent.pointerDown/Move/Up(root, ...)` with `pointerId`, `clientX`, `clientY`) and stub `setPointerCapture`/`releasePointerCapture` on the root element. Add:
- drag 10,20 → 110,70 maps to `{ x: 20, y: 40, width: 200, height: 100 }` and calls `setPointerCapture(1)`;
- after `pointerDown`/`pointerMove`, `pointerCancel` clears the selection and does not call `onFinish`; a later drag still finishes correctly;
- `window` blur while dragging clears selection and does not call `onFinish`.

Run: `cd /home/ghifari/kurobar-ui && npx vitest run src/components/CapturePreview.test.ts src/components/CaptureOverlay.test.ts`
Expected: FAIL on new assertions.

- [ ] **Step 2: Implement CapturePreview and CaptureOverlay changes**

`CapturePreview.svelte`:
- Preview primary label: `saving ? "Saving…" : error ? "Try again" : "Save to shelf"`.
- Discard button disabled while `saving` (existing).
- In discarded mode, `Undo` disabled while `saving`; meta line shows `error || "You can still bring it back."` with error styling when error is non-empty.

`CaptureOverlay.svelte`:
- Replace mousedown/mousemove/mouseup/window-listener logic with pointer handlers on the root: `onpointerdown`, `onpointermove`, `onpointerup`, `onpointercancel`, `onlostpointercapture`; keep keydown/contextmenu.
- On left `pointerdown`: `preventDefault`, store `pointerId`, call `root.setPointerCapture(id)` inside a `typeof root.setPointerCapture === "function"` + `try/catch` guard, start selection.
- Move/update only while dragging for the active pointer id; on pointerup compute `physicalRect`, clear dragging/capture, call `onFinish` when valid else clear selection.
- `pointercancel`, `lostpointercapture` while dragging, and `window` blur call `cancelDrag()` (stop dragging, clear selection, release capture if held) and leave the overlay open. Clean up the blur listener/release capture on destroy.

`types.ts`: add `generation: number;` to `CaptureReadyPayload`.

- [ ] **Step 3: Run checks and release tag**

Run: `cd /home/ghifari/kurobar-ui && npm run check && npm test`
Expected: 0 errors/warnings; all tests pass.

Bump `package.json` `"version"` to `"0.5.3"`. Commit and tag:

```bash
cd /home/ghifari/kurobar-ui
git add src/components/CapturePreview.svelte src/components/CapturePreview.test.ts src/components/CaptureOverlay.svelte src/components/CaptureOverlay.test.ts src/core/types.ts package.json
git commit -m "feat(ui): harden capture preview and overlay drag"
git tag v0.5.3
```

Tag push is required before Task 7 `npm install`; do it in Task 7 (ask if push requires approval).

---

### Task 3: Core physical-pixel capture backends

**Files:**
- Create: `/home/ghifari/kurobar-core/src-tauri/src/capture/grab.rs`
- Modify: `/home/ghifari/kurobar-core/src-tauri/src/capture/mod.rs`
- Modify: `/home/ghifari/kurobar-core/src-tauri/src/shelf/mod.rs` (make `set_file_mode` `pub(crate)`)
- Modify: `/home/ghifari/kurobar-core/src-tauri/Cargo.toml`
- Modify: `/home/ghifari/kurobar-core/src-tauri/Cargo.lock` (via cargo)

**Interfaces:**
- Produces:
  - `grab::monitor_under_cursor(cursor_x: i32, cursor_y: i32, bounds: &[CaptureRect]) -> Option<usize>`
  - `grab::capture_region(region: CaptureRect) -> Result<image::RgbaImage, String>` (cfg Linux X11 / Windows GDI / unsupported)
  - `grab::bgrx_to_rgba(bytes: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String>`
  - `CaptureReady.generation: u64`
  - `pub(crate) fn shelf::set_file_mode(path: &Path)`
- Consumes: existing `CaptureRect`, `PendingCapture`, `capture_start`, `capture_finish`, `capture_buffer`.

- [ ] **Step 1: Write failing grab tests and capture mode test**

Create `capture/grab.rs` with unit tests (and `mod grab;` in `capture/mod.rs`):
```rust
#[test]
fn monitor_under_cursor_handles_multi_monitor_and_negative_origins() {
    let bounds = [
        CaptureRect { x: 0, y: 0, width: 1920, height: 1080 },
        CaptureRect { x: -1280, y: 0, width: 1280, height: 1024 },
    ];
    assert_eq!(monitor_under_cursor(10, 10, &bounds), Some(0));
    assert_eq!(monitor_under_cursor(-10, 10, &bounds), Some(1));
    assert_eq!(monitor_under_cursor(1920, 0, &bounds), None);
    assert_eq!(monitor_under_cursor(-1280, 1024, &bounds), None);
}

#[test]
fn bgrx_to_rgba_converts_and_validates_length() {
    assert_eq!(
        bgrx_to_rgba(&[1, 2, 3, 4, 5, 6, 7, 8], 2, 1).unwrap(),
        vec![3, 2, 1, 255, 7, 6, 5, 255]
    );
    assert!(bgrx_to_rgba(&[0; 3], 1, 1).is_err());
}
```
In `capture/mod.rs` tests add a Unix test creating a temp file, calling `crate::shelf::set_file_mode(&path)`, and asserting `mode & 0o777 == 0o600`.

Run: `cargo test --manifest-path /home/ghifari/kurobar-core/src-tauri/Cargo.toml --offline grab::tests`
Expected: FAIL (functions/module not implemented).

- [ ] **Step 2: Implement `grab.rs` and wire `capture_start`**

`grab.rs`:
- `monitor_under_cursor` checks `cursor_x >= x && cursor_x < x + width as i32` and same for y (use i64 arithmetic to avoid overflow).
- `bgrx_to_rgba` checks `bytes.len() == width * height * 4` (checked arithmetic) and converts each `[B,G,R,X]` to `[R,G,B,255]`.
- Linux X11 `capture_region`: `xcb::Connection::connect(None)`, root screen, `GetImage` (`ZPixmap`, root window, `x as i16`, `y as i16`, `width as u16`, `height as u16`, `plane_mask: u32::MAX`), check pixmap format depth 24/32 with 32 bits per pixel and `bit_order == ImageOrder::LsbFirst`, call `bgrx_to_rgba(reply.data(), width, height)`, `RgbaImage::from_raw`; errors for unsupported depth/format. Mirror the proven xorg request shape from the removed crate but do **not** multiply by any scale factor.
- Windows GDI `capture_region`: `GetDC(None)` desktop DC, compatible DC, top-down 32-bit `CreateDIBSection` (`biHeight = -(height as i32)`, `BI_RGB`), `BitBlt` at the region's physical virtual-screen coordinates, copy bits, `bgrx_to_rgba`, clean up all GDI objects on every exit path, return `Err` on any Windows API failure. Use existing `windows` GDI bindings; add only necessary windows crate features if required.
- Unsupported targets return `"Screen capture is not supported on this platform."`.

`capture/mod.rs`:
- Remove `use screenshots::Screen;` and all `Screen` use.
- Build monitor bounds `CaptureRect`s from `available_monitors`; select index with `grab::monitor_under_cursor(cursor_x, cursor_y, &bounds)`; use that monitor, else `current_monitor()` fallback.
- Compute work rect from `monitor.work_area()` physical position/size. In `spawn_blocking`, call `grab::capture_region(work_rect)`, save `capture/buffer.png`, call `crate::shelf::set_file_mode(&path)` (make it `pub(crate)`), return work rect + path.
- Keep overlay positioning/sizing in physical work-rect coordinates.
- Add `generation: u64` to `CaptureReady`; in `capture_finish` capture `pending.generation` before moving into blocking closure and include it in `CaptureReady`.

`Cargo.toml`: remove `screenshots = "0.8.10"`; under `[target.'cfg(target_os = "linux")'.dependencies]` add `xcb = "1"`.

Run online once to fetch/update the lockfile:
```bash
cargo fetch --manifest-path /home/ghifari/kurobar-core/src-tauri/Cargo.toml
```
Then run: `cargo test --manifest-path /home/ghifari/kurobar-core/src-tauri/Cargo.toml --offline`
Expected: PASS (existing 34 + new tests; 1 ignored).

- [ ] **Step 3: Commit**

```bash
cd /home/ghifari/kurobar-core
git add src-tauri/src/capture/grab.rs src-tauri/src/capture/mod.rs src-tauri/src/shelf/mod.rs src-tauri/Cargo.toml src-tauri/Cargo.lock
git commit -m "feat(capture): capture physical pixels on X11 and Windows"
```

---

### Task 4: Shelf operation lock and DB-first deletion

**Files:**
- Modify: `/home/ghifari/kurobar-core/src-tauri/src/shelf/mod.rs`

**Interfaces:**
- Produces:
  - `#[derive(Clone)] pub struct ShelfState { pub data_dir: PathBuf, pub limits: ShelfLimits, pub op_lock: Arc<Mutex<()>> }` and `ShelfState::new` initializing `op_lock`.
  - `fn lock_ops(&self) -> Result<std::sync::MutexGuard<'_, ()>, String>`
  - `pub fn add_files(db: &Mutex<rusqlite::Connection>, shelf: &ShelfState, paths: &[String], now_ts: i64) -> Result<ShelfAddResult, String>`
  - `pub fn save_capture(db: &Mutex<rusqlite::Connection>, shelf: &ShelfState, now_ts: i64) -> Result<ShelfItemView, String>`
  - `pub fn remove_item(db: &Mutex<rusqlite::Connection>, shelf: &ShelfState, uuid: &str) -> Result<(), String>`
  - `pub fn clear(db: &Mutex<rusqlite::Connection>, shelf: &ShelfState) -> Result<(), String>`
  - `reconcile(conn: &mut rusqlite::Connection, shelf: &ShelfState)` unchanged.
- Commands `shelf_add_files`, `shelf_save_capture`, `shelf_remove_item`, `shelf_clear` become async `spawn_blocking` commands using the cloned `Arc<Mutex<Connection>>` and cloned `ShelfState`.

- [ ] **Step 1: Add failing deletion-order tests and update test harness**

Update `TestShelf` so `db` is a `Mutex<Connection>` (or `Arc<Mutex<Connection>>`) and add a helper to lock it; migrate existing tests to lock/unlock around store calls and never hold the guard while calling a shelf function that takes `&Mutex<Connection>`.

Add tests:
- `remove_item_keeps_file_when_row_delete_fails`: create item + file, add SQLite trigger `BEFORE DELETE ON shelf_items` that raises abort; `remove_item(&test.db, &test.shelf, "a")` is `Err`, file still exists, row count 1; drop trigger; remove succeeds and file is gone.
- `clear_keeps_files_when_row_delete_fails`: same trigger; `clear(&test.db, &test.shelf)` is `Err`, file still exists and row remains; drop trigger; clear succeeds, row/file gone.
- `remove_item_removes_row_even_if_file_is_missing`: delete the stored file externally, call `remove_item`, expect `Ok(())` and no row.

Run: `cargo test --manifest-path /home/ghifari/kurobar-core/src-tauri/Cargo.toml --offline shelf::tests`
Expected: FAIL (signatures/tests).

- [ ] **Step 2: Implement operation lock and split DB/file phases**

- Add `op_lock` to `ShelfState`; acquire it first in every shelf mutation/export. Lock order is always `op_lock` then DB mutex; never hold DB mutex while reading/copying/thumbnailing files or removing files.
- `add_files`: op lock → short DB stats read → `validate_batch` → copy `.part`, rename to dest, build thumbnails outside DB lock → lock DB, re-check stats/limits, insert rows transaction → unlock; cleanup copied files on any failure.
- `save_capture`: op lock → short DB limit check → copy buffer + thumbnail outside DB lock → lock DB, re-check limits, insert row → unlock; on failure remove dest/thumb and keep buffer; on success remove buffer.
- `remove_item`: op lock → read item and delete DB row under one short DB lock → unlock → best-effort remove file/thumb (NotFound ignored; other errors logged with `eprintln!`, not returned).
- `clear`: op lock → delete all rows under short DB lock → unlock → best-effort `remove_dir_all(shelf_dir)` and `ensure_dirs` (log cleanup errors; return `ensure_dirs` result).
- Update commands to clone `storage.conn` + `shelf.inner().clone()` and run blocking work via `spawn_blocking`; `reconcile` startup call remains with locked conn.

Run: `cargo test --manifest-path /home/ghifari/kurobar-core/src-tauri/Cargo.toml --offline`
Expected: PASS, all existing + new tests; no deadlocks/hangs.

- [ ] **Step 3: Commit**

```bash
cd /home/ghifari/kurobar-core
git add src-tauri/src/shelf/mod.rs
git commit -m "refactor(shelf): serialize shelf operations and delete rows first"
```

---

### Task 5: Export backend with native save dialog

**Files:**
- Create: `/home/ghifari/kurobar-core/src-tauri/src/shelf/export.rs`
- Modify: `/home/ghifari/kurobar-core/src-tauri/src/shelf/mod.rs` (`mod export;`, export command + type re-export)
- Modify: `/home/ghifari/kurobar-core/src-tauri/src/lib.rs` (plugin init, command registration)
- Modify: `/home/ghifari/kurobar-core/src-tauri/Cargo.toml` + `Cargo.lock`

**Interfaces:**
- Produces:
  - `#[derive(Debug, Clone, Serialize, PartialEq, Eq)] pub struct ShelfExportResult { pub saved: bool, pub file_name: Option<String> }`
  - `export::sanitize_export_name(display_name: &str) -> String`
  - `export::choose_default_dir(kind: &str, picture: Option<PathBuf>, download: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf>`
  - `export::export_item_to(db: &Mutex<Connection>, shelf: &ShelfState, uuid: &str, destination: &Path) -> Result<String, String>`
  - `#[tauri::command] pub async fn shelf::shelf_export_item(app: AppHandle, storage: State<'_, StorageState>, shelf: State<'_, ShelfState>, uuid: String) -> Result<ShelfExportResult, String>`
- Consumes: `ShelfState` op lock, `shelf_dir`, `capture_dir`, store CRUD helpers.
- Dependency: `tauri-plugin-dialog = "2"`; initialize in `lib.rs` via `.plugin(tauri_plugin_dialog::init())`; register `shelf::shelf_export_item` in `invoke_handler!`.

- [ ] **Step 1: Write failing export tests**

In `shelf/export.rs` tests:
- `sanitize_export_name("report: final?.pdf") == "report_ final_.pdf"`;
- `sanitize_export_name("a/b\\c.png") == "a_b_c.png"`;
- `sanitize_export_name("CON.txt") == "_CON.txt"` and `sanitize_export_name("lpt1") == "_lpt1"`;
- `sanitize_export_name("..") == "file"`, `" name... "` trims trailing dots/spaces, empty becomes `"file"`;
- a 200-char Unicode stem + `.png` produces `chars().count() <= 120`, ends with `.png`, and keeps a nonempty stem;
- `choose_default_dir`: screenshot prefers existing `picture`; falls through missing picture to existing `download`/`home`; file prefers existing `download`; returns `None` if none exist;
- `export_item_to`: setup shelf item file with bytes `b"hello"`, existing destination `b"old"`; result returns destination file name; destination bytes `b"hello"`; source file and DB row remain; no `.part` files left; on Unix assert destination mode `& 0o777 == 0o600`;
- missing source file: `Err` contains `"missing"` and row pruned;
- destination inside `shelf_dir` or `capture_dir`: `Err` contains `"outside KuroBar"`; source/row unchanged;
- failed replace (destination path is an existing directory or parent missing): returns `Err`, no temp file left, source/row unchanged;
- unknown uuid returns `"Shelf item not found."`.

Run: `cargo test --manifest-path /home/ghifari/kurobar-core/src-tauri/Cargo.toml --offline export`
Expected: FAIL (module/functions absent).

Implementation rules to pin:
- Sanitize: replace `<>:"/\|?*` and control chars with `_`; trim trailing dots/spaces; empty/`.`/`..` → `file`; Windows reserved stems (`CON`, `PRN`, `AUX`, `NUL`, `COM1-9`, `LPT1-9`, case-insensitive before first dot) get `_` prefix; truncate by `chars()` to 120 preserving extension when possible.
- `export_item_to`: acquire `op_lock`; short DB read item (error `"Shelf item not found."`); source missing → delete row (DB first) and return `"That file is missing from the shelf."`; resolve destination parent canonical path and reject if inside canonical `shelf_dir`/`capture_dir` (`"Choose a folder outside KuroBar."`); requires destination file name and existing parent directory; create temp `.<name>.<uuid>.part` with `create_new` in destination parent, stream-copy source, `sync_all`, set Unix `0600`; replace destination via Unix `rename` or Windows `MoveFileExW(MOVEFILE_REPLACE_EXISTING)`; cleanup temp on any error; return final file name only.
- `shelf_export_item`: short DB item lookup for default name/dir; resolve default dir via `app.path().picture_dir()/download_dir()/home_dir()` with `choose_default_dir`; open `app.dialog().file().set_directory(dir).set_file_name(sanitized)` with **callback `save_file` + `tokio::sync::oneshot`** (not a blocking call on the main thread); `None` → `{ saved:false, file_name:None }`; `Some(file_path)` → `file_path.into_path()` (error `"Choose a local folder."`), then `spawn_blocking` `export_item_to`; refocus main window (`set_focusable(true)`, `set_focus`) once the dialog settles. Do not log paths.

- [ ] **Step 2: Add dependency, init plugin, verify tests**

`Cargo.toml`: add `tauri-plugin-dialog = "2"`; under Windows target dependencies add the `windows` crate `Win32_Storage_FileSystem` feature for `MoveFileExW`. `lib.rs`: add `.plugin(tauri_plugin_dialog::init())` to the builder, add command to `invoke_handler!`, `pub mod` hooks as needed. Fetch dependencies online once (`cargo fetch`), then run targeted tests + full offline suite:

Run: `cargo test --manifest-path /home/ghifari/kurobar-core/src-tauri/Cargo.toml --offline`
Expected: PASS (all tests, 1 ignored).

- [ ] **Step 3: Commit**

```bash
cd /home/ghifari/kurobar-core
git add src-tauri/src/shelf/export.rs src-tauri/src/shelf/mod.rs src-tauri/src/lib.rs src-tauri/Cargo.toml src-tauri/Cargo.lock
git commit -m "feat(shelf): add save-a-copy export backend"
```

---

### Task 6: Shortcut registration status and startup notice

**Files:**
- Create: `/home/ghifari/kurobar-core/src-tauri/src/shortcuts.rs`
- Modify: `/home/ghifari/kurobar-core/src-tauri/src/lib.rs`
- Modify: `/home/ghifari/kurobar-core/src/App.svelte`

**Interfaces:**
- Produces:
  - `#[derive(Clone, Debug, Serialize)] pub struct ShortcutStatus { pub notch: bool, pub screenshot: bool }`
  - `ShortcutState::new(notch: bool, screenshot: bool) -> Self`, `ShortcutState::snapshot(&self) -> ShortcutStatus`
  - `#[tauri::command] pub fn shortcuts::shortcut_status(state: State<'_, ShortcutState>) -> ShortcutStatus`
- Frontend invokes `shortcut_status` once on mount.

- [ ] **Step 1: Add shortcut state test**

In `shortcuts.rs` add unit test asserting `ShortcutState::new(true, false).snapshot() == ShortcutStatus { notch: true, screenshot: false }` (derive `PartialEq, Eq` for test or assert fields). Run targeted cargo test; expect FAIL until module exists.

Implement `ShortcutState` with `Mutex<ShortcutStatus>` and snapshot command. In `lib.rs`:
- `pub mod shortcuts;`
- capture registration booleans for `ctrl+alt+space` and `ctrl+alt+s` (keep `eprintln!` on error) and `app.manage(shortcuts::ShortcutState::new(notch_ok, screenshot_ok));` after registering.
- add `shortcuts::shortcut_status` to `invoke_handler!`.

- [ ] **Step 2: Wire startup notice in App.svelte**

Add local interface `ShortcutStatus { notch: boolean; screenshot: boolean }` and helper `async function showShortcutNotice()`. In `onMount` after reminders/listeners are set up (and only if no due banner/queue and `notchState === "idle"` and `!inputFocused`): invoke `shortcut_status`; if both true do nothing; otherwise set `peekData = { icon: "close", label: screenshotFailed ? "Screenshot shortcut unavailable" : "Notch shortcut unavailable", value: screenshotFailed ? "Ctrl+Alt+S in use" : "Ctrl+Alt+Space in use", accent: "var(--status-red)" }`, `notchState = "peek"`, `scheduleTransientReset(3000)`. Do not persist dismissal.

- [ ] **Step 3: Verify and commit**

Run: `cd /home/ghifari/kurobar-core && npm run check && npm run build && cargo test --manifest-path src-tauri/Cargo.toml --offline`
Expected: 0 errors/warnings, build succeeds, tests pass.

```bash
cd /home/ghifari/kurobar-core
git add src-tauri/src/shortcuts.rs src-tauri/src/lib.rs src/App.svelte
git commit -m "feat(core): surface failed global shortcut registration"
```

---

### Task 7: Core dependency bump and shelf export frontend

**Files:**
- Modify: `/home/ghifari/kurobar-core/package.json` (+ `package-lock.json` if present)
- Modify: `/home/ghifari/kurobar-core/src/App.svelte`

**Interfaces:**
- Consumes: `shelf_export_item` command returning `ShelfExportResult`, `ShelfPanel` props from Task 1.
- Produces: `handleExportShelf(uuid: string)`, shelf export busy/status guards; `exportingUuid`, `shelfStatus`.

- [ ] **Step 1: Publish UI tag and bump tarball**

Ensure `kurobar-ui` tests/check pass and tag `v0.5.3` exists locally; push `kurobar-ui` main + tag if approved (`git push origin main --tags`; ask user first if push is gated). Change `kurobar-core/package.json` dependency to:
`"kurobar-ui": "https://github.com/ghifarizuhir/kurobar-ui/archive/refs/tags/v0.5.3.tar.gz"`
Run `cd /home/ghifari/kurobar-core && npm install` (needs network for tarball) and confirm `node_modules/kurobar-ui/src/core/types.ts` has `generation` and `ShelfPanel.svelte` has `onExport`/`status`/`exportingUuid`.

- [ ] **Step 2: Wire export state and guards in App.svelte**

- Add `let exportingUuid = $state<string | null>(null); let shelfStatus = $state(""); let shelfStatusTimer: ReturnType<typeof setTimeout> | null = null;` and local `interface ShelfExportResult { saved: boolean; file_name: string | null }`.
- Add `handleExportShelf(uuid: string)`:
  - return if `exportingUuid` or `notchState !== "shelf"`.
  - clear `shelfError`/`shelfStatus`; set `exportingUuid = uuid`.
  - invoke `shelf_export_item` with `{ uuid }`; on `result?.saved` set `shelfStatus = "Saved a copy"` and clear after 2500 ms; on catch set `shelfError` to string error or `"Couldn't save a copy."`; always `await fetchShelf().catch(() => {})` after the invoke settles so a pruned missing row disappears.
  - finally clear `exportingUuid`; if still in `shelf`, `set_notch_focusable true`, `await tick()`, focus `.shelf-panel .icon-btn`.
- Guards while `exportingUuid !== null`: `closeShelf` returns early; `handleWindowBlur` shelf branch returns; `handleGlobalKey` shelf branch returns; `handleDragEnter`/`handleRemoveShelf`/`handleClearShelf` return; `pauseCollapse` includes `exportingUuid !== null`.
- `closeShelf` clears `shelfStatus`, `shelfError`, and status timer; `onDestroy` clears `shelfStatusTimer`.
- Pass `status={shelfStatus}`, `exportingUuid={exportingUuid}`, `onExport={handleExportShelf}` to `ShelfPanel`.

- [ ] **Step 3: Verify and commit**

Run: `cd /home/ghifari/kurobar-core && npm run check && npm run build && cargo test --manifest-path src-tauri/Cargo.toml --offline`
Expected: 0 errors/warnings, build succeeds, tests pass.

```bash
cd /home/ghifari/kurobar-core
git add package.json package-lock.json src/App.svelte
git commit -m "feat(core): wire shelf save-a-copy action"
```

---

### Task 8: Core capture/shelf lifecycle guards

**Files:**
- Modify: `/home/ghifari/kurobar-core/src/App.svelte`

**Interfaces:**
- Consumes: `CaptureReadyPayload.generation`, `CapturePreview` busy/error props, `ShelfPanel` busy/status props.
- Produces: capture save/discard busy guards, discard retry/error state, drop validation sequence, empty-shelf timer, preview cache-busting URL.

- [ ] **Step 1: Implement capture state machine guards**

- Add state: `captureSaving`, `captureDiscarding`, `dropValidationSeq = 0`, `shelfEmptyTimer`.
- Extend `captureUrl(path, version?: number | string)` to append `?v=${version}` when provided; use `captureUrl(captureItem.path, captureItem.generation)` for preview only.
- `handleCaptureReady`: reset saving/discarding flags and `captureError`; existing behavior otherwise.
- `returnToResting`: clear `captureSaving`, `captureDiscarding`, `captureError`, discard timer, then existing focus release/state reset.
- `handleSaveCapture`: guard saving/discarding/no item; set saving; clear error; invoke; catch sets `"Couldn't save — try again."` and clears saving; success clears saving then `returnToResting()` + fetchShelf.
- `handleDiscardCapture`: guard saving/discarding/no item; clear error; set mode discarded; clear old timer; 5 s timer calls `finishDiscard()`; focus Undo/primary.
- `finishDiscard`: clear timer; return if discarding or mode not discarded; set discarding; invoke `shelf_discard_capture`; success clears flag and returns to resting; error clears flag, stays discarded, sets `captureError = "Couldn't discard — Esc to retry."`.
- `handleUndoDiscard`: return if discarding; clear timer/error; mode preview; focus save. Escape in preview calls discard path only if not busy; Escape in discarded calls `void finishDiscard()`.
- Pass `saving={captureSaving || captureDiscarding}` to both `CapturePreview` instances; discarded instance also gets `error={captureError}`.

- [ ] **Step 2: Implement drop token, empty shelf, and cleanup**

- `validateDrop(paths, seq)` captures current seq; ignore response/error if `seq !== dropValidationSeq` or not in drop mode. `handleDragEnter` increments seq before starting validation; `resetDrop`/leave increments seq to invalidate in-flight validation; `handleDrop` increments seq at start.
- Empty shelf: helper `scheduleShelfEmptyClose()` clears old timer and, if shelf open with zero items, sets 2 s timer to `closeShelf()` only if still shelf/empty/not exporting. Call after `handleOpenShelf` when fetched list is empty and after export refetch if still empty; clear timer whenever `fetchShelf` sees items or `closeShelf` runs; clear in `onDestroy`.
- Ensure `remove`/`clear`/export/close guards from Task 7 remain intact; clear shelf status on remove/clear/open.

- [ ] **Step 3: Verify and commit**

Run: `cd /home/ghifari/kurobar-core && npm run check && npm run build && cargo test --manifest-path src-tauri/Cargo.toml --offline`
Expected: 0 errors/warnings, build succeeds, tests pass.

```bash
cd /home/ghifari/kurobar-core
git add src/App.svelte
git commit -m "fix(core): harden capture and shelf lifecycle"
```

---

### Task 9: Documentation and full verification

**Files:**
- Modify: `/home/ghifari/kurobar-core/README.md`

- [ ] **Step 1: Update README**

Update the Region Screenshot & Shelf feature bullet to include per-item **Save a copy…** via native dialog (item stays in shelf; 20 items / 1 GB limits unchanged) and the drag/drop shelf behavior. Update the capture paragraph under Shortcuts to state capture uses physical-pixel work-area backends on X11/Windows, pointer capture keeps selection through edge drags, and Windows/multi-monitor/DPI live verification remains required on that hardware (do not claim verified if not run).

- [ ] **Step 2: Run full automated checks**

```bash
cd /home/ghifari/kurobar-ui && npm run check && npm test
cd /home/ghifari/kurobar-core && npm run check && npm run build && cargo test --manifest-path src-tauri/Cargo.toml --offline
```
Expected: UI check 0/0 and all tests pass; core check 0/0, build succeeds, cargo tests pass (0 failed, 1 ignored).

- [ ] **Step 3: Live X11 verification checklist**

Run the app with real profile and exercise, recording pass/fail for each:
1. Two consecutive captures show the new image in preview (cache-busting).
2. Export a screenshot and a dropped file; dialog defaults and chosen folder work; checksum matches; shelf row unchanged; status "Saved a copy"; cancel keeps shelf open and focus usable.
3. Move pointer off notch / blur while dialog open; shelf stays. Overwrite existing destination; read-only folder shows error and keeps item.
4. Remove and Clear remove rows with no ghost rows after restart.
5. Double-click Save disables button and adds one item.
6. Discard → Undo within 5 s; timeout deletes buffer; failure path stays discarded with error and Esc retry/Undo works.
7. Fast leave/re-enter with different drag batches shows latest metadata; invalid folder/symlink rejected.
8. Drag selection past work-area edge into panel/taskbar completes/clears without sticking.
9. With `Ctrl+Alt+S` already grabbed by another client, startup shows "Screenshot shortcut unavailable"; with it free, capture works.
10. Open empty shelf; it auto-closes after 2 s.

Attempt simulated multi-monitor (`Xephyr`/`Xvfb` + `xrandr --setmonitor`) if feasible and record whether Tauri saw the virtual monitors. Do not edit README to claim Windows/multi-monitor verified without a live run.

- [ ] **Step 4: Commit docs and report**

```bash
cd /home/ghifari/kurobar-core
git add README.md
git commit -m "docs: document shelf export and capture closure"
```
Report test commands/results, live checklist outcomes, and git status for both repos. Do not push `kurobar-core` without explicit user approval.
