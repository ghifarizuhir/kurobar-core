# Screenshot Capture and Temporary Shelf Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a region-screenshot shortcut with a notch preview, plus a drag-to-notch temporary file shelf backed by SQLite and local app data.

**Architecture:** `kurobar-sync` owns a local-only `shelf_items` table. `kurobar-ui` owns the new `capture`/`shelf` states, badge, preview, shelf, drop target, and frozen-screen selection component. `kurobar-core` owns the Rust capture pipeline, file copying, overlay window, commands, and App wiring. The shelf is local only; relay is a later migration.

**Tech Stack:** Svelte 5 runes, TypeScript, Vitest + Testing Library, Tauri 2, Rust, rusqlite, `screenshots 0.8.10`, `image`, `uuid`, `mime_guess`, Vite multi-page build.

**Spec:** `docs/superpowers/specs/2026-12-14-screenshot-shelf-design.md`

## Global Constraints

- Tauri window stays fixed at `560×284`; only the input-shape mask changes. Never resize or reposition it per state.
- `NOTCH_GEOMETRY` lives in `kurobar-ui/src/core/types.ts`; mirror it in `kurobar-landing/src/lib/pill.ts` when needed.
- Shell transitions stay at 240ms; use the existing CSS transition machinery.
- `focusable` is false by default; enable it only for text inputs, the capture preview, or the shelf.
- Screenshot shortcut is `Ctrl+Alt+S`; the existing `Ctrl+Alt+Space` must keep working.
- Shelf limits: `20` items, `1 GiB` total, `512 MiB` per file, `10` files per drop.
- No TTL, no eviction, no silent deletion. Full shelf rejects the operation.
- No screenshot/shelf button in the expanded panel. No drop target in mini mode.
- Linux is X11; Windows support must compile and be verified manually before shipping.
- Capture uses `screenshots 0.8.10`; do not add `xcap` (it pulls PipeWire development headers).
- `kurobar-ui` is a tarball dependency. Tag and push it before bumping core.
- Push order: `kurobar-sync` first, then `kurobar-ui` tag, then `kurobar-core`. Never push core before sync.
- Do not push `kurobar-core` until the user explicitly approves the release. Prepare the commits and ask; the UI tag push is required for the tarball.
- SQLite changes are local-only: no HLC, no outbox, no `deleted_at` for shelf rows until the relay protocol exists.
- Use `0600` files and `0700` directories on Unix. Do not log absolute user paths.

## Review Focus

- **Drag enters the pill and the region expands:** the pointer must not be thrown outside the new mask, and `leave` must not cancel a valid drop. Pinned by `canAcceptDrop` tests in Task 2 and the manual drop checks in Task 11.
- **A due reminder arrives while a preview/shelf is open:** it must queue, not replace the utility and lose an unsaved screenshot. Pinned by `shouldQueueDue` tests in Task 2 and `enqueueDue` wiring in Task 11.
- **The shelf is full or a batch is too large:** the whole batch must be rejected atomically; existing items must remain. Pinned by the capacity/atomic tests in Task 8.
- **Dropped paths are directories, symlinks, or oversized:** reject before copying anything. Pinned by the path-validation tests in Task 8.
- **Capture is requested while preview, undo, task, or expanded is active:** ignore it and keep the buffer/reminder. Pinned by `canStartCapture` tests in Task 2 and the hotkey guard in Task 10.

---

## Task 1: Add the shelf table and store API

**Files:**
- Modify: `kurobar-sync/crates/store/src/lib.rs`
- Test: `kurobar-sync/crates/store/src/lib.rs` (`mod tests` at the bottom)

**Interfaces:**
- Consumes: existing `init_schema`, `now_unix`.
- Produces:
  - `pub struct ShelfItem { id: i64, uuid: String, kind: String, stored_name: String, display_name: String, thumb_name: Option<String>, mime: Option<String>, size_bytes: i64, width: Option<i64>, height: Option<i64>, created_at: i64 }`
  - `pub struct NewShelfItem<'a> { uuid: &'a str, kind: &'a str, stored_name: &'a str, display_name: &'a str, thumb_name: Option<&'a str>, mime: Option<&'a str>, size_bytes: i64, width: Option<i64>, height: Option<i64> }`
  - `pub struct ShelfStats { count: i64, total_bytes: i64 }`
  - `pub fn add_shelf_item_db(conn: &Connection, item: &NewShelfItem<'_>, now_ts: i64) -> Result<ShelfItem, String>`
  - `pub fn add_shelf_items_db(conn: &mut Connection, items: &[NewShelfItem<'_>], now_ts: i64) -> Result<Vec<ShelfItem>, String>`
  - `pub fn list_shelf_items_db(conn: &Connection) -> Result<Vec<ShelfItem>, String>`
  - `pub fn shelf_item_by_uuid_db(conn: &Connection, uuid: &str) -> Result<Option<ShelfItem>, String>`
  - `pub fn remove_shelf_item_db(conn: &Connection, uuid: &str) -> Result<(), String>`
  - `pub fn clear_shelf_items_db(conn: &Connection) -> Result<(), String>`
  - `pub fn shelf_stats_db(conn: &Connection) -> Result<ShelfStats, String>`
  - `SHELF_ITEMS_TABLE_SQL` and the index.

- [ ] **Step 1: Write the failing store tests**

Add to `mod tests`:

```rust
#[test]
fn shelf_items_round_trip_in_newest_first_order() {
    let (mut conn, now) = fresh();
    let first = NewShelfItem {
        uuid: "a", kind: "screenshot", stored_name: "a.png",
        display_name: "shot-a.png", thumb_name: Some("a.thumb.png"),
        mime: Some("image/png"), size_bytes: 10, width: Some(4), height: Some(3),
    };
    let second = NewShelfItem {
        uuid: "b", kind: "file", stored_name: "b.pdf",
        display_name: "report.pdf", thumb_name: None,
        mime: Some("application/pdf"), size_bytes: 20, width: None, height: None,
    };
    add_shelf_items_db(&mut conn, &[first, second], now).unwrap();

    let listed = list_shelf_items_db(&conn).unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].uuid, "b");
    assert_eq!(listed[1].uuid, "a");
    assert_eq!(shelf_stats_db(&conn).unwrap(), ShelfStats { count: 2, total_bytes: 30 });
}

#[test]
fn shelf_remove_and_clear_cover_all_rows() {
    let (mut conn, now) = fresh();
    add_shelf_item_db(&conn, &NewShelfItem { uuid: "a", kind: "file", stored_name: "a.bin", display_name: "a.bin", thumb_name: None, mime: None, size_bytes: 1, width: None, height: None }, now).unwrap();
    remove_shelf_item_db(&conn, "a").unwrap();
    assert!(list_shelf_items_db(&conn).unwrap().is_empty());
    assert!(remove_shelf_item_db(&conn, "missing").is_err());

    add_shelf_item_db(&conn, &NewShelfItem { uuid: "b", kind: "file", stored_name: "b.bin", display_name: "b.bin", thumb_name: None, mime: None, size_bytes: 2, width: None, height: None }, now + 1).unwrap();
    clear_shelf_items_db(&conn).unwrap();
    assert!(list_shelf_items_db(&conn).unwrap().is_empty());
}

#[test]
fn shelf_batch_is_atomic_and_rejects_unknown_kind() {
    let (mut conn, now) = fresh();
    let ok = NewShelfItem { uuid: "a", kind: "file", stored_name: "a.bin", display_name: "a.bin", thumb_name: None, mime: None, size_bytes: 1, width: None, height: None };
    let bad = NewShelfItem { uuid: "a", kind: "file", stored_name: "b.bin", display_name: "b.bin", thumb_name: None, mime: None, size_bytes: 1, width: None, height: None };
    assert!(add_shelf_items_db(&mut conn, &[ok, bad], now).is_err());
    assert!(list_shelf_items_db(&conn).unwrap().is_empty());

    let unknown = NewShelfItem { uuid: "c", kind: "other", stored_name: "c.bin", display_name: "c.bin", thumb_name: None, mime: None, size_bytes: 1, width: None, height: None };
    assert!(add_shelf_item_db(&conn, &unknown, now).is_err());
}
```

- [ ] **Step 2: Run the tests and verify they fail**

Run: `cd /home/ghifari/kurobar-sync && cargo test -p kurobar-store shelf_ --offline`
Expected: FAIL because `NewShelfItem`, `ShelfItem`, and the shelf functions do not exist.

- [ ] **Step 3: Add the schema and store functions**

Add `SHELF_ITEMS_TABLE_SQL` with the exact columns from the spec, execute it in `init_schema`, and add the functions above. `add_shelf_items_db` must open one transaction, insert every row, and roll back on any error. Validate `kind` in Rust before the insert so the test gets a clean error rather than a raw SQLite constraint. `list_shelf_items_db` orders by `created_at DESC, id DESC`.

- [ ] **Step 4: Run the tests and verify they pass**

Run: `cd /home/ghifari/kurobar-sync && cargo test -p kurobar-store shelf_ --offline`
Expected: PASS (3 tests).

- [ ] **Step 5: Run the full sync suite**

Run: `cd /home/ghifari/kurobar-sync && cargo test --workspace --offline`
Expected: PASS, no regressions.

- [ ] **Step 6: Commit**

```bash
cd /home/ghifari/kurobar-sync
git add crates/store/src/lib.rs
git commit -m "feat(store): add local shelf item storage"
```

---

## Task 2: Add UI states, guards, and NotchShell utility handling

**Files:**
- Modify: `kurobar-ui/src/core/types.ts`
- Modify: `kurobar-ui/src/core/types.test.ts`
- Create: `kurobar-ui/src/core/utility.ts`
- Create: `kurobar-ui/src/core/utility.test.ts`
- Modify: `kurobar-ui/src/components/NotchShell.svelte`
- Modify: `kurobar-ui/src/components/NotchShell.test.ts`
- Modify: `kurobar-ui/src/index.ts`

**Interfaces:**
- Consumes: existing `NotchState`.
- Produces:
  - `capture` and `shelf` in `NotchState`, each `{ width: 420, height: 240, radius: 28, earSize: 10 }`.
  - `isUtilityState(state: NotchState): boolean`
  - `canStartCapture(state: NotchState, inputFocused: boolean): boolean`
  - `canAcceptDrop(state: NotchState): boolean`
  - `shouldQueueDue(state: NotchState, inputFocused: boolean): boolean`

- [ ] **Step 1: Write the failing geometry and guard tests**

Add to `types.test.ts`:

```ts
it("adds the capture and shelf utility states", () => {
  expect(NOTCH_GEOMETRY.capture).toEqual({ width: 420, height: 240, radius: 28, earSize: 10 });
  expect(NOTCH_GEOMETRY.shelf).toEqual({ width: 420, height: 240, radius: 28, earSize: 10 });
});
```

Create `utility.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { canAcceptDrop, canStartCapture, isUtilityState, shouldQueueDue } from "./utility";

describe("utility state guards", () => {
  it("treats capture and shelf as utility states", () => {
    expect(isUtilityState("capture")).toBe(true);
    expect(isUtilityState("shelf")).toBe(true);
    expect(isUtilityState("idle")).toBe(false);
  });

  it("starts capture only from mini, idle, or media", () => {
    expect(canStartCapture("mini", false)).toBe(true);
    expect(canStartCapture("idle", false)).toBe(true);
    expect(canStartCapture("media", false)).toBe(true);
    expect(canStartCapture("task", false)).toBe(false);
    expect(canStartCapture("expanded", false)).toBe(false);
    expect(canStartCapture("capture", false)).toBe(false);
    expect(canStartCapture("idle", true)).toBe(false);
  });

  it("accepts drops only from idle, media, or shelf", () => {
    expect(canAcceptDrop("idle")).toBe(true);
    expect(canAcceptDrop("media")).toBe(true);
    expect(canAcceptDrop("shelf")).toBe(true);
    for (const state of ["mini", "task", "capture", "expanded"] as const) {
      expect(canAcceptDrop(state)).toBe(false);
    }
  });

  it("queues due reminders during utilities and inputs", () => {
    expect(shouldQueueDue("capture", false)).toBe(true);
    expect(shouldQueueDue("shelf", false)).toBe(true);
    expect(shouldQueueDue("expanded", false)).toBe(true);
    expect(shouldQueueDue("idle", true)).toBe(true);
    expect(shouldQueueDue("idle", false)).toBe(false);
  });
});
```

Add to `NotchShell.test.ts`:

```ts
it("does not open capture or shelf on hover", async () => {
  for (const state of ["capture", "shelf"] as const) {
    vi.useFakeTimers();
    const onStateChange = vi.fn();
    const { container, unmount } = render(NotchShell, { notchState: state, onStateChange });
    await fireEvent.mouseEnter(anchor(container));
    vi.advanceTimersByTime(600);
    expect(onStateChange).not.toHaveBeenCalled();
    unmount();
  }
});

it("does not open capture or shelf on a background click", async () => {
  for (const state of ["capture", "shelf"] as const) {
    const onStateChange = vi.fn();
    const { container, unmount } = render(NotchShell, { notchState: state, onStateChange });
    await fireEvent.click(anchor(container));
    expect(onStateChange).not.toHaveBeenCalled();
    unmount();
  }
});
```

- [ ] **Step 2: Run the tests and verify they fail**

Run: `cd /home/ghifari/kurobar-ui && npm test -- src/core/utility.test.ts src/core/types.test.ts src/components/NotchShell.test.ts`
Expected: FAIL because the states, utility module, and guards do not exist.

- [ ] **Step 3: Implement the states, guards, and shell behavior**

Add the two states and geometry. Implement `utility.ts` with the signatures above. In `NotchShell.svelte`:

- `handleMouseEnter` returns early for `task`, `capture`, and `shelf`.
- `handleClick` returns early for `capture` and `shelf`.
- Add an `$effect` that clears hover/exit timers when entering `capture` or `shelf`.
- `handleMouseLeave` collapses `shelf` to `idle` after `EXIT_GRACE_MS` unless `pauseCollapse`; leave `capture` to App drag/preview handling.

Export the utility functions from `src/index.ts`.

- [ ] **Step 4: Run the tests and the check**

Run: `cd /home/ghifari/kurobar-ui && npm test -- src/core/utility.test.ts src/core/types.test.ts src/components/NotchShell.test.ts && npm run check`
Expected: PASS, 0 errors/warnings.

- [ ] **Step 5: Commit**

```bash
cd /home/ghifari/kurobar-ui
git add src/core/types.ts src/core/types.test.ts src/core/utility.ts src/core/utility.test.ts src/components/NotchShell.svelte src/components/NotchShell.test.ts src/index.ts
git commit -m "feat(ui): add capture and shelf states with utility guards"
```

---

## Task 3: Add the shelf badge and wire it into idle/media

**Files:**
- Create: `kurobar-ui/src/components/ShelfBadge.svelte`
- Create: `kurobar-ui/src/components/ShelfBadge.test.ts`
- Modify: `kurobar-ui/src/components/IdlePill.svelte`
- Create: `kurobar-ui/src/components/IdlePill.test.ts`
- Modify: `kurobar-ui/src/components/MediaCompact.svelte`
- Create: `kurobar-ui/src/components/MediaCompact.test.ts`
- Create: `kurobar-ui/src/assets/icons/shelf.svg`, `file.svg`, `image.svg`
- Modify: `kurobar-ui/src/components/Icon.svelte`
- Modify: `kurobar-ui/src/components/Icon.test.ts`
- Modify: `kurobar-ui/src/index.ts`

**Interfaces:**
- Produces:
  - `ShelfBadge` props `{ count: number; onOpen: () => void }`.
  - `IdlePill` adds `{ shelfCount?: number; onOpenShelf?: () => void }`.
  - `MediaCompact` adds `{ shelfCount?: number; onOpenShelf?: () => void }`.
  - `IconName` includes `"shelf" | "file" | "image"`.

- [ ] **Step 1: Write the failing component tests**

`ShelfBadge.test.ts`:

```ts
// @vitest-environment jsdom
import { cleanup, fireEvent, render } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import ShelfBadge from "./ShelfBadge.svelte";

afterEach(cleanup);

describe("ShelfBadge", () => {
  it("shows the count and calls onOpen", async () => {
    const onOpen = vi.fn();
    const { getByRole } = render(ShelfBadge, { count: 3, onOpen });
    const button = getByRole("button", { name: "Open shelf, 3 items" });
    await fireEvent.click(button);
    expect(onOpen).toHaveBeenCalledOnce();
  });
});
```

Add to `IdlePill.test.ts`:

```ts
it("keeps the reminder label and shows the shelf badge", () => {
  const { getByText, getByRole } = render(IdlePill, {
    clock: "19:43", reminder: "20:00", shelfCount: 2, onOpenShelf: vi.fn()
  });
  expect(getByText("20:00")).toBeTruthy();
  expect(getByRole("button", { name: "Open shelf, 2 items" })).toBeTruthy();
});
```

Add to `MediaCompact.test.ts`:

```ts
it("shows the shelf badge beside the media glyph", () => {
  const { getByRole } = render(MediaCompact, {
    playing: true, shelfCount: 1, onOpenShelf: vi.fn()
  });
  expect(getByRole("button", { name: "Open shelf, 1 item" })).toBeTruthy();
});
```

Use the singular/plural label in `ShelfBadge`: `1 item`, otherwise `N items`.

- [ ] **Step 2: Run the tests and verify they fail**

Run: `cd /home/ghifari/kurobar-ui && npm test -- src/components/ShelfBadge.test.ts src/components/IdlePill.test.ts src/components/MediaCompact.test.ts`
Expected: FAIL because the badge and props do not exist.

- [ ] **Step 3: Implement the badge and icon assets**

Add `shelf.svg`, `file.svg`, and `image.svg` using the existing 24×24 stroke style, register them in `Icon.svelte`, and implement `ShelfBadge` with an 18×18 button, a file-stack glyph, and a small count. Click must call `event.stopPropagation()` before `onOpen()`. Render it in `IdlePill` after the reminder/bot and in `MediaCompact` after the equalizer. Keep the 8px gap contract from the spec.

- [ ] **Step 4: Run the tests and the check**

Run: `cd /home/ghifari/kurobar-ui && npm test -- src/components/ShelfBadge.test.ts src/components/IdlePill.test.ts src/components/MediaCompact.test.ts src/components/Icon.test.ts && npm run check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
cd /home/ghifari/kurobar-ui
git add src/components/ShelfBadge.svelte src/components/ShelfBadge.test.ts src/components/IdlePill.svelte src/components/IdlePill.test.ts src/components/MediaCompact.svelte src/components/MediaCompact.test.ts src/assets/icons/shelf.svg src/assets/icons/file.svg src/assets/icons/image.svg src/components/Icon.svelte src/components/Icon.test.ts src/index.ts
git commit -m "feat(ui): add a shelf badge to idle and media"
```

---

## Task 4: Build the capture preview and discard undo

**Files:**
- Create: `kurobar-ui/src/components/CapturePreview.svelte`
- Create: `kurobar-ui/src/components/CapturePreview.test.ts`
- Modify: `kurobar-ui/src/index.ts`

**Interfaces:**
- Produces: `CapturePreview` props:

```ts
{
  imageUrl: string;
  width: number;
  height: number;
  sizeBytes: number;
  mode: "preview" | "discarded";
  error?: string;
  shelfCount: number;
  maxItems: number;
  saving?: boolean;
  onSave: () => void;
  onDiscard: () => void;
  onUndo: () => void;
}
```

- [ ] **Step 1: Write the failing preview tests**

```ts
// @vitest-environment jsdom
import { cleanup, fireEvent, render } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";
import CapturePreview from "./CapturePreview.svelte";

afterEach(cleanup);

const base = {
  imageUrl: "data:image/png;base64,iVBORw0KGgo=",
  width: 1280, height: 720, sizeBytes: 1_400_000,
  mode: "preview" as const, shelfCount: 0, maxItems: 20
};

describe("CapturePreview", () => {
  it("shows dimensions and calls save or discard", async () => {
    const onSave = vi.fn(); const onDiscard = vi.fn();
    const { getByText, getByRole } = render(CapturePreview, { ...base, onSave, onDiscard, onUndo: vi.fn() });
    expect(getByText("1280 × 720")).toBeTruthy();
    await fireEvent.click(getByRole("button", { name: "Save to shelf" }));
    await fireEvent.click(getByRole("button", { name: "Discard" }));
    expect(onSave).toHaveBeenCalledOnce();
    expect(onDiscard).toHaveBeenCalledOnce();
  });

  it("disables save when the shelf is full", () => {
    const { getByRole, getByText } = render(CapturePreview, { ...base, shelfCount: 20, onSave: vi.fn(), onDiscard: vi.fn(), onUndo: vi.fn() });
    expect((getByRole("button", { name: "Save to shelf" }) as HTMLButtonElement).disabled).toBe(true);
    expect(getByText("Shelf full — clear items first")).toBeTruthy();
  });

  it("shows undo in discarded mode", async () => {
    const onUndo = vi.fn();
    const { getByRole } = render(CapturePreview, { ...base, mode: "discarded", onSave: vi.fn(), onDiscard: vi.fn(), onUndo });
    await fireEvent.click(getByRole("button", { name: "Undo" }));
    expect(onUndo).toHaveBeenCalledOnce();
  });

  it("keeps the preview when save fails", () => {
    const { getByText, getByRole } = render(CapturePreview, { ...base, error: "Couldn't save — try again.", onSave: vi.fn(), onDiscard: vi.fn(), onUndo: vi.fn() });
    expect(getByText("Couldn't save — try again.")).toBeTruthy();
    expect(getByRole("button", { name: "Try again" })).toBeTruthy();
  });
});
```

- [ ] **Step 2: Run the tests and verify they fail**

Run: `cd /home/ghifari/kurobar-ui && npm test -- src/components/CapturePreview.test.ts`
Expected: FAIL because the component does not exist.

- [ ] **Step 3: Implement `CapturePreview.svelte`**

Use a header with `Screenshot` and `${width} × ${height}`, a 388×148 image area with `object-fit: contain`, a footer with `Discard` and `Save to shelf`, and a `discarded` branch with `Undo`. Give the primary button the class `capture-save` so the App can focus it. When `error` is set, change the primary label to `Try again`. Disable both actions while `saving`. Use existing tokens and focus-visible styles. Do not add a countdown animation; use the text `The file will be deleted in 5s.`

- [ ] **Step 4: Run the tests and the check**

Run: `cd /home/ghifari/kurobar-ui && npm test -- src/components/CapturePreview.test.ts && npm run check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
cd /home/ghifari/kurobar-ui
git add src/components/CapturePreview.svelte src/components/CapturePreview.test.ts src/index.ts
git commit -m "feat(ui): add the capture preview and discard undo"
```

---

## Task 5: Build the shelf panel

**Files:**
- Modify: `kurobar-ui/src/core/types.ts` (add `ShelfItemView`, `ShelfRow`, `ShelfStatsView`)
- Create: `kurobar-ui/src/core/format.ts` and `format.test.ts`
- Create: `kurobar-ui/src/components/ShelfPanel.svelte`
- Create: `kurobar-ui/src/components/ShelfPanel.test.ts`
- Modify: `kurobar-ui/src/index.ts`

**Interfaces:**
- Produces:
  - `CaptureReadyPayload = { path: string; width: number; height: number; size_bytes: number }`.
  - `ShelfItemView` from the Rust command: `{ uuid, kind, display_name, mime, size_bytes, width, height, created_at, file_path, thumb_path }`.
  - `ShelfRow = ShelfItemView & { file_url: string; thumb_url: string | null }`.
  - `ShelfStatsView = { count, total_bytes, max_items, max_total_bytes }`.
  - `formatBytes(bytes: number): string`.
  - `relativeAge(createdAt: number, now?: number): string`.
  - `categoryForMime(mime: string | null): "image" | "video" | "audio" | "archive" | "document" | "other"`.
  - `ShelfPanel` props `{ items: ShelfRow[]; stats: ShelfStatsView; error?: string; onRemove: (uuid: string) => void; onClear: () => void; onClose: () => void }`.

- [ ] **Step 1: Write the failing formatting and panel tests**

`format.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { categoryForMime, formatBytes, relativeAge } from "./format";

describe("shelf formatting", () => {
  it("formats bytes and relative ages", () => {
    expect(formatBytes(820 * 1024)).toBe("820 KB");
    expect(formatBytes(1.4 * 1024 * 1024)).toBe("1.4 MB");
    expect(relativeAge(1_000, 1_000)).toBe("just now");
    expect(relativeAge(1_000, 1_120)).toBe("2m");
    expect(relativeAge(1_000, 1_000 + 7_200)).toBe("2h");
  });

  it("maps mime groups to categories", () => {
    expect(categoryForMime("image/png")).toBe("image");
    expect(categoryForMime("application/pdf")).toBe("document");
    expect(categoryForMime(null)).toBe("other");
  });
});
```

`ShelfPanel.test.ts`:

```ts
it("lists rows and removes with the uuid", async () => {
  const onRemove = vi.fn();
  const { getByText, getByRole } = render(ShelfPanel, {
    items: [
      { uuid: "b", kind: "file", display_name: "report.pdf", mime: "application/pdf", size_bytes: 820 * 1024, width: null, height: null, created_at: 1_000, file_path: "/x", thumb_path: null, file_url: "asset://x", thumb_url: null },
      { uuid: "a", kind: "screenshot", display_name: "shot.png", mime: "image/png", size_bytes: 1_400_000, width: 1280, height: 720, created_at: 900, file_path: "/y", thumb_path: "/y.png", file_url: "asset://y", thumb_url: "asset://y.png" }
    ],
    stats: { count: 2, total_bytes: 1_400_000 + 820 * 1024, max_items: 20, max_total_bytes: 1_073_741_824 },
    onRemove, onClear: vi.fn(), onClose: vi.fn()
  });
  expect(getByText("report.pdf")).toBeTruthy();
  await fireEvent.click(getByRole("button", { name: "Remove report.pdf" }));
  expect(onRemove).toHaveBeenCalledWith("b");
});

it("asks for confirmation before clearing", async () => {
  const onClear = vi.fn();
  const { getByRole, getByText } = render(ShelfPanel, {
    items: [], stats: { count: 0, total_bytes: 0, max_items: 20, max_total_bytes: 100 }, onRemove: vi.fn(), onClear, onClose: vi.fn()
  });
  await fireEvent.click(getByRole("button", { name: "Clear all" }));
  expect(getByText("Clear all?")).toBeTruthy();
  await fireEvent.click(getByRole("button", { name: "Confirm clear" }));
  expect(onClear).toHaveBeenCalledOnce();
});
```

- [ ] **Step 2: Run the tests and verify they fail**

Run: `cd /home/ghifari/kurobar-ui && npm test -- src/core/format.test.ts src/components/ShelfPanel.test.ts`
Expected: FAIL.

- [ ] **Step 3: Implement the types, formatting helpers, and panel**

Rows use `thumb_url` when present; otherwise use `Icon` with `categoryForMime`. Remove button label is `Remove ${display_name}`. Clear has two-stage labels `Clear all` → `Clear all?` → `Confirm clear`, with `Cancel` resetting. Empty state is `Shelf is empty` plus `Drag files to the notch`. Footer shows `N items · X of 1 GB`. Close button label is `Close shelf`.

- [ ] **Step 4: Run the tests and the check**

Run: `cd /home/ghifari/kurobar-ui && npm test -- src/core/format.test.ts src/components/ShelfPanel.test.ts && npm run check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
cd /home/ghifari/kurobar-ui
git add src/core/types.ts src/core/format.ts src/core/format.test.ts src/components/ShelfPanel.svelte src/components/ShelfPanel.test.ts src/index.ts
git commit -m "feat(ui): add the shelf panel"
```

---

## Task 6: Build the drop target

**Files:**
- Create: `kurobar-ui/src/components/DropTarget.svelte`
- Create: `kurobar-ui/src/components/DropTarget.test.ts`
- Modify: `kurobar-ui/src/core/types.ts` (add `DropValidation`)
- Modify: `kurobar-ui/src/index.ts`

**Interfaces:**
- Produces:
  - `DropValidation = { ok: boolean; count: number; total_bytes: number; error: string | null }`.
  - `DropTarget` props `{ fileCount: number; validation: DropValidation | null; error?: string }`.

- [ ] **Step 1: Write the failing drop target tests**

```ts
it("shows the count for a valid batch", () => {
  const { getByText } = render(DropTarget, {
    fileCount: 2,
    validation: { ok: true, count: 2, total_bytes: 2048, error: null }
  });
  expect(getByText("Release to add 2 files")).toBeTruthy();
});

it("shows the rejection reason", () => {
  const { getByText } = render(DropTarget, {
    fileCount: 1,
    validation: { ok: false, count: 1, total_bytes: 0, error: "Folders aren't supported." }
  });
  expect(getByText("Folders aren't supported.")).toBeTruthy();
  expect(getByText("Drop to hold")).toBeTruthy();
});
```

- [ ] **Step 2: Run the test and verify it fails**

Run: `cd /home/ghifari/kurobar-ui && npm test -- src/components/DropTarget.test.ts`
Expected: FAIL.

- [ ] **Step 3: Implement `DropTarget.svelte`**

Show a dashed card with `Drop to hold`, `Release to add N files`, and `Up to 10 files · 1 GB total`. When `validation.ok` is false or `error` is set, use the rejection color and show the reason. When `fileCount` is 0, show `Drop files to hold them`.

- [ ] **Step 4: Run the test and the check**

Run: `cd /home/ghifari/kurobar-ui && npm test -- src/components/DropTarget.test.ts && npm run check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
cd /home/ghifari/kurobar-ui
git add src/core/types.ts src/components/DropTarget.svelte src/components/DropTarget.test.ts src/index.ts
git commit -m "feat(ui): add the shelf drop target"
```

---

## Task 7: Build the frozen-screen selection overlay

**Files:**
- Create: `kurobar-ui/src/core/selection.ts`
- Create: `kurobar-ui/src/core/selection.test.ts`
- Create: `kurobar-ui/src/components/CaptureOverlay.svelte`
- Create: `kurobar-ui/src/components/CaptureOverlay.test.ts`
- Modify: `kurobar-ui/src/index.ts`

**Interfaces:**
- Produces:
  - `PhysicalRect = { x: number; y: number; width: number; height: number }`.
  - `SelectionRect = { x: number; y: number; width: number; height: number }`.
  - `physicalRect(selection: SelectionRect, viewport: { width: number; height: number }, image: { width: number; height: number }): PhysicalRect | null`.
  - `CaptureOverlay` props `{ imageUrl: string; imageWidth: number; imageHeight: number; onFinish: (rect: PhysicalRect) => void; onCancel: () => void }`.

- [ ] **Step 1: Write the failing selection tests**

```ts
import { describe, expect, it } from "vitest";
import { physicalRect } from "./selection";

describe("physicalRect", () => {
  it("maps a CSS selection to image pixels", () => {
    expect(physicalRect(
      { x: 10, y: 20, width: 100, height: 50 },
      { width: 200, height: 100 },
      { width: 400, height: 200 }
    )).toEqual({ x: 20, y: 40, width: 200, height: 100 });
  });

  it("clamps to the image and rejects tiny selections", () => {
    expect(physicalRect(
      { x: 190, y: 90, width: 100, height: 50 },
      { width: 200, height: 100 },
      { width: 400, height: 200 }
    )).toEqual({ x: 380, y: 180, width: 20, height: 20 });
    expect(physicalRect(
      { x: 0, y: 0, width: 2, height: 2 },
      { width: 200, height: 100 },
      { width: 400, height: 200 }
    )).toBeNull();
  });
});
```

Add a component test that `Escape` calls `onCancel`, and that a drag with a mocked bounding rect calls `onFinish` with the expected physical rect. Use `getByRole("application")` on the overlay root and `fireEvent.mouseDown/Move/Up`.

- [ ] **Step 2: Run the tests and verify they fail**

Run: `cd /home/ghifari/kurobar-ui && npm test -- src/core/selection.test.ts src/components/CaptureOverlay.test.ts`
Expected: FAIL.

- [ ] **Step 3: Implement the selection helper and overlay**

The overlay renders the frozen image full-bleed (stretched to the viewport so the physical mapping is linear), a 45% dim layer, the bright selection using a `box-shadow: 0 0 0 9999px rgba(0,0,0,0.45)` hole, a 1px accent border, 6px corner handles, and a dimension pill. Use `mousedown`, `mousemove`, `mouseup`; normalize reverse drags. `Escape` and right-click call `onCancel`. Minimum 8×8 physical pixels; smaller selections reset. Use `physicalRect` for the final callback. Add `role="application"` and an `aria-label="Screenshot region selection"`.

- [ ] **Step 4: Run the tests and the check**

Run: `cd /home/ghifari/kurobar-ui && npm test -- src/core/selection.test.ts src/components/CaptureOverlay.test.ts && npm run check`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
cd /home/ghifari/kurobar-ui
git add src/core/selection.ts src/core/selection.test.ts src/components/CaptureOverlay.svelte src/components/CaptureOverlay.test.ts src/index.ts
git commit -m "feat(ui): add the frozen-screen selection overlay"
```

---

## Task 8: Release `kurobar-ui` v0.5.0

**Files:**
- Modify: `kurobar-ui/package.json` (version)
- No product code changes.

**Interfaces:**
- Produces: the tag `v0.5.0` consumable by `kurobar-core`.

- [ ] **Step 1: Run the full UI suite and check**

Run: `cd /home/ghifari/kurobar-ui && npm run check && npm test`
Expected: 0 errors/warnings; all tests pass.

- [ ] **Step 2: Bump the version**

Run: `cd /home/ghifari/kurobar-ui && npm version 0.5.0 --no-git-tag-version`
Expected: `package.json` and `package-lock.json` show `0.5.0`.

- [ ] **Step 3: Commit, tag, and push**

```bash
cd /home/ghifari/kurobar-ui
git add package.json package-lock.json
git commit -m "chore(ui): release v0.5.0"
git tag -a v0.5.0 -m "v0.5.0 — screenshot preview and temporary shelf"
git push origin main
git push origin v0.5.0
```

- [ ] **Step 4: Verify the remote**

Run: `cd /home/ghifari/kurobar-ui && git status -sb | head -1 && git ls-remote --heads origin main | cut -f1 && git tag --points-at HEAD`
Expected: clean, origin main at the release commit, tag `v0.5.0`.

---

## Task 9: Add the core shelf backend

**Files:**
- Create: `kurobar-core/src-tauri/src/shelf/mod.rs`
- Modify: `kurobar-core/src-tauri/src/lib.rs`
- Modify: `kurobar-core/src-tauri/src/storage/mod.rs` (re-export the store shelf API)
- Modify: `kurobar-core/src-tauri/Cargo.toml` (add `image = { version = "0.25", features = ["png"] }` and `mime_guess = "2"`)

**Interfaces:**
- Consumes: `kurobar_store::{add_shelf_items_db, list_shelf_items_db, shelf_item_by_uuid_db, remove_shelf_item_db, clear_shelf_items_db, shelf_stats_db, NewShelfItem, ShelfItem, ShelfStats}` from Task 1.
- Produces commands: `shelf_list`, `shelf_stats`, `shelf_save_capture`, `shelf_discard_capture`, `shelf_validate_drop`, `shelf_add_files`, `shelf_remove_item`, `shelf_clear`.
- Produces Rust views:
  - `ShelfItemView { uuid, kind, display_name, mime, size_bytes, width, height, created_at, file_path, thumb_path }`
  - `ShelfStatsView { count, total_bytes, max_items, max_total_bytes }`
  - `DropValidation { ok, count, total_bytes, error }`
  - `ShelfAddResult { added, stats }`
- Produces `ShelfState { data_dir: PathBuf, limits: ShelfLimits }` and `ShelfLimits::default()`.

- [ ] **Step 1: Write the failing shelf backend tests**

In `shelf/mod.rs` `#[cfg(test)]`:

```rust
#[test]
fn validate_batch_rejects_a_directory_and_a_symlink() {
    // temp dir with one real file, one directory, and (on Unix) one symlink.
    // validate_batch returns ok=false with a message; no files copied.
}

#[test]
fn validate_batch_rejects_oversized_and_too_many_files() {
    // limits { max_items: 1, max_total_bytes: 4, max_file_bytes: 4, max_drop_files: 1 }
    // a 10-byte file and a 2-file batch both fail.
}

#[test]
fn add_files_is_atomic_when_a_later_path_fails() {
    // one valid file + one directory: add_files returns Err; shelf is empty and no files exist.
}

#[test]
fn save_capture_moves_the_buffer_and_creates_a_thumbnail() {
    // write a 16×16 PNG buffer; save_capture returns a screenshot row;
    // buffer is gone, shelf file exists, thumb exists, stats count = 1.
}

#[test]
fn reconcile_removes_missing_rows_and_orphan_files() {
    // insert a row, delete its file, reconcile -> row removed.
    // create an unreferenced file, reconcile -> file removed.
}
```

Use a temp path built from `std::env::temp_dir().join(format!("kurobar-shelf-{}", Uuid::new_v4()))`, `kurobar_store::init_connection`, and clean up with `remove_dir_all` at the end.

- [ ] **Step 2: Run the tests and verify they fail**

Run: `cd /home/ghifari/kurobar-core && cargo test --manifest-path src-tauri/Cargo.toml shelf --offline`
Expected: FAIL because the module and functions do not exist.

- [ ] **Step 3: Implement the shelf module**

Implement:

```rust
pub struct ShelfLimits { pub max_items: i64, pub max_total_bytes: i64, pub max_file_bytes: i64, pub max_drop_files: usize }
pub struct ShelfState { pub data_dir: PathBuf, pub limits: ShelfLimits }
pub fn ensure_dirs(data_dir: &Path) -> Result<(), String>;
pub fn validate_batch(paths: &[String], stats: &ShelfStats, limits: ShelfLimits) -> Result<BatchPlan, DropValidation>;
pub fn add_files(conn: &mut Connection, shelf: &ShelfState, paths: &[String], now: i64) -> Result<ShelfAddResult, String>;
pub fn save_capture(conn: &mut Connection, shelf: &ShelfState, now: i64) -> Result<ShelfItemView, String>;
pub fn remove_item(conn: &Connection, shelf: &ShelfState, uuid: &str) -> Result<(), String>;
pub fn clear(conn: &Connection, shelf: &ShelfState) -> Result<(), String>;
pub fn reconcile(conn: &mut Connection, shelf: &ShelfState) -> Result<(), String>;
```

Rules:

- `validate_batch` uses `symlink_metadata`; reject symlinks, directories, and non-files. Sum sizes with overflow checks.
- `add_files` validates first, copies to `{uuid}.part`, renames, then inserts all rows in one transaction. On any error, delete every copied file and do not leave rows.
- `save_capture` uses `{data_dir}/capture/buffer.png`; move it to `{uuid}.png`; generate a 160×120 thumbnail; insert a `screenshot` row.
- `remove_item` deletes file and thumb first, then the row. Missing files are ignored; missing rows are an error.
- `clear` deletes all rows and all files in `shelf/` and `shelf/thumbs/`.
- `reconcile` deletes `capture/buffer.png`, removes rows with missing files, and deletes orphan files. Never delete a referenced file.
- On Unix, create directories with `0700` and files with `0600`; on Windows, inherit the app-data ACL.
- `ShelfItemView` paths are absolute; the frontend converts them.

- [ ] **Step 4: Wire the commands into `lib.rs`**

Manage `ShelfState` after `StorageState`, ensure dirs, call `reconcile`, and register all eight commands in `invoke_handler!`. Command signatures use `State<StorageState>` and `State<ShelfState>`.

- [ ] **Step 5: Run the tests and the check**

Run: `cd /home/ghifari/kurobar-core && cargo test --manifest-path src-tauri/Cargo.toml shelf --offline && cargo test --manifest-path src-tauri/Cargo.toml --offline`
Expected: PASS, no regressions.

- [ ] **Step 6: Commit**

```bash
cd /home/ghifari/kurobar-core
git add src-tauri/src/shelf/mod.rs src-tauri/src/lib.rs src-tauri/src/storage/mod.rs src-tauri/Cargo.toml src-tauri/Cargo.lock
git commit -m "feat(core): add the local shelf backend"
```

---

## Task 10: Add the capture backend and overlay page

**Files:**
- Create: `kurobar-core/src-tauri/src/capture/mod.rs`
- Modify: `kurobar-core/src-tauri/src/lib.rs`
- Modify: `kurobar-core/src-tauri/Cargo.toml` (add `screenshots = "0.8.10"` and the `protocol-asset` feature on `tauri`)
- Modify: `kurobar-core/src-tauri/tauri.conf.json`
- Create: `kurobar-core/src-tauri/capabilities/capture.json`
- Create: `kurobar-core/capture.html`
- Create: `kurobar-core/src/capture.ts`
- Modify: `kurobar-core/vite.config.ts`
- Modify: `kurobar-core/package.json` (bump `kurobar-ui` to v0.5.0)

**Interfaces:**
- Produces commands: `capture_start`, `capture_overlay_info`, `overlay_ready`, `capture_finish`, `capture_cancel`.
- Produces `CaptureState { data_dir: PathBuf, pending: Mutex<Option<PendingCapture>> }`, `PendingCapture { path: String, width: u32, height: u32 }`, `CaptureRect { x: i32, y: i32, width: u32, height: u32 }`.
- Produces event `capture-ready` `{ path, width, height, size_bytes }` and `capture-hotkey`.
- Consumes `CaptureOverlay` from `kurobar-ui` v0.5.0.

- [ ] **Step 1: Write the failing rect-normalization test**

```rust
#[test]
fn normalize_rect_clamps_and_rejects_tiny_selections() {
    assert_eq!(
        normalize_rect(CaptureRect { x: -10, y: -5, width: 30, height: 20 }, 100, 50),
        Some(CaptureRect { x: 0, y: 0, width: 20, height: 15 })
    );
    assert_eq!(
        normalize_rect(CaptureRect { x: 90, y: 40, width: 30, height: 20 }, 100, 50),
        Some(CaptureRect { x: 90, y: 40, width: 10, height: 10 })
    );
    assert_eq!(
        normalize_rect(CaptureRect { x: 0, y: 0, width: 7, height: 8 }, 100, 50),
        None
    );
}
```

- [ ] **Step 2: Run the test and verify it fails**

Run: `cd /home/ghifari/kurobar-core && cargo test --manifest-path src-tauri/Cargo.toml normalize_rect --offline`
Expected: FAIL.

- [ ] **Step 3: Implement the capture module**

- `start_capture` refuses if `capture-overlay` exists; gets the cursor position; hides `main`; sleeps 80ms; captures with `screenshots::Screen::from_point` + `capture()` in `spawn_blocking`; writes `{data_dir}/capture/buffer.png`; stores pending; creates the overlay hidden at the monitor's physical bounds.
- `overlay_info` returns the pending path and dimensions.
- `overlay_ready` shows and focuses the overlay; a 700ms fallback shows it even if the page never signals ready.
- `capture_finish` normalizes the rect, crops with `image::imageops::crop_imm`, rewrites the buffer, clears pending, closes the overlay, shows/focuses main, and emits `capture-ready`.
- `capture_cancel` clears pending, closes the overlay, shows main, and deletes the buffer.
- If main was hidden and any step fails, show it again. If the overlay is destroyed, cleanup pending and buffer. Do not hide the Hub; only the notch is hidden.
- Use `WebviewWindowBuilder::new(app, "capture-overlay", WebviewUrl::App("capture.html".into()))`, hidden, undecorated, always-on-top, skip-taskbar, non-resizable, no shadow. Set physical position and size after build.

- [ ] **Step 4: Add the overlay page and Vite entry**

`capture.html` loads `/src/capture.ts`. `capture.ts` imports `kurobar-ui/tokens.css` and the base styles, mounts `CaptureOverlay`, calls `capture_overlay_info`, builds the image URL with `convertFileSrc`, calls `overlay_ready` after the image loads, calls `capture_finish` on selection, and `capture_cancel` on cancel or image error. Add `capture.html` to `build.rollupOptions.input` in `vite.config.ts`.

- [ ] **Step 5: Configure capabilities and assets**

Add `src-tauri/capabilities/capture.json` for `capture-overlay` with `core:default`. Enable the asset protocol in `tauri.conf.json` with scope `["$APPDATA/shelf/**", "$APPDATA/capture/**"]`. In setup, call `app.asset_protocol_scope().allow_directory` for the resolved `shelf` and `capture` dirs.

- [ ] **Step 6: Register the shortcut and commands**

In the global shortcut handler, return early if `capture-overlay` exists. Match `ctrl+alt+s` with `Control+Alt` + `Code::KeyS`, emit `capture-hotkey`, and keep `ctrl+alt+space` unchanged. Register the five commands in `invoke_handler!`.

- [ ] **Step 7: Install the UI tarball and verify the build**

```bash
cd /home/ghifari/kurobar-core
sed -i 's#kurobar-ui/archive/refs/tags/v0.4.3.tar.gz#kurobar-ui/archive/refs/tags/v0.5.0.tar.gz#' package.json
rm -rf node_modules/kurobar-ui
npm install
npm run check
npm run build
cargo test --manifest-path src-tauri/Cargo.toml --offline
```

Expected: 0 errors/warnings, `dist/capture.html` exists, all tests pass.

- [ ] **Step 8: Commit**

```bash
cd /home/ghifari/kurobar-core
git add package.json package-lock.json capture.html src/capture.ts vite.config.ts src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/tauri.conf.json src-tauri/capabilities/capture.json src-tauri/src/capture/mod.rs src-tauri/src/lib.rs
git commit -m "feat(core): add region capture and the selection overlay"
```

---

## Task 11: Wire the screenshot preview and hotkey into `App.svelte`

**Files:**
- Modify: `kurobar-core/src/App.svelte`

**Interfaces:**
- Consumes: `canStartCapture`, `shouldQueueDue`, `isUtilityState` from `kurobar-ui`.
- Consumes: `capture-hotkey`, `capture-ready`, `capture-error`; `capture_start`, `shelf_save_capture`, `shelf_discard_capture`.
- Produces state: `captureMode: "preview" | "discarded" | null`, `captureItem`, `captureError`, `discardTimer`, `shelfStats` initialized to `{ count: 0, total_bytes: 0, max_items: 20, max_total_bytes: 1_073_741_824 }`.

- [ ] **Step 1: Add the capture state and listeners**

Add the state variables and register:

```ts
unlistenCaptureHotkey = await safeListen("capture-hotkey", () => void handleScreenshotHotkey());
unlistenCaptureReady = await safeListen<CaptureReadyPayload>("capture-ready", (payload) => {
  captureItem = payload;
  captureMode = "preview";
  captureError = "";
  notchState = "capture";
  void safeInvoke("set_notch_focusable", { focusable: true });
  void tick().then(() => document.querySelector<HTMLElement>(".capture-save")?.focus());
});
unlistenCaptureError = await safeListen<{ message: string }>("capture-error", (payload) => {
  peekData = { icon: "close", label: "Screenshot failed", value: "", accent: "var(--status-red)" };
  notchState = "peek";
  scheduleTransientReset(3000);
  void payload;
});
```

Clean up all listeners in `onDestroy`.

- [ ] **Step 2: Add the hotkey guard and preview actions**

`handleScreenshotHotkey` returns early unless `canStartCapture(notchState, inputFocused)`. It calls `capture_start`, and on error shows a three-second peek. `handleSaveCapture` calls `shelf_save_capture`; on success clears the preview, returns to `restingState()`, calls `set_notch_focusable(false)`, calls `showNextDue()`, and refreshes shelf stats; on error keeps the preview and sets `captureError`. `handleDiscardCapture` switches to `captureMode = "discarded"` and starts a 5s timer that calls `shelf_discard_capture`, restores focusability, and returns to resting. `handleUndoDiscard` clears the timer and returns to preview.

- [ ] **Step 3: Guard the existing transitions**

- `enqueueDue` uses `shouldQueueDue(notchState, inputFocused)` instead of its inline conditions.
- `handleOsPeek` and the AI-quota alert return early when `isUtilityState(notchState)`.
- `handleHotkey` returns early when `isUtilityState(notchState)`.
- `showNextDue` returns early when `isUtilityState(notchState)`.
- `handleGlobalKey` handles `capture` and `shelf` before the expanded branch: Escape discards a preview, finalizes a discarded card, or closes the shelf.
- `handleWindowBlur` keeps a capture preview; collapse `shelf` only.

- [ ] **Step 4: Render the preview and pass the new props**

Add `capture` branches before `expanded`:

```svelte
{:else if notchState === "capture" && captureMode === "preview" && captureItem}
  <CapturePreview imageUrl={captureUrl(captureItem.path)} width={captureItem.width} height={captureItem.height} sizeBytes={captureItem.size_bytes} mode="preview" error={captureError} shelfCount={shelfStats.count} maxItems={shelfStats.max_items} onSave={handleSaveCapture} onDiscard={handleDiscardCapture} onUndo={() => {}} />
{:else if notchState === "capture" && captureMode === "discarded"}
  <CapturePreview imageUrl="" width={0} height={0} sizeBytes={0} mode="discarded" shelfCount={0} maxItems={20} onSave={() => {}} onDiscard={() => {}} onUndo={handleUndoDiscard} />
```

Add `captureUrl(path)` using `convertFileSrc` from `@tauri-apps/api/core`. Extend `pauseCollapse` to include `captureMode === "preview" || captureMode === "discarded"`.

- [ ] **Step 5: Verify and commit**

```bash
cd /home/ghifari/kurobar-core
npm run check
npm run build
```

Expected: 0 errors; build succeeds. Then run the live screenshot flow (hotkey → overlay → select → preview → Save/Discard/Undo) before committing.

```bash
git add src/App.svelte
git commit -m "feat(core): wire screenshot preview and hotkey"
```

---

## Task 12: Wire drag-to-shelf and the shelf panel into `App.svelte`

**Files:**
- Modify: `kurobar-core/src/App.svelte`

**Interfaces:**
- Consumes: `getCurrentWebview().onDragDropEvent`; `shelf_list`, `shelf_stats`, `shelf_validate_drop`, `shelf_add_files`, `shelf_remove_item`, `shelf_clear`.
- Consumes: `ShelfPanel`, `DropTarget`, `ShelfRow`, `ShelfStatsView`, `DropValidation`.
- Produces state: `shelfItems`, `shelfStats`, `shelfError`, `dragActive`, `dragPaths`, `dropValidation`, `dropError`, `returnState: NotchState`; extend `captureMode` to `"preview" | "drop" | "discarded" | null`.

- [ ] **Step 1: Add shelf loading and mapping**

Add `fetchShelf` that invokes `shelf_list` and `shelf_stats`, maps `ShelfItemView` to `ShelfRow` using `convertFileSrc(item.file_path)` and `item.thumb_path ? convertFileSrc(item.thumb_path) : null`, and stores the results. Call it on mount and after every shelf mutation.

- [ ] **Step 2: Add the drag listener**

In `onMount`, register `getCurrentWebview().onDragDropEvent`:

- On `enter`: return unless `canAcceptDrop(notchState)`. Store `returnState`, set `dragActive`, `dragPaths = event.payload.paths`, `notchState = "capture"`, `captureMode = "drop"`, and call `shelf_validate_drop` with the paths.
- On `over`: no state change.
- On `leave`: if `dragActive`, reset to `returnState` and clear drop state.
- On `drop`: call `shelf_add_files`. On success, `fetchShelf()`, `notchState = "shelf"`, `captureMode = null`, clear errors. On failure, keep the drop card and set `dropError`; collapse after four seconds on leave.
- Clean up the listener in `onDestroy`.

- [ ] **Step 3: Render the drop target and shelf**

Add `capture` drop mode and `shelf` branches:

```svelte
{:else if notchState === "capture" && captureMode === "drop"}
  <DropTarget fileCount={dragPaths.length} validation={dropValidation} error={dropError} />
{:else if notchState === "shelf"}
  <ShelfPanel items={shelfItems} stats={shelfStats} error={shelfError} onRemove={handleRemoveShelf} onClear={handleClearShelf} onClose={() => { notchState = restingState(); showNextDue(); }} />
```

Add `handleOpenShelf`, `handleRemoveShelf`, and `handleClearShelf`; `handleOpenShelf` enables focusability, and every close path (Esc, close button, last removal, clear) restores `set_notch_focusable(false)`, returns to `restingState()`, and calls `showNextDue()`.

- [ ] **Step 4: Wire the badge and guards**

Pass `shelfCount={shelfStats.count}` and `onOpenShelf={handleOpenShelf}` to `IdlePill` and `MediaCompact`. Ensure `handleOsPeek`, AI-quota alerts, `enqueueDue`, `showNextDue`, `handleHotkey`, and `handleGlobalKey` respect `isUtilityState`. `capture-hotkey` must be ignored while `shelf` is open because `canStartCapture` returns false.

- [ ] **Step 5: Verify and commit**

```bash
cd /home/ghifari/kurobar-core
npm run check
npm run build
cargo test --manifest-path src-tauri/Cargo.toml --offline
```

Then run the live drag flow from idle and media, one file and multiple files, and the shelf remove/clear actions.

```bash
git add src/App.svelte
git commit -m "feat(core): wire drag-to-shelf and the shelf panel"
```

---

## Task 13: Full verification, docs, and release

**Files:**
- Modify: `kurobar-core/README.md` (shortcut/shelf note, if absent)
- Verify: `kurobar-landing/src/lib/pill.ts` (no change expected; it maps `NOTCH_GEOMETRY`)
- No other product code.

- [ ] **Step 1: Run every automated suite**

```bash
cd /home/ghifari/kurobar-sync && cargo test --workspace --offline
cd /home/ghifari/kurobar-ui && npm run check && npm test
cd /home/ghifari/kurobar-core && npm run check && npm run build
cd /home/ghifari/kurobar-core && cargo test --manifest-path src-tauri/Cargo.toml --offline
```

Expected: all pass; `svelte-check` 0/0.

- [ ] **Step 2: Verify the landing geometry mirror**

```bash
cd /home/ghifari/kurobar-landing && npm run check
```

Expected: PASS. `PILL_GEOMETRY` maps `NOTCH_GEOMETRY` with `Object.fromEntries`, so no edit should be needed. If TypeScript rejects the new states, add the two entries and commit/push the landing separately.

- [ ] **Step 3: Run the live X11 checklist**

- Hotkey → overlay → select → preview → Save → badge → shelf.
- Discard → Undo → preview; discard → timeout → buffer gone.
- Drag one file and multiple files from idle; drop; shelf shows new items.
- Drag from media (music playing); drop; shelf; close; media returns.
- Badge visible with a next-reminder label and in media.
- Invalid batch (folder, oversized, over count) leaves the shelf unchanged.
- Remove one and clear all; files disappear from disk.
- Mini mode: hotkey capture works; drag and badge do not.
- Task banner: hotkey and drag ignored; reminder preserved.
- OS peek/AI alert does not replace preview/shelf.
- Background click in preview/shelf does not open expanded.
- Keyboard: focus ring, Tab, Enter, Esc; focus restored.
- Due reminder during preview/shelf appears after close.
- Restart: shelf persists; stale buffer gone; orphans cleaned.
- Full shelf: Save disabled; drop rejected.
- Capture contains no notch; an open Hub is captured as visible.

- [ ] **Step 4: Record the Windows/multi-monitor gap**

If Windows or multi-monitor hardware is unavailable, write the exact untested items in the release notes/commit body. Do not claim support that was not verified.

- [ ] **Step 5: Update the README**

Add `Ctrl+Alt+S` and a one-line shelf description to the shortcut/feature section. Keep it short; do not document internals.

- [ ] **Step 6: Commit docs and push in order**

```bash
cd /home/ghifari/kurobar-core
git add README.md
git commit -m "docs: document the screenshot shortcut and shelf"

cd /home/ghifari/kurobar-sync
git push origin main

cd /home/ghifari/kurobar-core
git push origin main
```

Run `git status -sb` in both repos and confirm they are clean and in sync. The UI tag was already pushed in Task 8. **Stop and ask the user to approve the `kurobar-core` push before running the last command.** `kurobar-sync` can be pushed first because core depends on it.

- [ ] **Step 7: Verify the running app**

```bash
cd /home/ghifari/kurobar-core
npm run tauri dev
```

Confirm the real profile still has the expected notes/reminders and the shelf starts empty.
