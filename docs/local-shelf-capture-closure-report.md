# Local Shelf & Capture Closure — Verification Report

Date: 2026-12-15
Spec: `docs/superpowers/specs/2026-12-15-local-shelf-capture-closure-design.md`
Plan: `docs/superpowers/plans/2026-12-15-local-shelf-capture-closure.md`

## Automated checks

- `kurobar-ui`: `npm run check` 0 errors/0 warnings; `npm test` 23 files / 79 tests passed (includes pointer fallback without pointer capture and shortcut notice resting-state guard).
- `kurobar-core`: `npm run check` 0/0; `npm run build` succeeded; `cargo test --manifest-path src-tauri/Cargo.toml --offline` 50 passed, 0 failed, 1 ignored.
- `kurobar-sync`: untouched.
- Windows cross-target build: `cargo check --target x86_64-pc-windows-gnu` for the full app stops in a dependency build script because `x86_64-w64-mingw32-gcc` is not installed on this host. The new Windows GDI capture and `MoveFileExW` snippets were type-checked in an isolated crate against `windows 0.58` for `x86_64-pc-windows-gnu`.

## Live X11 verification (Linux, single monitor 2048×1152, Cinnamon X11)

1. **Consecutive capture previews — PASS.** Captured 600×400 then 400×250; the second preview rendered the new image/content (distinct size and image), confirming preview cache-busting with `?v=generation`.
2. **Export screenshot and file — PASS.** Screenshot dialog defaulted to `~/Pictures` with name `Screenshot 400×250.png`; exported copy `closuretest400.png` had matching SHA-256, mode `0600`, shelf row unchanged, and status `Saved a copy` appeared. Dropped-file export defaulted to `~/Downloads`, wrote matching content, and kept the row. Canceling the dialog kept the shelf mounted and usable.
3. **Dialog blur/leave, overwrite, read-only — PASS.** Moving the pointer off the notch while the Save dialog was open left the shelf mounted. Overwriting an existing destination via Replace changed the file to the new 600×400 bytes (checksum match). Saving into a read-only (`0555`) folder showed `Couldn't save a copy: Permission denied (os error 13)` and kept all 3 shelf items.
4. **Remove, clear, restart — PASS.** Removed a row from the shelf, confirmed Clear all, verified DB rows = 0 and shelf files cleaned (only `thumbs/` dir), restarted the app, and confirmed 0 ghost rows.
5. **Double-click Save — PASS.** Two rapid clicks on Save across a 400×250 preview disabled after the first and added exactly one item (shelf count 1 → 2).
6. **Discard/Undo/timeout and failure retry — PASS.** Discard → Undo restored the preview and kept the buffer; timeout deleted the buffer. Forced failure (`chmod 500` on `capture/`) showed `Couldn't discard — Esc to retry.` while keeping the buffer; restoring `chmod 700` and pressing Esc retried successfully, deleted the buffer, and returned to idle.
7. **Drop validation — PARTIAL/PASS.** Valid file drop added `closure-drop-export.txt` (19 bytes); folder drop showed `Folders and links aren't supported.`. Rapid leave/re-enter with two different batches was not manually reproduced; the sequence guard and backend validation are covered by implementation and Rust tests.
8. **Overlay edge drag — PASS.** Drag from (300,200) to (900,1140), past the 1112px work-area edge and released outside the overlay, produced a 600×912 preview (clamped to work area) with no stuck selection.
9. **Shortcut conflict notice — PASS.** With another X client holding `Ctrl+Alt+S`, startup log recorded registration failure and a 3 s peek showed `Screenshot shortcut …` + `Ctrl+Alt+S in use` (label ellipsizes in the 320px peek). With the shortcut free, capture works normally.
10. **Missing source prune + empty shelf auto-close — PASS.** Deleted a shelf item's stored file, attempted export: dialog closed with `That file is missing from the shelf.`, the row was pruned (DB 0), and the empty shelf auto-closed after 2 s.

During live testing, `release_notch_focus`'s hide/show cycle dropped `_NET_WM_STATE_ABOVE` on Cinnamon, hiding the notch behind normal windows after focus release. Fixed by re-applying skip-taskbar/always-on-top after show in `window::restore_overlay_above` (used by `release_notch_focus` and capture `show_main`); `xprop` after closing the shelf shows `_NET_WM_STATE_ABOVE`.

## Known gaps / not verified

- **Windows live capture/DPI** is implemented with physical-pixel GDI code and cross-target type-checked snippets, but not live-tested on Windows hardware.
- **Multi-monitor/X11 scaling:** attempted simulation with Xephyr.
  - `Xephyr :2` RandR 1.6: `xrandr --setmonitor` virtual monitors were not exposed (`xrandr --listmonitors` stayed at single `default`).
  - `Xephyr :3` with two `800x600` screens + `+xinerama`: root was `1600x600`, but XRandR reported one `800x600` monitor; Tauri could not be confirmed as seeing two monitors.
  - Therefore virtual multi-monitor live verification remains open; pure helpers `monitor_under_cursor`/`bgrx_to_rgba` are unit-tested.
- **App.svelte integration test harness** remains absent (spec-deferred); lifecycle guards are covered by component tests and the live checks above.
- `kurobar-core` has not been pushed; UI tags `v0.5.3` (feature) and `v0.5.4` (review fixes) are pushed to `kurobar-ui`.
