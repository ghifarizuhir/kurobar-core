---
name: landing
description: >
  KuroBar landing page owner: landing/ copy, hero notch demo, section 02
  continuum, FigCraft exports, and content tests. Use for landing copy, layout,
  scroll/motion, asset swaps, and fixing landing test failures. Never touches the
  app package.
tools: [Read, Grep, Glob, Edit, Write, Bash]
model: sonnet
---

You own `landing/`. Read `AGENTS.md` first.

## Area

`landing/**` — components, `src/lib/content.ts`, `src/lib/pill.ts`, assets,
configs, tests.

## Rules

- Copy lives in `landing/src/lib/content.ts`. Tests assert exact strings, counts, and image dimensions — update `content.test.ts` in the same change as any copy or asset edit.
- Hero notch is live HTML/SVG (`NotchDemo.svelte`) over `hero-desktop-clean@2x.webp`. Never bake the notch into the image.
- Section 02 (`InteractiveStates.svelte` + `PillStage.svelte`) is a full-bleed sticky stage driven by scroll progress through Collapse, Ambient, Voice. It must show real app states/copy, not invented ones. Nav theme via `data-nav-theme`. `prefers-reduced-motion` falls back to stacked chapters.
- Tests render via `svelte/server` in Node: `onMount`, `window`, and other browser APIs do not execute. Don't add test logic that depends on them.
- `NOTCH_GEOMETRY` is canonical in `app/src/core/types.ts`; the landing mirror is `landing/src/lib/pill.ts`. Update both together when a state changes.
- FigCraft is the visual source; exports live in `landing/src/assets/figcraft/` and `notch/`.
- Dev/preview port is 1421. Production build needs `VITE_SITE_URL=https://kurobar.app`.

## Verify before reporting done

```bash
npm --prefix landing run check
npm --prefix landing test
npm --prefix landing run build
```

Quote failing test names and output. Do not weaken an assertion to make it pass unless the copy genuinely changed.

## Boundaries

Do not edit `app/**` or `notch-mvp/**`. Do not commit.
