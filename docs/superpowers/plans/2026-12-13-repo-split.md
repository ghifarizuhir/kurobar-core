# KuroBar Three-Repository Split Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Split the single `ghifarizuhir/kurobar` repository into `kurobar-core` (Tauri app), `kurobar-landing` (static site), and `kurobar-ui` (shared Svelte overlay package), preserving history and behavior.

**Architecture:** First do the whole extraction in one integration worktree: move every overlay component plus `core/{types,tauri,perf,spring}`, icons, and CSS variables into `ui/`, and point `app/` and `landing/` at it through a `file:../ui` dependency. Verify all three packages together. Then derive three clean repositories from that branch with `git filter-repo` / `git subtree split`, switch the consumers to a pinned GitHub tag tarball, rewrite each repo's docs, and archive the old repo.

**Tech Stack:** Git (`filter-repo`, `subtree`), Vite 6, Svelte 5, TypeScript, Vitest, Tauri v2, GitHub CLI, GitHub Pages.

**Spec:** `docs/superpowers/specs/2026-12-13-repo-split-design.md`

> **Post-execution note (2026-12-13):** The dependency is installed from the GitHub tag tarball, not `git+https`, because npm normalizes git dependencies to `git+ssh`, which fails on clean CI runners without SSH keys. Treat every `git+https://github.com/ghifarizuhir/kurobar-ui.git#v0.1.0` below as `https://github.com/ghifarizuhir/kurobar-ui/archive/refs/tags/v0.1.0.tar.gz`; the spec's Distribution section is authoritative.

## Global Constraints

- Three public repositories under `ghifarizuhir`: `kurobar-core`, `kurobar-landing`, `kurobar-ui`.
- `kurobar-ui` ships source, has no build step, and is consumed as `https://github.com/ghifarizuhir/kurobar-ui/archive/refs/tags/v0.1.0.tar.gz` after the split.
- No root npm workspace and no shared lockfile. Each repo has its own `package-lock.json`.
- Overlay behavior is unchanged: fixed `560×284` window, `NOTCH_GEOMETRY`, `HOVER_OPEN_MS=140`, `MINI_HOVER_OPEN_MS=480`, `EXIT_GRACE_MS=300`, focus discipline, click-through masking.
- The landing keeps using the real app components, not a copy.
- The app lives at the root of `kurobar-core` (`src/`, `src-tauri/`); the landing lives at the root of `kurobar-landing` (`src/`); the package lives at the root of `kurobar-ui` (`src/`).
- `kurobar.app` keeps pointing at nginx during this migration. DNS/custom-domain cutover is manual; do not add a `CNAME` file.
- Old repository `ghifarizuhir/kurobar` is archived read-only after the three new repositories are verified.
- Node 22 in GitHub Actions; local Node is whatever the repo already uses.

## Review Focus

- **Hub button regression:** removing `openHub()` from `ExpandedHeader` must not leave the Hub button dead. The UI test pins the callback; Task 1's manual Tauri check confirms the real window.
- **Rare landing sections:** `Workflow*` and `Bento*` import shared components indirectly, so a missed path edit can survive the hero but fail those sections. Landing tests and the production build must pass.
- **Source-only package resolution:** consumers must resolve `.svelte`/`.ts` from `node_modules` without a build step. A fresh `npm ci` in `kurobar-core` and `kurobar-landing` is the proof; `file:../ui` must not survive the split.
- **Token split:** app resets (`html`, `body`, `#app`, `user-select`) must stay in the app, while overlay variables and `.tnum` move to the package. A missing reset or token changes layout/selection behavior.
- **Git dependency reproducibility:** the tag must be pushed, and `npm ci` must install the package from GitHub without the local `ui/` directory.
- **History integrity:** `kurobar-ui` and `kurobar-landing` must build from their filtered roots; `kurobar-core` must not contain `landing/` or `ui/`.

---

### Task 1: Extract the `ui/` package and point the app at it

**Files:**
- Create: `ui/package.json`
- Create: `ui/package-lock.json` (generated)
- Create: `ui/svelte.config.js`
- Create: `ui/tsconfig.json`
- Create: `ui/vitest.config.ts`
- Create: `ui/.gitignore`
- Create: `ui/README.md`
- Create: `ui/LICENSE`
- Create: `ui/src/index.ts`
- Create: `ui/src/vite-env.d.ts`
- Create: `ui/src/core/types.test.ts`
- Create: `ui/src/components/Icon.test.ts`
- Create: `ui/src/components/ExpandedHeader.test.ts`
- Create: `app/src/styles/base.css`
- Move: `app/src/components/**` → `ui/src/components/**`
- Move: `app/src/core/**` → `ui/src/core/**`
- Move: `app/src/assets/**` → `ui/src/assets/**`
- Move: `app/src/styles/tokens.css` → `ui/src/styles/tokens.css`
- Modify: `ui/src/components/ExpandedHeader.svelte`
- Modify: `app/src/App.svelte`
- Modify: `app/src/main.ts`
- Modify: `app/src/hub/Hub.svelte`
- Modify: `app/src/hub/ConsolePage.svelte`
- Modify: `app/src/hub/NotesPage.svelte`
- Modify: `app/src/hub/RemindersPage.svelte`
- Modify: `app/src/hub/api.ts`
- Modify: `app/package.json`
- Modify: `app/vite.config.ts`
- Modify: `.gitignore`

**Interfaces:**
- Produces: package `kurobar-ui` with a root barrel export, a `kurobar-ui/tokens.css` export, and scripts `check` and `test`.
- Produces: `ExpandedHeader` takes `onOpenHub?: () => void` and no longer imports `hub/api`.
- Produces: `app/package.json` depends on `"kurobar-ui": "file:../ui"` during integration.
- Consumes: existing component props/types; no prop renaming.

- [ ] **Step 1: Commit the plan, create the integration worktree, and establish a green baseline**

Preflight: run `git status --short` from `/home/ghifari/angernotch`. If any tracked file other than the two docs below is modified, stop and ask the user whether to commit or carry that work into the split. Do not discard it.

Run from `/home/ghifari/angernotch`:

```bash
git add docs/superpowers/specs/2026-12-13-repo-split-design.md \
  docs/superpowers/plans/2026-12-13-repo-split.md
git commit -m "docs: add the three-repository split plan"

git worktree add /home/ghifari/angernotch-split -b refactor/repo-split
cd /home/ghifari/angernotch-split
npm --prefix app install
npm --prefix landing install
npm --prefix app run check
npm --prefix landing run check
npm --prefix landing test
```

Expected: `svelte-check` reports `0 errors and 0 warnings` in both packages; landing reports `14 passed` files and `19 passed` tests.

- [ ] **Step 2: Move the shared component tree into `ui/`**

```bash
mkdir -p ui/src/styles
git mv app/src/components ui/src/components
git mv app/src/core ui/src/core
git mv app/src/assets ui/src/assets
git mv app/src/styles/tokens.css ui/src/styles/tokens.css
```

Expected tree: `ui/src/{components,core,assets,styles}`; `app/src` keeps `App.svelte`, `hub/`, `main.ts`, `vite-env.d.ts`.

- [ ] **Step 3: Split the overlay tokens from app resets**

In `ui/src/styles/tokens.css`, delete the final non-variable blocks:

```css
* {
  box-sizing: border-box;
  user-select: none;
}

html,
body,
#app {
  margin: 0;
  padding: 0;
  width: 100%;
  height: 100%;
  background: transparent;
  overflow: hidden;
  font-family: var(--font-sans);
  color: var(--ink-primary);
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
}
```

Keep `:root`, `[data-theme="instrument"]`, and `.tnum` in `ui/src/styles/tokens.css`. Create `app/src/styles/base.css` with exactly the deleted blocks.

- [ ] **Step 4: Add the package manifest and configs**

`ui/package.json`:

```json
{
  "name": "kurobar-ui",
  "version": "0.1.0",
  "private": false,
  "type": "module",
  "license": "MIT",
  "repository": {
    "type": "git",
    "url": "git+https://github.com/ghifarizuhir/kurobar-ui.git"
  },
  "svelte": "./src/index.ts",
  "exports": {
    ".": {
      "types": "./src/index.ts",
      "svelte": "./src/index.ts",
      "default": "./src/index.ts"
    },
    "./tokens.css": "./src/styles/tokens.css",
    "./package.json": "./package.json"
  },
  "files": ["src", "README.md", "LICENSE"],
  "scripts": {
    "check": "svelte-check --tsconfig ./tsconfig.json",
    "test": "vitest run"
  },
  "peerDependencies": {
    "@tauri-apps/api": "^2.2.0",
    "svelte": "^5.19.0"
  },
  "peerDependenciesMeta": {
    "@tauri-apps/api": {
      "optional": true
    }
  },
  "devDependencies": {
    "@sveltejs/vite-plugin-svelte": "^5.0.0",
    "@tauri-apps/api": "^2.2.0",
    "@testing-library/svelte": "^5.2.0",
    "jsdom": "^25.0.0",
    "svelte": "^5.19.0",
    "svelte-check": "^4.1.0",
    "typescript": "^5.7.0",
    "vite": "^6.0.0",
    "vitest": "^3.0.0"
  }
}
```

`ui/svelte.config.js`:

```js
import { vitePreprocess } from "@sveltejs/vite-plugin-svelte";

export default {
  preprocess: vitePreprocess()
};
```

`ui/tsconfig.json`:

```json
{
  "compilerOptions": {
    "target": "ESNext",
    "useDefineForClassFields": true,
    "module": "ESNext",
    "moduleResolution": "bundler",
    "resolveJsonModule": true,
    "allowJs": true,
    "checkJs": true,
    "isolatedModules": true,
    "moduleDetection": "force",
    "strict": true,
    "skipLibCheck": true,
    "noEmit": true,
    "types": ["vite/client"]
  },
  "include": ["src/**/*.ts", "src/**/*.js", "src/**/*.svelte"]
}
```

`ui/vitest.config.ts`:

```ts
import { defineConfig } from "vitest/config";
import { svelte } from "@sveltejs/vite-plugin-svelte";

export default defineConfig({
  plugins: [svelte()],
  resolve: {
    conditions: ["browser"]
  },
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.ts"]
  }
});
```

`ui/src/vite-env.d.ts`:

```ts
/// <reference types="vite/client" />
```

`ui/.gitignore`:

```gitignore
node_modules/
dist/
*.log
```

Copy the repository license: `cp LICENSE ui/LICENSE`.

`ui/README.md`:

````md
# kurobar-ui

Shared Svelte 5 overlay UI for [KuroBar](https://github.com/ghifarizuhir/kurobar-core).

## Install

```bash
npm install https://github.com/ghifarizuhir/kurobar-ui/archive/refs/tags/v0.1.0.tar.gz
```

## Use

```svelte
<script lang="ts">
  import { NotchShell, type NotchState } from "kurobar-ui";
  import "kurobar-ui/tokens.css";

  let notchState = $state<NotchState>("idle");
</script>
```

The package ships source (`.svelte`, `.ts`, `.svg`, `.css`) and needs a Vite + Svelte 5 consumer. `@tauri-apps/api` is an optional peer; browser consumers may alias it to a stub.

## Develop

```bash
npm install
npm run check
npm test
```
````

- [ ] **Step 5: Add the barrel export**

`ui/src/index.ts`:

```ts
export { default as AiUsagePanel } from "./components/AiUsagePanel.svelte";
export type { AiToolQuota } from "./components/AiUsagePanel.svelte";
export { default as BatteryGlyph } from "./components/BatteryGlyph.svelte";
export { default as EqualizerBars } from "./components/EqualizerBars.svelte";
export { default as ExpandedHeader } from "./components/ExpandedHeader.svelte";
export type { ActiveTool } from "./components/ExpandedHeader.svelte";
export { default as ExpandedShell } from "./components/ExpandedShell.svelte";
export { default as Icon } from "./components/Icon.svelte";
export type { IconName } from "./components/Icon.svelte";
export { default as IdlePill } from "./components/IdlePill.svelte";
export { default as MediaCompact } from "./components/MediaCompact.svelte";
export { default as MediaPlayerCard } from "./components/MediaPlayerCard.svelte";
export type { MediaSnapshot } from "./components/MediaPlayerCard.svelte";
export { default as MiniSlider } from "./components/MiniSlider.svelte";
export { default as NotchShell } from "./components/NotchShell.svelte";
export { default as NotesPanel } from "./components/NotesPanel.svelte";
export type { NoteItem } from "./components/NotesPanel.svelte";
export { default as QuickPeek } from "./components/QuickPeek.svelte";
export { default as RemindersPanel } from "./components/RemindersPanel.svelte";
export type { ReminderItem } from "./components/RemindersPanel.svelte";
export { default as SettingsPanel } from "./components/SettingsPanel.svelte";
export type { AppSettingsView } from "./components/SettingsPanel.svelte";
export { default as StatusFooter } from "./components/StatusFooter.svelte";
export type {
  BatterySnapshot,
  BluetoothDevice,
  VolumeSnapshot
} from "./components/StatusFooter.svelte";
export { default as TaskBanner } from "./components/TaskBanner.svelte";
export { default as UsageRing } from "./components/UsageRing.svelte";
export { default as VectorBot } from "./components/VectorBot.svelte";
export type { BotState } from "./components/VectorBot.svelte";
export { default as VoiceStage } from "./components/VoiceStage.svelte";
export { default as VolumePeek } from "./components/VolumePeek.svelte";

export {
  EXIT_GRACE_MS,
  HOVER_OPEN_MS,
  MINI_HOVER_OPEN_MS,
  NOTCH_GEOMETRY,
  OVERLAY_WIDTH,
  type NotchGeometry,
  type NotchState
} from "./core/types";
export {
  reportPerf,
  reportTransition,
  type TransitionMetrics
} from "./core/perf";
export {
  SpringPresets,
  stepSpring,
  type SpringConfig,
  type SpringState
} from "./core/spring";
export { hasTauri, safeInvoke, safeListen, setFocusGuard } from "./core/tauri";
```

- [ ] **Step 6: Add package tests**

`ui/src/core/types.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { NOTCH_GEOMETRY, OVERLAY_WIDTH } from "./types";

describe("overlay geometry", () => {
  it("keeps the window and state geometry pinned", () => {
    expect(OVERLAY_WIDTH).toBe(560);
    expect(NOTCH_GEOMETRY.mini).toEqual({ width: 96, height: 6, radius: 3, earSize: 0 });
    expect(NOTCH_GEOMETRY.expanded).toEqual({ width: 520, height: 265, radius: 32, earSize: 10 });
  });
});
```

`ui/src/components/Icon.test.ts`:

```ts
import { render } from "svelte/server";
import { describe, expect, it } from "vitest";
import Icon from "./Icon.svelte";

describe("Icon", () => {
  it("renders the named icon as inline SVG", () => {
    const { body } = render(Icon, { props: { name: "play" } });
    expect(body).toContain("<svg");
    expect(body).toContain('aria-hidden="true"');
  });
});
```

`ui/src/components/ExpandedHeader.test.ts`:

```ts
// @vitest-environment jsdom
import { fireEvent, render } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";
import ExpandedHeader from "./ExpandedHeader.svelte";

describe("ExpandedHeader", () => {
  it("invokes the Hub callback without importing the app", async () => {
    const onOpenHub = vi.fn();
    const { getByRole } = render(ExpandedHeader, {
      clock: "18:59",
      dateLabel: "Sun, Dec 13",
      activeTool: "home",
      onSelectTool: vi.fn(),
      onOpenHub
    });

    await fireEvent.click(getByRole("button", { name: "Open Hub" }));
    expect(onOpenHub).toHaveBeenCalledOnce();
  });
});
```

- [ ] **Step 7: Decouple `ExpandedHeader` from the Hub API**

In `ui/src/components/ExpandedHeader.svelte`, delete:

```ts
import { openHub } from "../hub/api";
```

and in the Hub button handler replace:

```ts
void openHub();
onOpenHub?.();
```

with:

```ts
onOpenHub?.();
```

Keep the `onOpenHub?: () => void` prop.

- [ ] **Step 8: Point the app at the package**

`app/package.json` dependencies:

```json
"dependencies": {
  "@tauri-apps/api": "^2.2.0",
  "kurobar-ui": "file:../ui"
}
```

`app/src/App.svelte` import block (replace the old `./components/*` and `./core/*` imports):

```ts
import { onDestroy, onMount } from "svelte";
import {
  AiUsagePanel,
  ExpandedShell,
  IdlePill,
  MediaCompact,
  MediaPlayerCard,
  NotchShell,
  NotesPanel,
  QuickPeek,
  RemindersPanel,
  SettingsPanel,
  TaskBanner,
  VoiceStage,
  VolumePeek,
  safeInvoke,
  safeListen,
  type ActiveTool,
  type AiToolQuota,
  type AppSettingsView,
  type BatterySnapshot,
  type BluetoothDevice,
  type IconName,
  type MediaSnapshot,
  type NotchState,
  type ReminderItem,
  type VolumeSnapshot
} from "kurobar-ui";
import { openHub } from "./hub/api";
```

In the `onOpenHub` callback of `<ExpandedShell>`, add `void openHub();` before resetting the state:

```ts
onOpenHub={() => {
  void openHub();
  activeTool = "home";
  inputFocused = false;
  sliderDragging = false;
  notchState = restingState();
}}
```

`app/src/main.ts` imports:

```ts
import { mount } from "svelte";
import "kurobar-ui/tokens.css";
import "./styles/base.css";
```

Replace `app/src/hub` imports:

- `Hub.svelte`: `import { Icon, type IconName } from "kurobar-ui";`
- `ConsolePage.svelte`, `NotesPage.svelte`, `RemindersPage.svelte`: `import { Icon } from "kurobar-ui";`
- `api.ts`: `import { safeInvoke } from "kurobar-ui";`

- [ ] **Step 9: Update the app Vite config and gitignore**

In `app/vite.config.ts`, add:

```ts
optimizeDeps: {
  exclude: ["kurobar-ui"]
},
```

and add `fs: { allow: [".."] }` inside `server` (needed while the dependency is a `file:` symlink).

In `.gitignore`, add `ui/node_modules/` and `ui/dist/` next to the existing app/landing entries.

- [ ] **Step 10: Install and verify the integrated extraction**

```bash
npm --prefix ui install
npm --prefix app install
npm --prefix ui run check
npm --prefix ui test
npm --prefix app run check
npm --prefix app run build
```

Expected: UI `svelte-check` 0 errors/warnings, 3 test files pass; app `svelte-check` 0 errors/warnings; `vite build` completes.

Manual Tauri smoke check (a display is available at `:0`):

```bash
npm --prefix app run tauri dev
```

Expand the notch, click the Hub button, and confirm the Hub window opens and the overlay resets. Close the dev process afterward.

- [ ] **Step 11: Commit the extraction**

```bash
git add -A
git commit -m "refactor(ui): extract shared overlay components into a package"
```

Expected: one commit; `git status --short` is empty.

---

### Task 2: Point the landing at the package

**Files:**
- Modify: `landing/package.json`
- Modify: `landing/package-lock.json` (generated)
- Modify: `landing/src/main.ts`
- Modify: `landing/src/components/InteractiveStates.svelte`
- Modify: `landing/src/components/NotchLive.svelte`
- Modify: `landing/src/components/bento/BentoShell.svelte`
- Modify: `landing/src/components/bento/BentoNotes.svelte`
- Modify: `landing/src/components/bento/BentoQuota.svelte`
- Modify: `landing/src/components/bento/BentoMedia.svelte`
- Modify: `landing/src/components/workflow/WorkflowSpeak.svelte`
- Modify: `landing/src/components/workflow/WorkflowContinue.svelte`
- Modify: `landing/src/components/workflow/WorkflowTrigger.svelte`
- Modify: `landing/vite.config.ts`

**Interfaces:**
- Consumes: `kurobar-ui` barrel exports and `kurobar-ui/tokens.css` from Task 1.
- Produces: no `../app/src` imports remain in `landing/src`.

- [ ] **Step 1: Add the local dependency and install**

`landing/package.json`:

```json
"dependencies": {
  "@fontsource-variable/plus-jakarta-sans": "^5.3.1",
  "@fontsource/ibm-plex-mono": "^5.3.2",
  "@fontsource/inter": "^5.3.1",
  "kurobar-ui": "file:../ui"
}
```

Run: `npm --prefix landing install`

- [ ] **Step 2: Replace the relative app imports**

Use these exact imports:

`InteractiveStates.svelte`:

```ts
import type { IconName } from "kurobar-ui";
```

`NotchLive.svelte`:

```ts
import {
  IdlePill,
  MediaCompact,
  NotchShell,
  QuickPeek,
  TaskBanner,
  VoiceStage,
  VolumePeek,
  type BotState,
  type IconName,
  type NotchState
} from "kurobar-ui";
```

`bento/BentoShell.svelte`:

```ts
import {
  ExpandedShell,
  type BatterySnapshot,
  type BluetoothDevice,
  type VolumeSnapshot
} from "kurobar-ui";
```

`bento/BentoNotes.svelte`:

```ts
import { NotesPanel } from "kurobar-ui";
```

`bento/BentoQuota.svelte`:

```ts
import { AiUsagePanel } from "kurobar-ui";
```

`bento/BentoMedia.svelte`:

```ts
import { MediaPlayerCard } from "kurobar-ui";
```

`workflow/WorkflowSpeak.svelte`:

```ts
import { EqualizerBars, VectorBot } from "kurobar-ui";
```

`workflow/WorkflowContinue.svelte`:

```ts
import { Icon, NotchShell } from "kurobar-ui";
```

`workflow/WorkflowTrigger.svelte`:

```ts
import { IdlePill, NotchShell } from "kurobar-ui";
```

Remove the now-unused `import type` lines from the same files. Do not change `landing/src/components/VectorBot.svelte` or `landing/src/lib/spring.ts`; those are landing-specific.

- [ ] **Step 3: Load the package tokens and exclude it from prebundling**

In `landing/src/main.ts`, add before the landing tokens:

```ts
import "kurobar-ui/tokens.css";
```

Final import order:

```ts
import { mount } from "svelte";
import App from "./App.svelte";
import "@fontsource-variable/plus-jakarta-sans";
import "@fontsource/ibm-plex-mono/500.css";
import "@fontsource/inter/latin-600.css";
import "kurobar-ui/tokens.css";
import "./styles/tokens.css";
import "./styles/global.css";
```

In `landing/vite.config.ts`, add:

```ts
optimizeDeps: {
  exclude: ["kurobar-ui"]
},
```

Keep `server.fs.allow: [".."]` for now; it is required while `kurobar-ui` is a `file:` symlink.

In `landing/vitest.config.ts`, add the same `@tauri-apps/api/core` and `@tauri-apps/api/event` aliases used by `vite.config.ts` so the shared helpers resolve in tests:

```ts
import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";
import { svelte } from "@sveltejs/vite-plugin-svelte";

const tauriStub = fileURLToPath(new URL("./src/lib/tauri-stub.ts", import.meta.url));

export default defineConfig({
  plugins: [svelte()],
  resolve: {
    alias: {
      "@tauri-apps/api/core": tauriStub,
      "@tauri-apps/api/event": tauriStub
    }
  },
  test: {
    environment: "node",
    include: ["src/**/*.test.ts"]
  }
});
```

- [ ] **Step 4: Verify the landing against the package**

```bash
npm --prefix landing run check
npm --prefix landing test
VITE_SITE_URL=https://kurobar.app npm --prefix landing run build
```

Expected: `svelte-check` 0 errors/warnings; `14 passed` files / `19 passed` tests; build succeeds and `landing/dist/index.html` contains `./favicon.svg` and `./assets/`.

- [ ] **Step 5: Commit the landing refactor**

```bash
git add -A
git commit -m "refactor(landing): consume the shared kurobar-ui package"
```

Expected: `git status --short` is empty.

---

### Task 3: Create and publish `kurobar-ui`

**Files:**
- Derived repository: `/home/ghifari/kurobar-ui`
- Source: `refactor/repo-split` branch, `ui/` subtree

**Interfaces:**
- Produces: GitHub repo `ghifarizuhir/kurobar-ui`, default branch `main`, tag `v0.1.0`.
- Produces: a clean `npm ci` install with 0 errors.

- [ ] **Step 1: Seed the repo with only the `ui/` history**

```bash
git clone --single-branch --branch refactor/repo-split /home/ghifari/angernotch /home/ghifari/kurobar-ui
cd /home/ghifari/kurobar-ui
git filter-repo --path ui/
git filter-repo --force --path-rename ui/:
git branch -m main
```

Expected: repository root contains `package.json`, `src/`, `README.md`, `LICENSE`, `.gitignore`; no `app/` or `landing/`.

- [ ] **Step 2: Verify the standalone package**

```bash
npm ci
npm run check
npm test
npm pack --dry-run
```

Expected: `svelte-check` 0 errors/warnings; 3 test files pass; `npm pack --dry-run` lists `src/index.ts`, `src/styles/tokens.css`, at least one `src/assets/icons/*.svg`, `README.md`, and `LICENSE`.

- [ ] **Step 3: Publish the repository and tag**

```bash
gh repo create ghifarizuhir/kurobar-ui --public \
  --description "Shared Svelte 5 overlay UI for KuroBar"
git remote add origin https://github.com/ghifarizuhir/kurobar-ui.git
git push -u origin main
git tag v0.1.0
git push origin v0.1.0
```

Expected: `git ls-remote --tags origin` shows `v0.1.0`; `gh repo view ghifarizuhir/kurobar-ui --json defaultBranchRef` reports `main`.

---

### Task 4: Create and publish `kurobar-core`

**Files:**
- Derived repository: `/home/ghifari/kurobar-core`
- Source: `refactor/repo-split` branch without `landing/` and `ui/`, with `app/` at the root
- Modify: `package.json`
- Modify: `.gitignore`
- Modify: `README.md`
- Modify: `AGENTS.md`
- Modify: `ONBOARDING.md`
- Modify: `.claude/agents/hub.md`
- Modify: `.claude/agents/overlay-guard.md`
- Modify: `.claude/agents/rust-core.md`
- Modify: `.claude/agents/svelte-ui.md`
- Delete: `.claude/agents/landing.md`
- Modify: `vite.config.ts`

**Interfaces:**
- Consumes: `ghifarizuhir/kurobar-ui#v0.1.0` from Task 3.
- Produces: standalone Tauri app at the repo root; no `landing/`, `ui/`, or `file:../ui`.

- [ ] **Step 1: Seed the core repo and move `app/` to the root**

```bash
git clone --single-branch --branch refactor/repo-split /home/ghifari/angernotch /home/ghifari/kurobar-core
cd /home/ghifari/kurobar-core
git filter-repo --invert-paths --path landing --path ui
git filter-repo --force --path-rename app/:
git branch -m main
```

Expected root: `src/`, `src-tauri/`, `notch-mvp/`, `assets/`, `docs/`, `README.md`, `AGENTS.md`, `package.json`; no `app/`, `landing/`, or `ui/`.

- [ ] **Step 2: Switch the package dependency and metadata**

`package.json`:

```json
{
  "name": "kurobar-core",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "vite build",
    "preview": "vite preview",
    "check": "svelte-check --tsconfig ./tsconfig.json",
    "tauri": "tauri"
  },
  "dependencies": {
    "@tauri-apps/api": "^2.2.0",
    "kurobar-ui": "https://github.com/ghifarizuhir/kurobar-ui/archive/refs/tags/v0.1.0.tar.gz"
  },
  "devDependencies": {
    "@sveltejs/vite-plugin-svelte": "^5.0.0",
    "@tauri-apps/cli": "^2.2.0",
    "svelte": "^5.19.0",
    "svelte-check": "^4.1.0",
    "typescript": "^5.7.0",
    "vite": "^6.0.0"
  }
}
```

In `vite.config.ts`, remove `fs: { allow: [".."] }`; keep `optimizeDeps.exclude: ["kurobar-ui"]`.

Replace `.gitignore` with root-relative paths:

```gitignore
# Local references (never track or publish)
reference/

# Node / Vite build outputs
node_modules/
dist/
.svelte-kit/

# Rust / Tauri build outputs
src-tauri/target/
src-tauri/gen/

# Secrets, local databases, and OS artifacts
.env
.env.*
*.db
*.sqlite
*.sqlite3
*.log
.DS_Store
Thumbs.db

# Local agent, skill, and review tooling
/.agents/
/.claude/settings.local.json
/.claude/skills/
/.impeccable/
/skills-lock.json
```

- [ ] **Step 3: Rewrite the core docs for a single-package repo**

`README.md`:
- Retitle the project as the KuroBar app/core repository.
- Remove the `landing/` structure entry and the landing development section.
- List `src/` (Svelte frontend), `src-tauri/` (Rust backend), `notch-mvp/` (design docs), and `kurobar-ui` (shared overlay UI) in Project Structure.
- Change commands from `npm --prefix app ...` to `npm ...` and from `cargo test --manifest-path app/src-tauri/Cargo.toml` to `src-tauri/Cargo.toml`.
- Add links to `https://github.com/ghifarizuhir/kurobar-landing` and `https://github.com/ghifarizuhir/kurobar-ui`.

`AGENTS.md`:
- Replace the intro: `kurobar-core` owns the Tauri app; `kurobar-ui` owns overlay components; `kurobar-landing` owns the site.
- Replace paths: `app/src/...` → `src/...`, `app/src-tauri/...` → `src-tauri/...`.
- Update commands to run from the repo root.
- Remove the landing-specific section and the `landing` agent row.
- In the agent ownership table, keep `overlay-guard` and `svelte-ui` for `src/App.svelte`, Hub, and backend work, but state that shell/panel components live in `kurobar-ui`; a shared-UI change is made there and lands here as a dependency tag bump.
- State that `src/components/**`, `src/core/{types,tauri,perf,spring}.ts`, `src/assets/icons/**`, and `src/styles/tokens.css` now live in `kurobar-ui`; change them there and bump the dependency tag.
- Keep the overlay invariants and skill routing sections, adjusting only paths.

`ONBOARDING.md`:
- Update the repository URL to `kurobar-core`.
- Replace clone/install/check commands with `npm install`, `npm run check`, `cargo test --manifest-path src-tauri/Cargo.toml --offline`.
- Remove landing-only bullets and the landing baseline command.
- Add: shared overlay UI changes go to `kurobar-ui`, then `kurobar-core` updates its pinned tag.

`.claude/agents/*.md`:
- In `hub.md`, `overlay-guard.md`, `rust-core.md`, and `svelte-ui.md`, replace `app/src/` with `src/` and `app/src-tauri/` with `src-tauri/`.
- In `overlay-guard.md` and `svelte-ui.md`, replace the component ownership lists with: `NotchShell`, `IdlePill`, `ExpandedShell`, and the overlay panels now live in `kurobar-ui`; changes there are made in that repo and consumed by bumping the tag in `kurobar-core`.
- Delete `.claude/agents/landing.md`.

- [ ] **Step 4: Install, verify, and commit**

```bash
npm install
npm run check
npm run build
cargo test --manifest-path src-tauri/Cargo.toml --offline
git add -A
git commit -m "chore(core): stand alone as the kurobar-core repository"
```

Expected: `svelte-check` 0 errors/warnings; `vite build` succeeds; Cargo tests pass (the exact number is whatever the existing backend reports); no `file:../ui` remains in `package.json` or `package-lock.json`.

- [ ] **Step 5: Publish and verify from a clean clone**

```bash
gh repo create ghifarizuhir/kurobar-core --public \
  --description "KuroBar desktop overlay for Linux and Windows (Tauri v2 + Svelte 5)"
git remote add origin https://github.com/ghifarizuhir/kurobar-core.git
git push -u origin main

rm -rf /tmp/opencode/verify-core
git clone https://github.com/ghifarizuhir/kurobar-core.git /tmp/opencode/verify-core
npm --prefix /tmp/opencode/verify-core ci
npm --prefix /tmp/opencode/verify-core run check
npm --prefix /tmp/opencode/verify-core run build
```

Expected: `npm ci` installs `kurobar-ui` from GitHub with no local `ui/`; check/build pass.

---

### Task 5: Create and publish `kurobar-landing`

**Files:**
- Derived repository: `/home/ghifari/kurobar-landing`
- Source: `split/landing` branch
- Modify: `package.json`
- Modify: `package-lock.json` (generated)
- Modify: `src/lib/content.ts`
- Modify: `src/lib/content.test.ts`
- Modify: `vite.config.ts`
- Modify: `vitest.config.ts`
- Create: `README.md`
- Create: `LICENSE`
- Create: `.gitignore`
- Create: `AGENTS.md`
- Create: `.claude/agents/landing.md`
- Create: `.github/workflows/deploy.yml`

**Interfaces:**
- Consumes: `ghifarizuhir/kurobar-ui#v0.1.0` from Task 3.
- Produces: standalone landing repo at the root; no `../app/src` paths and no `file:../ui`.

- [ ] **Step 1: Seed the landing repo from subtree history**

```bash
cd /home/ghifari/angernotch
git subtree split --prefix=landing -b split/landing refactor/repo-split
git clone --single-branch --branch split/landing /home/ghifari/angernotch /home/ghifari/kurobar-landing
cd /home/ghifari/kurobar-landing
git branch -m main
```

Expected root: `src/`, `public/`, `index.html`, `package.json`, `vite.config.ts`, `vitest.config.ts`; no `app/`.

- [ ] **Step 2: Pin the package and clean the local-only config**

`package.json` dependency:

```json
"kurobar-ui": "https://github.com/ghifarizuhir/kurobar-ui/archive/refs/tags/v0.1.0.tar.gz"
```

Run: `npm install`

In `vite.config.ts`, remove `server.fs.allow` (the package is now installed under `node_modules`). Keep `server.port: 1421`, `allowedHosts`, and `optimizeDeps.exclude: ["kurobar-ui"]`.

In `vitest.config.ts`, keep the `@tauri-apps/api` aliases, the `svelte()` plugin, and `environment: "node"`. There is no `fs.allow` left after Task 2.

- [ ] **Step 3: Update the repository links and tests**

`src/lib/content.ts`:

```ts
repo: 'https://github.com/ghifarizuhir/kurobar-core',
docs: 'https://github.com/ghifarizuhir/kurobar-core#readme',
designSystem: 'https://github.com/ghifarizuhir/kurobar-core/blob/main/notch-mvp/DESIGN.md',
architecture: 'https://github.com/ghifarizuhir/kurobar-core/blob/main/notch-mvp/ARCHITECTURE.md',
releases: 'https://github.com/ghifarizuhir/kurobar-core/releases'
```

`src/lib/content.test.ts` must assert the same five URLs exactly.

- [ ] **Step 4: Add the landing repo docs and deploy workflow**

`README.md`:

````md
# kurobar-landing

Static marketing site for [KuroBar](https://github.com/ghifarizuhir/kurobar-core), built with Vite 6 + Svelte 5.

The live notch demos import the real overlay components from `kurobar-ui`, pinned to a release tag.

## Develop

```bash
npm install
npm run dev
npm run check
npm test
```

## Build

```bash
VITE_SITE_URL=https://kurobar.app npm run build
```

Output is `dist/`. Production builds must set `VITE_SITE_URL` so canonical and Open Graph URLs are absolute.

## Shared UI updates

When `kurobar-ui` changes:

```bash
npm install https://github.com/ghifarizuhir/kurobar-ui/archive/refs/tags/<new-tag>.tar.gz
npm run check && npm test && npm run build
```

## Deploy

`.github/workflows/deploy.yml` publishes `dist/` to GitHub Pages on every push to `main`.

`kurobar.app` still points at the nginx host during the migration; DNS/custom-domain cutover is manual.
````

`LICENSE`: copy the MIT license text from the old repo root.

`.gitignore`:

```gitignore
node_modules/
dist/
*.log
.DS_Store
```

`AGENTS.md`: landing-only guardrails copied from the old root `AGENTS.md` (hero notch is live HTML; section 02 scroll story; copy lives in `src/lib/content.ts`; tests assert exact strings/counts; FigCraft is the visual source; `prefers-reduced-motion` fallback; no app or `notch-mvp` edits). Commands are `npm ...` from the repo root, and shared component changes go to `kurobar-ui`.

`.claude/agents/landing.md`: copy the old agent definition, replace `landing/` paths with root paths, commands with `npm run check`, `npm test`, `npm run build`, and state that `app/**` and `notch-mvp/**` now live in `kurobar-ui`/`kurobar-core`.

`.github/workflows/deploy.yml`:

```yaml
name: Deploy landing

on:
  push:
    branches: [main]
  workflow_dispatch:

permissions:
  contents: read
  pages: write
  id-token: write

concurrency:
  group: pages
  cancel-in-progress: true

jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with:
          node-version: 22
          cache: npm
      - uses: actions/configure-pages@v5
      - run: npm ci
      - run: npm run check
      - run: npm test
      - run: npm run build
        env:
          VITE_SITE_URL: https://kurobar.app
      - uses: actions/upload-pages-artifact@v3
        with:
          path: dist

  deploy:
    needs: build
    runs-on: ubuntu-latest
    environment:
      name: github-pages
      url: ${{ steps.deployment.outputs.page_url }}
    steps:
      - id: deployment
        uses: actions/deploy-pages@v4
```

- [ ] **Step 5: Verify and commit**

```bash
npm run check
npm test
VITE_SITE_URL=https://kurobar.app npm run build
git add -A
git commit -m "chore(landing): stand alone as the kurobar-landing repository"
```

Expected: `svelte-check` 0 errors/warnings; 14 test files / 19 tests pass; build succeeds; `grep -rn "app/src\|file:../ui" src package.json` returns nothing.

- [ ] **Step 6: Publish, enable Pages, and deploy**

```bash
gh repo create ghifarizuhir/kurobar-landing --public \
  --description "KuroBar marketing site"
git remote add origin https://github.com/ghifarizuhir/kurobar-landing.git
git push -u origin main

gh api --method POST repos/ghifarizuhir/kurobar-landing/pages -f build_type=workflow
gh workflow run deploy.yml
gh run list --workflow=deploy.yml --limit=3
```

If the Pages API reports that Pages is already enabled, use `--method PUT` for the same endpoint. If the push-triggered run failed at the deploy step because Pages was not enabled yet, run `gh workflow run deploy.yml` and watch the new run:

```bash
gh run watch <run-id> --exit-status
```

Expected: build and deploy jobs are green; `gh api repos/ghifarizuhir/kurobar-landing/pages --jq .html_url` returns the Pages URL.

- [ ] **Step 7: Verify from a clean clone and in the browser**

```bash
rm -rf /tmp/opencode/verify-landing
git clone https://github.com/ghifarizuhir/kurobar-landing.git /tmp/opencode/verify-landing
npm --prefix /tmp/opencode/verify-landing ci
npm --prefix /tmp/opencode/verify-landing run check
npm --prefix /tmp/opencode/verify-landing test
VITE_SITE_URL=https://kurobar.app npm --prefix /tmp/opencode/verify-landing run build
```

Then run the preview server on port 1421 and use an available browser tool to check:

- The hero notch renders and the page has no horizontal overflow at 1280px and 1440px.
- Section 02 scrolls through Collapse, Ambient, Voice, Everyday without missing panels.
- The Workflow section renders the VectorBot and pill states.
- `prefers-reduced-motion` falls back to stacked chapters.

Expected: no broken images, no console errors, no unstyled shared components.

---

### Task 6: Archive the old repository and run final checks

**Files:**
- Modify: `/home/ghifari/angernotch/README.md`
- Derived repositories: all three final repos

- [ ] **Step 1: Verify the three repositories are clean and independent**

```bash
for repo in /home/ghifari/kurobar-core /home/ghifari/kurobar-landing /home/ghifari/kurobar-ui; do
  git -C "$repo" status --short
  git -C "$repo" remote -v
  git -C "$repo" log --oneline -3
done

grep -rn "file:../ui\|\.\./app/src" /home/ghifari/kurobar-core /home/ghifari/kurobar-landing /home/ghifari/kurobar-ui \
  --exclude-dir=node_modules --exclude-dir=.git --exclude-dir=dist
```

Expected: all working trees clean; each repo has only its own `origin`; the grep returns no matches.

- [ ] **Step 2: Add the migration notice to the old repository**

On `main` in `/home/ghifari/angernotch`, prepend this to `README.md`:

```md
> **This repository is archived.** Development moved to:
> - App: https://github.com/ghifarizuhir/kurobar-core
> - Landing: https://github.com/ghifarizuhir/kurobar-landing
> - Shared UI: https://github.com/ghifarizuhir/kurobar-ui
```

```bash
git add README.md
git commit -m "docs: point to the split repositories"
git push origin main
```

- [ ] **Step 3: Archive the old repository**

```bash
gh repo archive ghifarizuhir/kurobar --yes
gh repo view ghifarizuhir/kurobar --json isArchived
```

Expected: `{"isArchived":true}`.

- [ ] **Step 4: Final acceptance**

```bash
gh repo view ghifarizuhir/kurobar-core --json defaultBranchRef,visibility
gh repo view ghifarizuhir/kurobar-landing --json defaultBranchRef,visibility
gh repo view ghifarizuhir/kurobar-ui --json defaultBranchRef,visibility
gh run list --repo ghifarizuhir/kurobar-landing --workflow=deploy.yml --limit=1
```

Expected: all three repos are public with `main`; the latest deploy run is `completed success`; the landing Pages URL returns HTTP 200.

---

## Execution Handoff

Plan complete and saved to `docs/superpowers/plans/2026-12-13-repo-split.md`. Review the decisions above, especially:

- `kurobar-ui` ships source and is consumed by Git tag, not npm.
- `kurobar-core` moves the app to the repository root.
- GitHub Pages is added, but DNS for `kurobar.app` stays on nginx until you change it.
- The old repository is archived read-only.

After review, choose the execution method: subagent-driven (fresh context per task) or native (implemented in this session).
