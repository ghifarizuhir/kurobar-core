# kurobar Landing Page — Design Document

Date: 2026-12-12
Status: Proposed
Source design: `notch-mvp/notch-mvp.figcraft`, page `04 · Landing Page`, frame `Desktop / 1440px — Full Design` (FigCraft id `4250`)

## 1. Intent

Ship the kurobar marketing landing page as a real, static web page that matches the FigCraft design at desktop 1440px. The Tauri app is a transparent `560×284` desktop overlay; it must stay untouched. The landing page is a separate web project for people who arrive from GitHub, social, or a download link and need to understand the product and install it.

Success means: at 1440px the page visually matches the FigCraft full design, the CTAs work, the page is accessible and fast, and the build output is a plain static bundle that can be hosted anywhere.

## 2. Goals / Non-goals / Anti-goals

### Goals
- A separate `landing/` Vite 6 + Svelte 5 + TypeScript static site.
- Faithful desktop 1440px implementation of the seven FigCraft sections.
- Working anchor navigation, GitHub CTAs, and footer links; download CTAs show a clear "Coming soon" state until the first release.
- Reuse the design system values (color, type, spacing) from FigCraft.
- Accessible semantics, keyboard focus, alt text, reduced-motion support.
- Static build output in `landing/dist` with no backend and no Tauri dependency.
- Visual verification against FigCraft exports/screenshots.

### Non-goals
- Pixel-perfect mobile design. The FigCraft mobile file is a partial skeleton only.
- A docs site, CMS, analytics, i18n, authentication, or a downloads backend.
- Reusing the live Tauri app runtime/components inside the landing page.
- Deployment CI or a chosen hosting vendor in this pass.

### Anti-goals
- Shipping marketing code inside `app/` or the Tauri bundle.
- Adding a second heavy framework for a one-page site.
- Generic AI aesthetics or drifting from the FigCraft design.
- Heavy scroll-jacking, layout animation, or a large animation dependency.
- External runtime font/CDN dependencies when self-hosting is straightforward.

## 3. Approaches Considered

1. **Vite 6 + Svelte 5 + TypeScript static site in `landing/` — chosen.**
   Matches the existing app stack, keeps components and tokens manageable, produces a static bundle, and introduces no new framework. Product mockups are exported from FigCraft as image assets; marketing chrome is HTML/CSS/Svelte.
2. **Astro + Svelte islands.**
   Best default performance/SEO for a content site, but adds a second framework and a new toolchain to a repo that already uses Vite + Svelte.
3. **Plain HTML/CSS/JS.**
   Simplest build, but seven sections with repeated card patterns and future design revisions become repetitive and harder to maintain.

The user chose scope **A: desktop-first 1440px**, with mobile as a later project. This document implements that scope.

## 4. Constraints

- New project lives in `landing/`; `app/` and `src-tauri/` are unchanged.
- Node.js 18+, npm, static output. No server at runtime.
- FigCraft is the visual source of truth for copy, spacing, colors, and mockups.
- Fonts: **Plus Jakarta Sans** (UI/display) and **IBM Plex Mono** (technical accents). Self-host via Fontsource packages.
- Product mockups: export from FigCraft rather than rebuilding the app UI in the landing page.
- Links: GitHub repo is `https://github.com/ghifarizuhir/kurobar`.
- License: **MIT**. Add a root `LICENSE` file and a short README license line; the “FREE & OPEN SOURCE” copy is then accurate.

## 5. Architecture

```
landing/
  index.html
  package.json
  svelte.config.js
  tsconfig.json
  vite.config.ts
  public/
    favicon.svg
    og-image.png
  src/
    main.ts
    App.svelte
    assets/figcraft/        # exported product mockups, favicon source
    components/
      Nav.svelte
      Hero.svelte
      InteractiveStates.svelte
      BentoGrid.svelte
      Workflow.svelte
      Architecture.svelte
      Footer.svelte
      ui/
        Button.svelte
        Eyebrow.svelte
        SectionHeader.svelte
    lib/
      content.ts            # copy, links, card data
    styles/
      tokens.css
      global.css
```

### Stack and build
- Vite 6, Svelte 5, TypeScript, `@sveltejs/vite-plugin-svelte`, `svelte-check`.
- `vite.config.ts` uses a relative `base: './'` so the static bundle works on any host/subpath.
- Scripts: `dev`, `build`, `preview`, `check`.
- Build output: `landing/dist/`. No routing; one page with hash anchors.
- Add `landing/node_modules/` and `landing/dist/` to `.gitignore`.
- Update root `README.md` project structure and development commands.

### Fonts
- `@fontsource-variable/plus-jakarta-sans` for the variable sans family; Fontsource exposes it as `'Plus Jakarta Sans Variable'`.
- `@fontsource/ibm-plex-mono` weight 500 for mono accents, exposed as `'IBM Plex Mono'`.
- Use Fontsource CSS imports with `font-display: swap`; add explicit preload only if the build yields stable font URLs (Vite hashes them, so preload is optional in this pass).
- Fallbacks: `system-ui, sans-serif` and `ui-monospace, monospace`.

## 6. Design System

### Colors
| Token | Value | Use |
|---|---|---|
| `--bg` | `#FFFFFF` | default section |
| `--bg-subtle` | `#F8FAFC` | alternating sections |
| `--ink` | `#0F172A` | headings |
| `--ink-2` | `#475569` | nav links, strong body |
| `--ink-3` | `#64748B` | body copy |
| `--ink-4` | `#94A3B8` | captions |
| `--border` | `#E2E8F0` | card/section hairlines |
| `--border-strong` | `#CBD5E1` | stronger borders |
| `--accent` | `#0A84FF` | blue technical accents |
| `--green` | `#30D158` | live/status dots |
| `--dark` | `#080B0F` | architecture panel, footer |
| `--dark-ink` | `#F8FAFC` | footer headline / wordmark |
| `--dark-ink-2` | `#8FA1B3` | dark-panel labels |
| `--dark-border` | `rgba(255,255,255,0.12)` | dark-panel hairlines |

### Typography
- Display: Plus Jakarta Sans Bold, `52px / 1.08 / -1.5px` (hero headline).
- H2: Plus Jakarta Sans Bold, `30px / 1.2 / -0.5px` (section titles).
- H3: Plus Jakarta Sans Bold, `18px / 1.3 / -0.2px` (card titles).
- Sub: Plus Jakarta Sans Regular, `18px / 1.5`.
- Body: Plus Jakarta Sans Regular, `14px / 22px`.
- Small: Plus Jakarta Sans Regular/Medium, `13px / 18px`.
- Button: Plus Jakarta Sans SemiBold, `14px`.
- Caption/mono: IBM Plex Mono Medium, `11px`, tracking `1–1.5px` for technical labels.
- Footer headline: Plus Jakarta Sans Bold, `40px / 1.15 / -1px`.
- Footer wordmark: Plus Jakarta Sans Bold, `56px / 1 / -1.5px`.

### Layout and spacing
- Page max width 1440; content container 1200 (120px side padding at 1440).
- 4px spacing grid.
- Section padding: nav 72px height; hero `56 120 48`; states `64 120`; bento `64 120`; workflow `56 120`; architecture `64 120`; footer `48 120 32`.
- Section heights in FigCraft are reference values and may be content-driven: nav 72, hero 1040, states 468, bento 1012, workflow 468, architecture 380, footer 300.
- Card radius 16; pills use `height / 2`.

## 7. Page Specification

All copy must match the FigCraft text. FigCraft IDs are included so the visual source can be inspected.

### 7.1 Nav — FigCraft `4251`
- 72px height, white, 1px bottom hairline `#E2E8F0`; sticky with a subtle blur/background and border once scrolled.
- Left: app icon mark (export `AppIcon/KuroBar` `4757`), wordmark `kurobar` 18px Bold, then `Made for` 11px + Linux/Windows icons (export `4769`/`4773`).
- Center links: `Features`, `Workflow`, `Specs`, `Docs` — 13px Medium `#475569`, 28–32px gap.
- Right: `GitHub` text link 13px SemiBold, and a non-link `Coming soon` pill (36px height, radius 18px, `#E2E8F0` fill, `#64748B` text, 13px, `aria-disabled="true"`). No Download link is rendered until a release exists.
- Mobile nav behavior is out of scope; at narrow widths use a simple fallback.

### 7.2 Hero — FigCraft `4269`
- White background, centered content, padding `56 120 48`.
- Eyebrow pill: `Tauri v2 · Rust · Voice-First Desktop Overlay` 12px SemiBold `#475569`, subtle border/radius.
- Headline: `Stay in flow. Let the notch handle the rest.` 52px Bold `#0F172A`, max-width ~1000px, centered.
- Sub: `A weightless 560×284px desktop overlay for Linux & Windows. Voice notes, reminders, media control, and live AI quota—always one glance away.` 18px Regular `#64748B`, max-width ~680px.
- CTAs: `Star on GitHub` dark pill (primary) and `Coming soon` white outline pill (secondary, `aria-disabled="true"`, muted text/border). Both 14px SemiBold, height ~46, radius 23.
- Under the CTAs, one line of 13px `#64748B` microcopy (new, not in FigCraft): `First build is on the way — star the repo to follow along.`
- Hero art: export `FD Hero Desktop Stage (1120×640)` `4280` as a 2x WebP with `includeBoundingBox: true`; max-width 1120, centered, margin-top ~40. Add a soft CSS shadow if needed. Keep the radial blue mist visible (it is part of the export). Add a subtle entrance animation, not a hover gimmick.
- Links: GitHub → `https://github.com/ghifarizuhir/kurobar`. No Download link until a release exists.

### 7.3 Interactive States — FigCraft `4285`
- Background `#F8FAFC`, padding `64 120`.
- Header: eyebrow `02 / INTERACTIVE STATES` 11px Bold `#64748B`; title `One pill, five ambient modes` 30px Bold.
- 3 equal cards, gap 24: white, 1px `#E2E8F0`, radius 16, padding 24.
- Card visuals: export `FD State Slot 1/2/3` `4291/4295/4299` at 2x; center in the card.
- Titles 17px Bold; descriptions 13px Regular `#64748B`.
  1. `Collapsed & Mini Bar` — `150×30px AI-ready pill with eye-tracking mascot, or 96×6px ultra-slim mini bar.`
  2. `Voice AI Companion` — `VectorBot morphs across Idle, Listening, Thinking, Speaking & Proactive Alert.`
  3. `Live OS Peeks` — `Transient top-edge pills for Volume, Caps Lock, Battery charging, and Bluetooth.`

### 7.4 Productivity Bento — FigCraft `4302`
- White, padding `64 120`.
- Header: eyebrow `03 / PRODUCTIVITY BENTO`; title `Voice-first capture, zero clutter` 30px Bold.
- Two rows of equal 588px cards (50 / 50) with a 24px gap; card height 396 at 1440. The `(688px)` / `(488px)` layer names in FigCraft are stale and do not describe the current frames.
- Cards: white, 1px `#E2E8F0`, radius 16, padding 24; title 18px Bold, description 13px `#64748B`, visual slot 538×287 (the B4 slot is 538×271), visual below.
- Export the visual slots at 2x:
  - `FD B1 Slot` `4310` — Voice-First Notes & Active Reminders.
  - `FD B2 Slot` `4314` — Media + Cover-Art Wash.
  - `FD B3 Slot` `4319` — Real-Time AI Quota HUD.
  - `FD B4 Slot` `4323` — OS-Native Click-Through & Focus Discipline.
- Copy:
  1. `Voice-First Notes & Active Reminders` — `Dictate directly into structured SQLite cards, 1-click copy, inline edit & due badges.`
  2. `Media + Cover-Art Wash` — `MPRIS2 & WinRT SMTC playback with adaptive backdrop.`
  3. `Real-Time AI Quota HUD` — `OpenRouter key limits + Claude, Codex & Gemini session tracking.`
  4. `OS-Native Click-Through & Focus Discipline` — `GDK region masking on Linux & SetWindowRgn on Windows. 265ms GPU-composited motion.`

### 7.5 Workflow — FigCraft `4327`
- Background `#F8FAFC`, padding `56 120`.
- Header: eyebrow `04 / WORKFLOW`; title `Three seconds from thought to saved` 30px Bold.
- 3 equal white cards, radius 16, border, padding 24; visual pill at top, step tag 13px Bold, body 13px `#64748B`.
- Visual slots: export `WF Slot 1/2/3` `5000/5001/5002` at 2x.
- Copy:
  1. `01 · TRIGGER` — `Tap the top-center pill or trigger voice without leaving your active window.`
  2. `02 · SPEAK` — `Gemini 2.5 Flash Lite processes intent and Edge-TTS replies with natural voice.`
  3. `03 · CONTINUE` — `Notes & reminders persist to SQLite; notch collapses back to 150×30px or 96×6px.`

### 7.6 Architecture & Specs — FigCraft `4341`
- White, padding `64 120`, height 380 at 1440.
- Two columns: 420px narrative / 712px dark panel, gap 64, vertically centered.
- Left: eyebrow with 6px blue tick + `05 / ARCHITECTURE` 11px Bold; title `Engineered to be invisible.` 26px Bold; description `Built with Tauri v2 (Rust) and Svelte 5 for minimal memory footprint, native OS telemetry, and zero X11 window teleport glitches.` 14px/22 `#64748B`; 1px divider; `NATIVE STACK` 11px mono `#64748B`; chips `TAURI 2.0`, `SVELTE 5`, `SQLITE` (26px height, radius 13, `#F8FAFC` fill, `#E2E8F0` border, 11px mono `#334155`).
- Right: dark panel `#080B0F`, 712×252, radius 16, 1px `rgba(255,255,255,0.12)`, subtle shadow.
  - Header 48px: 5px blue square + `SYSTEM SPEC` 11px mono `#8FA1B3`; right green dot + `LINUX + WINDOWS`; bottom hairline `rgba(255,255,255,0.08)`.
  - 4 rows, 51px each, padding 0 24: index `01–04` 11px mono `#0A84FF`; key 13px Plus Jakarta Medium `#A3B3C2`; value 12px IBM Plex Mono `#E6EDF3` right-aligned; 1px bottom hairline except the last.
  - Values: `560 × 284 px fixed top-center overlay`; `GDK input_shape (Linux) · Win32 SetWindowRgn (Windows)`; `OpenRouter (Gemini 2.5 Flash Lite) + Edge-TTS`; `SQLite (notes, reminders, settings)`.

### 7.7 Footer CTA & Links — FigCraft `4359`
- Dark `#080B0F`, padding `48 120 32`, height 300 at 1440.
- Main row 172px: left pitch 800px, right brand 300px, space-between.
- Left: blue tick + `GET STARTED` 11px mono `#8FA1B3`; headline `Ready to declutter your desktop?` 40px Bold `#F8FAFC`; CTA row: `Star on GitHub` white pill (dark text, primary) and `Coming soon` ghost pill (1px `rgba(255,255,255,0.16)`, `#8FA1B3` text, `aria-disabled="true"`), both 48px height/radius 24, padding 0 28; meta `● FREE & OPEN SOURCE · LINUX + WINDOWS` 11px mono `#8FA1B3` with green dot.
- Right: 96×6 notch mark `rgba(255,255,255,0.08)`, wordmark `kurobar` 56px Bold `#F8FAFC`, `OPEN SOURCE DESKTOP OVERLAY` 11px mono `#8FA1B3`, right-aligned.
- Bottom bar 48px, top hairline `rgba(255,255,255,0.08)`: copyright `kurobar · Open Source Desktop Overlay` 12px `#8FA1B3`; links `GitHub · Design System · Architecture · Releases` 12px `#8FA1B3`.
- Link targets: GitHub repo; Design System → GitHub `notch-mvp/DESIGN.md`; Architecture → GitHub `notch-mvp/ARCHITECTURE.md`; Releases → GitHub Releases.

## 8. Responsive Behavior

- Primary target: 1440px. Verify at 1440 and 1280.
- Use a 1200px max-width container and fluid side padding (`clamp(32px, 8vw, 120px)`) so the desktop layout survives 1280–1920 without horizontal scroll.
- Below 1024px, provide a basic single-column fallback (grids stack, hero art scales to 100%, nav links may collapse) so the page is not broken. This is provisional, not the final mobile design.
- Pixel-perfect mobile is a later project; it must not block this implementation.

## 9. Interactions and Motion

- Hero on load: one orchestrated entrance (eyebrow, headline, sub, CTAs, art) with `opacity`/`translateY`, 80ms stagger, ~600ms ease-out.
- Sticky nav: transparent at top, then white/85% + `backdrop-filter: blur(12px)` + bottom border after 8px scroll.
- Buttons: 150ms border/background/transform transition; active `scale(0.98)`.
- Cards: 200ms border-color + `translateY(-2px)` on hover; no large shadows.
- Smooth scroll for hash anchors; `scroll-margin-top: 96px` on sections.
- Respect `prefers-reduced-motion: reduce`: disable transforms/animations and smooth scrolling.
- No scroll-triggered stagger across many cards.

## 10. Accessibility

- Semantic `header/nav/main/section/footer`, one `h1`, ordered `h2/h3`.
- All CTAs are real `<a>` elements with hrefs; visible focus ring `2px #0A84FF` offset 2px.
- Alt text for every exported product mockup (describe the app screen, not “image”).
- Decorative marks (blue tick, green dot, notch mark) `aria-hidden="true"`.
- Contrast: body `#475569`/`#64748B` on white, dark labels `#8FA1B3` on `#080B0F`; no text below 11px.
- Keyboard: skip link to main content; nav and footer links reachable; no focus traps.
- Reduced motion support.

## 11. SEO and Metadata

- `<title>`: `kurobar — Stay in flow. Let the notch handle the rest.`
- Description: `A weightless 560×284px desktop overlay for Linux & Windows. Voice notes, reminders, media control, and live AI quota — always one glance away.`
- Canonical URL: set once the domain is known (placeholder in `index.html`).
- Canonical/Open Graph/Twitter URLs are generated from `VITE_SITE_URL` at build time (default `https://kurobar.example`); set it for the production domain so the OG image URL is absolute.
- Open Graph/Twitter: title, description, `og-image.png` (export the hero art at 1200×630), `og:image:width/height/alt`, `theme-color: #080B0F`.
- `lang="en"`, favicon from the app icon mark, JSON-LD optional (`SoftwareApplication` with name, OS, offers free) — include if it stays simple.

## 12. Performance

- Static assets; no runtime data fetching.
- Self-hosted fonts; preload only the two needed woff2 files.
- Hero image eager + `fetchpriority="high"`; below-the-fold mockups lazy-loaded with explicit dimensions.
- Export mockups as 2x WebP, keep each under ~250KB where possible; hero under ~400KB.
- Prefer CSS animations; no animation library.
- Svelte runtime is the only JS framework cost; keep app JS small.
- Target Lighthouse desktop ≥ 90 for Performance, Accessibility, Best Practices, SEO.

## 13. Asset Export Pipeline

Using FigCraft MCP `export`:
- Hero: `4280` → `hero-desktop.webp` at 2x (tested PNG 2x ≈ 360KB; WebP should be smaller).
- Interactive state slots: `4291`, `4295`, `4299` → WebP 2x.
- Bento slots: `4310`, `4314`, `4319`, `4323` → WebP 2x.
- Workflow slots: `5000`, `5001`, `5002` → WebP 2x or SVG if crisp.
- Brand: `4757` (app icon) and OS icons `4769`/`4773` → SVG or PNG.
- Naming: `landing/src/assets/figcraft/<section>-<name>@2x.webp`.
- Verify each export by viewing it; do not ship an export that clipped text or lost a gradient.
- For images with text, prefer 2x WebP over SVG to avoid font/outline surprises. Use SVG for simple geometric marks/icons.

## 14. Verification

1. `npm --prefix landing run check` passes.
2. `npm --prefix landing run build` passes; inspect `landing/dist`.
3. Run `npm --prefix landing run dev`, open at 1440×900.
4. Visual comparison:
   - Whole page screenshot vs FigCraft `4250`; section screenshots vs `4269`, `4285`, `4302`, `4327`, `4341`, `4359` using the FigCraft `compare_design` tool where practical.
   - Fix structural/spacing/color differences; do not chase antialiasing/font rasterization differences.
5. Links: GitHub, Design System, Architecture, Docs. The nav/hero/footer `Coming soon` controls are non-links with `aria-disabled="true"` and correct muted styling.
6. Keyboard tab order, focus rings, skip link, alt text.
7. `prefers-reduced-motion` check.
8. No console errors; no horizontal scroll at 1440 and 1280.
9. Optional Lighthouse desktop run.

## 15. Repository Changes

- Add `landing/` project (see structure).
- Add root `LICENSE` with the MIT license text (2026 kurobar contributors, or the maintainer's preferred name).
- Update root `README.md`:
  - Project structure: add `landing/`.
  - Development: `cd landing && npm install && npm run dev`.
  - Add a short License section: MIT.
- Update `.gitignore`: `landing/node_modules/`, `landing/dist/`.
- No changes to `app/` or `notch-mvp/` except the already-saved FigCraft design.

## 16. Out of Scope / Follow-ups

- Full mobile and tablet design; use the FigCraft mobile skeleton as a starting point later.
- Deployment CI (GitHub Pages/Cloudflare Pages/Netlify).
- Real download hosting, release notes page, docs site.
- Analytics, cookie banner, CMS, i18n.
- Interactive live notch demo using the Tauri app components.

## 17. Open Items / Placeholders

- Download CTAs use a non-link `Coming soon` state until the first GitHub release exists. When a release ships, swap them to `Download kurobar` / `Download for Desktop` and link to `https://github.com/ghifarizuhir/kurobar/releases/latest`.
- `Docs` targets the GitHub README (no separate docs site yet).
- Canonical domain is unknown; leave a clear placeholder.
- OG image must be generated from the hero export.
- FigCraft mobile skeleton is incomplete; mobile implementation is a separate follow-up.
