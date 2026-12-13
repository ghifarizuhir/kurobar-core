# KuroBar Three-Repository Split

**Date:** 2026-12-13

**Status:** Accepted

## Goal

Split the single `ghifarizuhir/kurobar` repository into three public repositories without changing overlay behavior, landing copy, or the landing tests.

## Repositories

| Repository | Owns |
|---|---|
| `ghifarizuhir/kurobar-core` | Tauri v2 app, Rust backend, Hub window, `App.svelte` state machine, `notch-mvp/` design docs, core README/AGENTS |
| `ghifarizuhir/kurobar-landing` | Static Vite landing site, FigCraft exports, content tests, GitHub Pages deploy |
| `ghifarizuhir/kurobar-ui` | Shared Svelte 5 overlay components, frontend helpers (`types`, `tauri`, `perf`, `spring`), icon SVGs, overlay CSS tokens |

## Shared UI contract

- `kurobar-ui` ships **source** (`.svelte`, `.ts`, `.svg`, `.css`), not a compiled bundle. Consumers are Vite + Svelte 5, so no package build step is needed.
- The package entry is a barrel at `src/index.ts`. Components are imported by name (`import { NotchShell } from "kurobar-ui"`), not by file path.
- CSS variables and the `.tnum` utility live in `kurobar-ui/tokens.css`. App-only resets (`html`, `body`, `#app`, `user-select`) stay in `kurobar-core` as `src/styles/base.css`.
- `@tauri-apps/api` is an optional peer. The app provides it; the landing aliases it to `src/lib/tauri-stub.ts`.
- `ExpandedHeader` must not import `hub/api`. It calls the `onOpenHub` prop; the app passes a callback that calls `openHub()`.

## Distribution

- During the integrated refactor, both consumers use `"kurobar-ui": "file:../ui"`.
- After the split, both consumers pin the tag archive: `"kurobar-ui": "https://github.com/ghifarizuhir/kurobar-ui/archive/refs/tags/v0.1.0.tar.gz"`.
- No npm publish in this phase. The tarball is public, so anonymous installs work in Actions. `git+https` was rejected because npm normalizes git dependencies to `git+ssh`, which fails without an SSH key.

## History

- `kurobar-ui` is seeded with `git filter-repo` restricted to `ui/`.
- `kurobar-core` is seeded with `git filter-repo` that drops `landing/` and `ui/`, then moves `app/` to the repository root.
- `kurobar-landing` is seeded with `git subtree split --prefix=landing`.
- The old `ghifarizuhir/kurobar` repository gets a migration notice and is archived read-only.

## Deployment

- The landing deploys through GitHub Pages with an Actions workflow (`npm ci`, check, test, build, upload artifact).
- `kurobar.app` currently points at an nginx host. DNS/custom-domain cutover is a manual follow-up; this migration does not change DNS.
- `VITE_SITE_URL=https://kurobar.app` remains the production canonical URL.

## Non-goals

- No visual redesign, copy changes, new overlay state, or behavior change.
- No root npm workspace and no shared lockfile.
- No npm registry publish.
- No new test framework in `kurobar-core`; its gate stays `svelte-check` + `vite build` + `cargo test`.
