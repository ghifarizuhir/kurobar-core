# kurobar Landing Page Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the kurobar marketing landing page as a separate static Vite 6 + Svelte 5 site in `landing/`, matching the approved FigCraft desktop design at 1440px.

**Architecture:** A standalone Svelte single-page app with section components, typed content data, shared UI primitives, and exported FigCraft mockup assets. CSS variables carry the landing design tokens; there is no backend, routing, or Tauri dependency. Marketing chrome is HTML/CSS/Svelte; complex app mockups are pre-exported images.

**Tech Stack:** Vite 6, Svelte 5, TypeScript, Vitest (SSR render tests), `svelte-check`, Fontsource (Plus Jakarta Sans + IBM Plex Mono), static build to `landing/dist`.

**Spec:** `docs/superpowers/specs/2026-12-12-landing-page-design.md`

## Global Constraints

- Target desktop 1440px first; content container 1200px; verify 1280 and 1440. Pixel-perfect mobile is out of scope; add only a basic `<1024px` fallback.
- The landing project lives in `landing/`; do not modify `app/` or `src-tauri/`.
- No backend, no router, no Tauri imports, no CSS framework.
- Copy and FigCraft values are exact. `Coming soon` CTAs are non-links with `aria-disabled="true"`; primary CTA is `Star on GitHub` linking to `https://github.com/ghifarizuhir/kurobar`.
- License is MIT; add a root `LICENSE` and a short README license line.
- Fonts: Plus Jakarta Sans for UI/display, IBM Plex Mono 500 for technical labels; no more than 5 text sizes per view.
- Section order: Nav, Hero, Interactive States (`#features`), Bento, Workflow (`#workflow`), Architecture (`#specs`), Footer.
- Use the exact FigCraft frame ids listed in the tasks for asset exports.
- Respect `prefers-reduced-motion`; no layout-property animations.
- Every `<img>` has descriptive alt text; decorative marks are `aria-hidden="true"`.
- Tests use `render` from `svelte/server`; no jsdom/browser test dependency.

## Review Focus

- **Horizontal overflow at 1280px:** a fixed 1200px content column plus 120px padding must not force scroll. The final task checks the browser at 1280 and 1440.
- **Disabled CTA semantics:** the nav, hero, and footer `Coming soon` controls must render as non-links with `aria-disabled="true"`, never as dead `<a href="#">` links. Tested in Task 3 and in each section test.
- **Anchor/nav overlap:** sticky nav can cover section headings when jumping. Every section gets `scroll-margin-top: 96px`; checked in the final task.
- **Image distortion:** exported WebP slots must keep their aspect ratio; use `width/height` attributes plus CSS `aspect-ratio`/`object-fit`. Checked visually in the final task.
- **Font fallback / failed asset:** if Fontsource or an export is missing, the page must still build and render readable fallback text. Task 1 and Task 2 fail loudly on missing files; final visual check confirms the real font and images.
- **Reduced motion:** entrance/scroll behavior must be disabled under `prefers-reduced-motion: reduce`. Implemented in Task 1 CSS and checked in Task 10.

---

### Task 1: Scaffold the landing app and design tokens

**Files:**
- Create: `landing/package.json`
- Create: `landing/vite.config.ts`
- Create: `landing/vitest.config.ts`
- Create: `landing/svelte.config.js`
- Create: `landing/tsconfig.json`
- Create: `landing/index.html`
- Create: `landing/src/main.ts`
- Create: `landing/src/App.svelte`
- Create: `landing/src/vite-env.d.ts`
- Create: `landing/src/styles/tokens.css`
- Create: `landing/src/styles/global.css`
- Create: `landing/src/App.test.ts`

**Interfaces:**
- Produces: scripts `dev` (port 1421), `build`, `preview`, `check`, `test`; a mounted `App` at `#app`; CSS tokens `--bg`, `--bg-subtle`, `--ink`, `--ink-2`, `--ink-3`, `--ink-4`, `--border`, `--border-strong`, `--accent`, `--green`, `--dark`, `--dark-ink`, `--dark-ink-2`, `--dark-border`; base classes `.container`, `.section`, `.section--subtle`, `.skip-link`.

- [ ] **Step 1: Create the project config and install dependencies**

`landing/package.json`:
```json
{
  "name": "kurobar-landing",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": {
    "dev": "vite --port 1421",
    "build": "vite build",
    "preview": "vite preview --port 1421",
    "check": "svelte-check --tsconfig ./tsconfig.json",
    "test": "vitest run"
  },
  "dependencies": {
    "@fontsource-variable/plus-jakarta-sans": "^5.3.1",
    "@fontsource/ibm-plex-mono": "^5.3.2"
  },
  "devDependencies": {
    "@sveltejs/vite-plugin-svelte": "^5.0.0",
    "svelte": "^5.19.0",
    "svelte-check": "^4.1.0",
    "typescript": "^5.7.0",
    "vite": "^6.0.0",
    "vitest": "^3.0.0"
  }
}
```

`landing/vite.config.ts`:
```ts
import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

export default defineConfig({
  base: './',
  plugins: [svelte()],
  server: { port: 1421 }
});
```

`landing/vitest.config.ts`:
```ts
import { defineConfig } from 'vitest/config';
import { svelte } from '@sveltejs/vite-plugin-svelte';

export default defineConfig({
  plugins: [svelte()],
  test: { environment: 'node', include: ['src/**/*.test.ts'] }
});
```

`landing/svelte.config.js`:
```js
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';

export default { preprocess: vitePreprocess() };
```

`landing/tsconfig.json`:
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

Run:
```bash
npm --prefix landing install
```

- [ ] **Step 2: Write the failing smoke test**

`landing/src/App.test.ts`:
```ts
import { describe, expect, it } from 'vitest';
import { render } from 'svelte/server';
import App from './App.svelte';

describe('App shell', () => {
  it('renders a main landmark', () => {
    const { body } = render(App);
    expect(body).toContain('<main');
  });
});
```

- [ ] **Step 3: Run the test to verify it fails**

Run: `npm --prefix landing test`
Expected: FAIL — cannot resolve `./App.svelte` or no `<main>`.

- [ ] **Step 4: Create the app shell, styles, and entry point**

`landing/src/App.svelte`:
```svelte
<main id="main">
  <h1>kurobar landing</h1>
</main>
```

`landing/src/main.ts`:
```ts
import { mount } from 'svelte';
import App from './App.svelte';
import '@fontsource-variable/plus-jakarta-sans';
import '@fontsource/ibm-plex-mono/500.css';
import './styles/tokens.css';
import './styles/global.css';

const app = mount(App, { target: document.getElementById('app')! });
export default app;
```

`landing/src/vite-env.d.ts`:
```ts
/// <reference types="vite/client" />
```

`landing/index.html`:
```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>kurobar</title>
    <meta name="theme-color" content="#080B0F" />
  </head>
  <body>
    <div id="app"></div>
    <script type="module" src="/src/main.ts"></script>
  </body>
</html>
```

`landing/src/styles/tokens.css` must define the tokens from the spec: colors, typography variables, `--r-card: 16px`, `--container: 1200px`, `--font-sans: 'Plus Jakarta Sans Variable', system-ui, sans-serif`, and `--font-mono: 'IBM Plex Mono', ui-monospace, monospace`. Set body defaults in `global.css`; include `*, *::before, *::after { box-sizing: border-box; }`, margin reset, `.container { width: min(var(--container), 100% - 2 * clamp(32px, 8vw, 120px)); margin-inline: auto; }`, `.section { padding-block: 64px; }`, `.section--subtle { background: var(--bg-subtle); }`, `section[id] { scroll-margin-top: 96px; }`, `.hover-lift { transition: transform .2s ease, border-color .2s ease; }`, `.hover-lift:hover { transform: translateY(-2px); border-color: var(--border-strong); }`, `.skip-link` styles, `:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px; }`, and a `@media (prefers-reduced-motion: reduce)` block that sets `animation: none !important; transition: none !important; scroll-behavior: auto !important;`. Add a provisional `<1024px` fallback at the end of `global.css`: hide `.nav__links`, stack `.states__grid, .bento__grid, .workflow__grid, .architecture__grid` to one column, make `.footer__main` a column, and set `.hero__art { width: 100%; }`.

- [ ] **Step 5: Run the test and build**

Run: `npm --prefix landing test`
Expected: PASS.

Run: `npm --prefix landing run build`
Expected: PASS, `landing/dist/index.html` exists.

- [ ] **Step 6: Commit**

```bash
git add landing/package.json landing/package-lock.json landing/vite.config.ts landing/vitest.config.ts landing/svelte.config.js landing/tsconfig.json landing/index.html landing/src/
git commit -m "chore(landing): scaffold vite + svelte app"
```

---

### Task 2: Export FigCraft mockups and brand assets

**Files:**
- Create: `landing/src/assets/figcraft/*.webp` and `*.svg`
- Create: `landing/public/favicon.svg`
- Create: `landing/public/og-image.png`

**Interfaces:**
- Produces asset modules imported by `content.ts` and `Nav.svelte`: `hero-desktop@2x.webp`, `state-collapsed@2x.webp`, `state-voice@2x.webp`, `state-peeks@2x.webp`, `bento-notes@2x.webp`, `bento-media@2x.webp`, `bento-ai@2x.webp`, `bento-click@2x.webp`, `workflow-trigger@2x.webp`, `workflow-speak@2x.webp`, `workflow-continue@2x.webp`, `logo-mark.svg`, `icon-linux.svg`, `icon-windows.svg`.

- [ ] **Step 1: Create the asset directory and export the images**

Run:
```bash
mkdir -p landing/src/assets/figcraft landing/public
```

Then run in Code Mode through the FigCraft MCP:
```js
const fc = tools["figcraft-app"];
const dir = "/home/ghifari/angernotch/landing/src/assets/figcraft";
const jobs = [
  [4280, "hero-desktop@2x.webp", "webp", 2],
  [4291, "state-collapsed@2x.webp", "webp", 2],
  [4295, "state-voice@2x.webp", "webp", 2],
  [4299, "state-peeks@2x.webp", "webp", 2],
  [4310, "bento-notes@2x.webp", "webp", 2],
  [4314, "bento-media@2x.webp", "webp", 2],
  [4319, "bento-ai@2x.webp", "webp", 2],
  [4323, "bento-click@2x.webp", "webp", 2],
  [5000, "workflow-trigger@2x.webp", "webp", 2],
  [5001, "workflow-speak@2x.webp", "webp", 2],
  [5002, "workflow-continue@2x.webp", "webp", 2]
];
for (const [id, name, format, scale] of jobs) {
  await fc.export({ ids: [id], format, scale, path: `${dir}/${name}` });
}
for (const [id, name] of [[4757, "logo-mark.svg"], [4769, "icon-linux.svg"], [4773, "icon-windows.svg"]]) {
  await fc.export({ ids: [id], format: "svg", path: `${dir}/${name}` });
}
```

- [ ] **Step 2: Verify every export**

Run:
```bash
find landing/src/assets/figcraft -type f -printf '%f %s bytes\n' | sort
```
Expected: 14 files; hero under ~400KB, card exports under ~250KB each, SVG icons under ~10KB. Open the hero and at least two card exports as images and confirm no clipped text or missing gradients.

- [ ] **Step 3: Create the favicon and OG image**

```bash
cp landing/src/assets/figcraft/logo-mark.svg landing/public/favicon.svg
ffmpeg -y -i landing/src/assets/figcraft/hero-desktop@2x.webp \
  -vf "scale=1200:630:force_original_aspect_ratio=decrease,pad=1200:630:(ow-iw)/2:(oh-ih)/2:color=0x080B0F" \
  landing/public/og-image.png
ffprobe -v error -select_streams v:0 -show_entries stream=width,height -of csv=p=0 landing/public/og-image.png
```
Expected: `1200,630`.

- [ ] **Step 4: Commit**

```bash
git add landing/src/assets/figcraft landing/public
git commit -m "chore(landing): export figcraft mockup assets"
```

---

### Task 3: Typed content and shared UI primitives

**Files:**
- Create: `landing/src/lib/content.ts`
- Create: `landing/src/lib/scroll.ts`
- Create: `landing/src/components/ui/Button.svelte`
- Create: `landing/src/components/ui/Eyebrow.svelte`
- Create: `landing/src/components/ui/SectionHeader.svelte`
- Create: `landing/src/lib/content.test.ts`
- Create: `landing/src/lib/scroll.test.ts`
- Create: `landing/src/components/ui/Button.test.ts`
- Create: `landing/src/components/ui/Eyebrow.test.ts`
- Create: `landing/src/components/ui/SectionHeader.test.ts`

**Interfaces:**
```ts
// content.ts
export type ButtonVariant = 'dark' | 'outline' | 'muted' | 'light' | 'ghost';
export type ButtonSize = 'sm' | 'md' | 'lg';
export interface Cta { label: string; href?: string; variant: ButtonVariant; size?: ButtonSize; disabled?: boolean }
export interface NavLink { label: string; href: string }
export interface StateCard { title: string; description: string; image: string; alt: string; width: number; height: number }
export interface BentoCard extends StateCard {}
export interface WorkflowStep { tag: string; body: string; image: string; alt: string; width: number; height: number }
export interface SpecRow { index: string; key: string; value: string }
export const site: { name: string; repo: string; docs: string; designSystem: string; architecture: string; releases: string };
export const navLinks: NavLink[];
export const navBrand: { wordmark: string; madeFor: string; logoMark: string; iconLinux: string; iconWindows: string };
export const hero: { eyebrow: string; headline: string; sub: string; primaryCta: Cta; secondaryCta: Cta; note: string; image: string; alt: string; width: number; height: number };
export const states: StateCard[];
export const bento: BentoCard[];
export const workflow: WorkflowStep[];
export const architecture: { eyebrow: string; title: string; description: string; stackLabel: string; chips: string[]; specLabel: string; platformLabel: string; rows: SpecRow[] };
export const footer: { eyebrow: string; headline: string; primaryCta: Cta; secondaryCta: Cta; meta: string; brandMeta: string; copyright: string; links: NavLink[] };

// scroll.ts
export const NAV_SCROLL_THRESHOLD = 8;
export function isScrolled(scrollY: number, threshold?: number): boolean;
```

`Button.svelte` props: `label: string; href?: string; variant: ButtonVariant = 'dark'; size: ButtonSize = 'md'; disabled = false; ariaLabel?: string`. Render an `<a>` only when `href` and not `disabled`; otherwise a `<span aria-disabled={disabled ? 'true' : undefined}>`. Classes: `btn`, `btn--{variant}`, `btn--{size}`.
`Eyebrow.svelte` props: `text: string; tone: 'light' | 'dark' = 'light'; tick: 'blue' | 'green' | 'none' = 'blue'`. Render `p.eyebrow` plus a `span.eyebrow__tick` (or no span for `none`), marked `aria-hidden`.
`SectionHeader.svelte` props: `eyebrow: string; title: string; align: 'left' | 'center' = 'left'; tone: 'light' | 'dark' = 'light'`. Render `Eyebrow` + `h2.section-title`.

- [ ] **Step 1: Write the failing content and helper tests**

`content.test.ts` asserts:
- `site.repo === 'https://github.com/ghifarizuhir/kurobar'`
- `navLinks` labels are exactly `Features`, `Workflow`, `Specs`, `Docs`; the first three hrefs are `#features`, `#workflow`, `#specs`.
- `hero.primaryCta.label === 'Star on GitHub'` and `hero.primaryCta.href === site.repo`
- `hero.secondaryCta.disabled === true` and `hero.secondaryCta.label === 'Coming soon'`
- `states.length === 3`, `bento.length === 4`, `workflow.length === 3`, `architecture.rows.length === 4`
- `hero.width === 1120 && hero.height === 640`, `states[0].width === 339 && states[0].height === 126`, `bento[3].height === 271`, `workflow[0].width === 339 && workflow[0].height === 120`
- `footer.primaryCta.label === 'Star on GitHub'`, `footer.secondaryCta.disabled === true`.

`scroll.test.ts` asserts `isScrolled(0) === false`, `isScrolled(8) === false`, `isScrolled(9) === true`, and a custom threshold `isScrolled(10, 20) === false`.

Run `npm --prefix landing test` — expect FAIL (missing modules).

- [ ] **Step 2: Implement `content.ts` and `scroll.ts`**

Use the exact copy from the spec. Import assets:
```ts
import heroDesktop from '../assets/figcraft/hero-desktop@2x.webp';
// ...one import per asset
```
Set all URLs:
```ts
repo: 'https://github.com/ghifarizuhir/kurobar',
docs: 'https://github.com/ghifarizuhir/kurobar#readme',
designSystem: 'https://github.com/ghifarizuhir/kurobar/blob/main/notch-mvp/DESIGN.md',
architecture: 'https://github.com/ghifarizuhir/kurobar/blob/main/notch-mvp/ARCHITECTURE.md',
releases: 'https://github.com/ghifarizuhir/kurobar/releases'
```
Use the hero/states/bento/workflow/architecture/footer copy and alt text from spec sections 7.1–7.7. Include the layout dimensions: hero 1120×640; state slots 339×126; bento slots 538×287 except B4 538×271; workflow slots 339×120. `footer.links` is `GitHub`, `Design System`, `Architecture`, `Releases` with the URLs above.

- [ ] **Step 3: Write the failing primitive tests**

`Button.test.ts`:
```ts
it('renders an anchor when href is present', () => {
  const { body } = render(Button, { props: { label: 'Star on GitHub', href: site.repo } });
  expect(body).toContain('<a');
  expect(body).toContain(`href="${site.repo}"`);
});
it('renders a disabled span for Coming soon', () => {
  const { body } = render(Button, { props: { label: 'Coming soon', disabled: true } });
  expect(body).not.toContain('<a');
  expect(body).toContain('aria-disabled="true"');
});
```
`Eyebrow.test.ts` asserts the text, the `eyebrow__tick` span, and `aria-hidden="true"`. `SectionHeader.test.ts` asserts the eyebrow and an `<h2>` with the title.

Run `npm --prefix landing test` — expect FAIL.

- [ ] **Step 4: Implement the primitives and run tests**

Implement the three components with the props above. Run `npm --prefix landing test` — expect PASS. Run `npm --prefix landing run check` — expect PASS.

- [ ] **Step 5: Commit**

```bash
git add landing/src/lib landing/src/components/ui
git commit -m "feat(landing): add content model and ui primitives"
```

---

### Task 4: Nav and Hero

**Files:**
- Create: `landing/src/components/Nav.svelte`
- Create: `landing/src/components/Hero.svelte`
- Create: `landing/src/components/Nav.test.ts`
- Create: `landing/src/components/Hero.test.ts`

**Interfaces:**
- Consumes `navBrand`, `navLinks`, `site`, `hero`, `Button`, `Eyebrow`, `isScrolled`.
- Produces `<Nav />` with `id="top"` and `<Hero />` with `id="hero"`.

- [ ] **Step 1: Write the failing section tests**

`Nav.test.ts` renders `<Nav />` and asserts: `kurobar`, all four nav labels and hrefs, `Made for`, `Coming soon`, `aria-disabled="true"`, the repo URL, and no `<a` whose text is `Coming soon`.
`Hero.test.ts` renders `<Hero />` and asserts the eyebrow, exact headline, exact subcopy, `Star on GitHub`, the repo href, `Coming soon`, `aria-disabled="true"`, the microcopy `First build is on the way — star the repo to follow along.`, and the hero image alt containing `expanded notch`.

Run `npm --prefix landing test` — expect FAIL.

- [ ] **Step 2: Implement Nav**

Use `<header class="nav" class:nav--scrolled={scrolled} id="top">` with a `.container.nav__inner`. Left: `<a class="nav__brand" href="#top">` with the logo SVG, wordmark, and the `Made for` pill with Linux/Windows icons. Center: nav links. Right: GitHub text link + `Button` with `label="Coming soon" variant="muted" size="sm" disabled`. Add `onMount`:
```ts
let scrolled = $state(false);
onMount(() => {
  const onScroll = () => (scrolled = isScrolled(window.scrollY));
  onScroll();
  window.addEventListener('scroll', onScroll, { passive: true });
  return () => window.removeEventListener('scroll', onScroll);
});
```
Sticky styles: `position: sticky; top: 0; z-index: 50;` transparent at top; `.nav--scrolled { background: rgba(255,255,255,.86); backdrop-filter: blur(12px); border-bottom: 1px solid var(--border); }`.

- [ ] **Step 3: Implement Hero**

`<section class="hero" id="hero">` with `.container.hero__inner` centered. Render the eyebrow pill, `<h1>`, `<p class="hero__sub">`, `.hero__ctas` with the two `Button`s (primary dark, secondary outline disabled), `.hero__note`, and `.hero__art` with the exported hero image. Use `width="1120" height="640"`, `loading="eager"`, `fetchpriority="high"`, and the exact alt text. Add one entrance animation: `.hero__inner > * { animation: rise-in .6s cubic-bezier(.22,1,.36,1) both; }` with 80ms nth-child delays and `@keyframes rise-in { from { opacity: 0; transform: translateY(12px); } to { opacity: 1; transform: none; } }`. The global reduced-motion rule disables it.

- [ ] **Step 4: Run tests, check, and build**

Run: `npm --prefix landing test` — expect PASS.
Run: `npm --prefix landing run check` — expect PASS.
Run: `npm --prefix landing run build` — expect PASS.

- [ ] **Step 5: Commit**

```bash
git add landing/src/components/Nav.svelte landing/src/components/Hero.svelte landing/src/components/Nav.test.ts landing/src/components/Hero.test.ts
git commit -m "feat(landing): add nav and hero"
```

---

### Task 5: Interactive States section

**Files:**
- Create: `landing/src/components/InteractiveStates.svelte`
- Create: `landing/src/components/InteractiveStates.test.ts`

**Interfaces:**
- Consumes `states`, `SectionHeader`.
- Produces `<section id="features" class="section section--subtle states">` with three cards.

- [ ] **Step 1: Write the failing test**

Assert: exactly 3 `state-card` elements, the section id `features`, the eyebrow `02 / INTERACTIVE STATES`, title `One pill, five ambient modes`, all three titles/descriptions from the spec, and 3 non-empty `alt` attributes containing `kurobar`.

- [ ] **Step 2: Run test — expect FAIL.**

- [ ] **Step 3: Implement the section**

Use `SectionHeader` and a `.states__grid` with three `<article class="state-card hover-lift">` items: image (`width={card.width} height={card.height}`), `<h3>`, `<p>`. Use the exact copy and alt text. CSS: 3-column grid, gap 24, cards white with 1px border, radius 16, padding 24; image `width: 100%; height: auto; aspect-ratio: 339 / 126; object-fit: contain;`.

- [ ] **Step 4: Run tests and check — expect PASS.**

- [ ] **Step 5: Commit**

```bash
git add landing/src/components/InteractiveStates.svelte landing/src/components/InteractiveStates.test.ts
git commit -m "feat(landing): add interactive states section"
```

---

### Task 6: Productivity Bento section

**Files:**
- Create: `landing/src/components/BentoGrid.svelte`
- Create: `landing/src/components/BentoGrid.test.ts`

**Interfaces:**
- Consumes `bento`, `SectionHeader`.
- Produces `<section class="section bento">` with a 2×2 grid of four 588px cards (50/50, gap 24; the old 688/488 names are stale).

- [ ] **Step 1: Write the failing test**

Assert: 4 `.bento-card` elements, `.bento__grid`, eyebrow `03 / PRODUCTIVITY BENTO`, title `Voice-first capture, zero clutter`, all four titles/descriptions, and 4 image alts containing `kurobar`. The two-column layout is CSS and is verified visually in Task 10.

- [ ] **Step 2: Run test — expect FAIL.**

- [ ] **Step 3: Implement the section**

Use `SectionHeader` and `.bento__grid` with four `<article class="bento-card hover-lift">` items (title, description, image slot with `width={card.width} height={card.height}`). Use the exact copy and alt text. CSS: `display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 24px;` cards white, border, radius 16, padding 24; slot aspect-ratio `538 / 287` (B4 `538 / 271` via a modifier class `.bento-card__media--click` selected by the card index). Keep the section at ~1012px tall at 1440.

- [ ] **Step 4: Run tests and check — expect PASS.**

- [ ] **Step 5: Commit**

```bash
git add landing/src/components/BentoGrid.svelte landing/src/components/BentoGrid.test.ts
git commit -m "feat(landing): add productivity bento section"
```

---

### Task 7: Workflow section

**Files:**
- Create: `landing/src/components/Workflow.svelte`
- Create: `landing/src/components/Workflow.test.ts`

**Interfaces:**
- Consumes `workflow`, `SectionHeader`.
- Produces `<section id="workflow" class="section section--subtle workflow">` with exactly 3 step cards.

- [ ] **Step 1: Write the failing test**

Assert: section id `workflow`, eyebrow `04 / WORKFLOW`, title `Three seconds from thought to saved`, exactly 3 step cards, all tags/bodies from the spec, and 3 image alts containing `kurobar`.

- [ ] **Step 2: Run test — expect FAIL.**

- [ ] **Step 3: Implement the section**

Use a 3-column grid, gap 24; each `<article class="step-card hover-lift">` has an image slot (`width={step.width} height={step.height}`), `<p class="step-card__tag">`, and `<p class="step-card__body">`. Use the exact copy and alt text. Card: white, border, radius 16, padding 24.

- [ ] **Step 4: Run tests and check — expect PASS.**

- [ ] **Step 5: Commit**

```bash
git add landing/src/components/Workflow.svelte landing/src/components/Workflow.test.ts
git commit -m "feat(landing): add workflow section"
```

---

### Task 8: Architecture & Specs section

**Files:**
- Create: `landing/src/components/Architecture.svelte`
- Create: `landing/src/components/Architecture.test.ts`

**Interfaces:**
- Consumes `architecture`, `Eyebrow`.
- Produces `<section id="specs" class="section architecture">` with a 420px narrative and a 712px dark spec panel.

- [ ] **Step 1: Write the failing test**

Assert: section id `specs`, eyebrow `05 / ARCHITECTURE`, title `Engineered to be invisible.`, exact description, all three chips (`TAURI 2.0`, `SVELTE 5`, `SQLITE`), `NATIVE STACK`, `SYSTEM SPEC`, `LINUX + WINDOWS`, and all four spec rows with exact keys/values. Assert the panel has 4 row elements.

- [ ] **Step 2: Run test — expect FAIL.**

- [ ] **Step 3: Implement the section**

Structure: `.architecture__grid` with `.architecture__narrative` (eyebrow, h2, p, divider, stack label, chips) and `.spec-panel` (header, four `.spec-row`s). Use the exact copy and values. CSS: grid `420px 712px`, gap 64, align-items center; panel `background: #080B0F; border-radius: 16px; border: 1px solid rgba(255,255,255,.12);` header 48px, rows 51px, `padding: 0 24px`, 1px bottom border except the last; index blue `#0A84FF`, key `#A3B3C2`, value `#E6EDF3` mono 12px; chips 26px high/radius 13, `#F8FAFC` fill, `#E2E8F0` border, mono 11px.

- [ ] **Step 4: Run tests and check — expect PASS.**

- [ ] **Step 5: Commit**

```bash
git add landing/src/components/Architecture.svelte landing/src/components/Architecture.test.ts
git commit -m "feat(landing): add architecture and specs section"
```

---

### Task 9: Footer, app assembly, and metadata

**Files:**
- Create: `landing/src/components/Footer.svelte`
- Create: `landing/src/components/Footer.test.ts`
- Modify: `landing/src/App.svelte`
- Modify: `landing/src/App.test.ts`
- Modify: `landing/index.html`

**Interfaces:**
- Consumes `footer`, `site`, `Button`, `Eyebrow`.
- Produces `<Footer />`; `App.svelte` renders skip link + Nav + main (Hero, InteractiveStates, BentoGrid, Workflow, Architecture) + Footer.

- [ ] **Step 1: Write the failing footer and app tests**

`Footer.test.ts` asserts: `GET STARTED`, headline, `Star on GitHub` with the repo href, `Coming soon` with `aria-disabled="true"`, `FREE & OPEN SOURCE · LINUX + WINDOWS`, `kurobar` wordmark, `OPEN SOURCE DESKTOP OVERLAY`, copyright, and all four bottom links (`GitHub`, `Design System`, `Architecture`, `Releases`).
`App.test.ts` asserts the skip link, `<main id="main">`, section ids `features`, `workflow`, `specs`, and the nav/footer presence.

Run `npm --prefix landing test` — expect FAIL.

- [ ] **Step 2: Implement Footer**

Dark footer: `.footer__main` with `.footer__pitch` (Eyebrow, h2, CTA row, meta) and `.footer__brand` (notch mark, wordmark, brand meta), then `.footer__bottom` with copyright and links. Use `Button` with `variant="light"` for Star and `variant="ghost"` disabled for Coming soon. CSS values from spec 7.7 (48/120/32 padding, 300px height at 1440, 48px bottom bar, hairlines `rgba(255,255,255,.08)`).

- [ ] **Step 3: Assemble App and metadata**

App structure:
```svelte
<a class="skip-link" href="#main">Skip to content</a>
<Nav />
<main id="main">
  <Hero />
  <InteractiveStates />
  <BentoGrid />
  <Workflow />
  <Architecture />
</main>
<Footer />
```
Update `index.html` with title `kurobar — Stay in flow. Let the notch handle the rest.`, description, canonical placeholder, OG/Twitter tags, `og-image.png`, favicon, and `theme-color #080B0F`.

- [ ] **Step 4: Run tests, check, and build — expect PASS.**

- [ ] **Step 5: Commit**

```bash
git add landing/src/components/Footer.svelte landing/src/components/Footer.test.ts landing/src/App.svelte landing/src/App.test.ts landing/index.html
git commit -m "feat(landing): assemble page, footer, and metadata"
```

---

### Task 10: Repository docs, MIT license, and final verification

**Files:**
- Create: `LICENSE`
- Modify: `README.md`
- Modify: `.gitignore`

**Interfaces:**
- Produces: MIT license at repo root; README mentions `landing/` and its commands; `landing/node_modules/` and `landing/dist/` ignored.

- [ ] **Step 1: Add the MIT license and docs**

Create `LICENSE` with the standard MIT text. Use `2026 kurobar contributors` unless the maintainer supplies a different copyright holder. Update README:
- Project structure: add `landing/ — static marketing landing page`.
- Development: `cd landing && npm install && npm run dev`.
- Add a License section: MIT.
- Add `landing/node_modules/` and `landing/dist/` to `.gitignore`.

- [ ] **Step 2: Run the full checks**

Run:
```bash
npm --prefix landing run check
npm --prefix landing test
npm --prefix landing run build
```
Expected: all PASS.

- [ ] **Step 3: Visual verification at 1440 and 1280**

Start `npm --prefix landing run dev` in the background. Open `http://localhost:1421` at 1440×900 and 1280×800. Capture screenshots and compare against FigCraft `4250` and the section frames (`4269`, `4285`, `4302`, `4327`, `4341`, `4359`) using `compare_design` where practical. Fix structural spacing, color, and hierarchy differences; do not chase font antialiasing. Confirm no horizontal scroll at 1280 or 1440.

- [ ] **Step 4: Interaction and accessibility checks**

- Tab through the page: skip link, nav links, GitHub, footer links; focus rings visible.
- Confirm `Coming soon` controls are not focusable links and have `aria-disabled="true"`.
- Confirm section anchors land below the sticky nav (96px offset).
- Toggle `prefers-reduced-motion` and confirm entrance/hover animations are disabled.
- Verify every image has descriptive alt text and external links open the correct URLs.
- Check the browser console is clean.

- [ ] **Step 5: Commit**

```bash
git add LICENSE README.md .gitignore
git commit -m "docs: add landing page, MIT license, and verification notes"
```

---

## Self-Review Notes

- Spec coverage: all seven sections, desktop scope, coming-soon CTAs, MIT, asset pipeline, SEO, accessibility, and verification are mapped to tasks.
- Bento uses equal 588/588 columns per the current FigCraft frames; the stale 688/488 layer names are documented in the spec.
- No task adds a download URL while releases do not exist.
- Tests focus on content, link semantics, disabled states, and section structure; visual fidelity is verified in the final task with screenshots and `compare_design`.
