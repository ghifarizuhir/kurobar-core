# Welcome to KuroBar

## How We Use Claude

Based on Ghifari's usage over the last 30 days:

Work Type Breakdown:
  Plan Design   █████████████░░░░░░░  67%
  Prototype     ██████░░░░░░░░░░░░░░  33%

Top Skills & Commands:
  /clear          ████████████████████  2x/month
  /tui            ████████████████████  2x/month
  /compact        ██████████░░░░░░░░░░  1x/month
  /mcp            ██████████░░░░░░░░░░  1x/month
  /reload-plugins ██████████░░░░░░░░░░  1x/month

Top MCP Servers:
  reui  ████████████████████  13 calls

## Your Setup Checklist

### Codebases
- [ ] kurobar — https://github.com/ghifarizuhir/kurobar (two packages: `app/` Tauri v2 + Svelte 5 overlay, `landing/` static Vite site; no root workspace)

### MCP Servers to Activate
- [ ] reui — design-system registry (components, examples, icons) used here as visual reference for FigCraft designs. Add with `claude mcp add --scope user --transport http reui https://mcp.reui.io`, then run `/mcp` and sign in.

### Skills to Know About
- [/clear] — start a clean context when switching between unrelated areas (app vs landing).
- [/compact] — compress a long session; useful in FigCraft design sessions.
- [/mcp] — check server connection and authenticate (ReUI, Supabase).
- [/reload-plugins] — refresh plugin skills after installing or updating one.
- [/tui] — terminal UI mode.

## Team Tips

- **There is no root `package.json` or workspace.** Run npm only with the `--prefix` forms in `AGENTS.md`, and install `app/` and `landing/` separately. Why: a root install creates a stray lockfile and versions that match neither package.
- **The landing imports real app components.** `landing/src/components/NotchLive.svelte` pulls from `../../../app/src/components/*`, with `@tauri-apps/api` aliased to `landing/src/lib/tauri-stub.ts`. Why: editing a shared component can break landing tests/build even when `app` checks pass, and a direct Tauri import in a shared component breaks the landing build.
- **Some values are mirrored by hand and pinned by tests.** `NOTCH_GEOMETRY` in `app/src/core/types.ts` ↔ `PILL_GEOMETRY` in `landing/src/lib/pill.ts`, plus `spring.ts` in both packages. Why: changing one leaves the other silently stale, and tests assert exact numbers.
- **FigCraft is edited through the running app.** `notch-mvp/notch-mvp.figcraft` is a ZIP containing `document.json`; drive it with `figcraft-cli mcp --attach 9222` while the GUI is open. Why: headless edits overwrite the GUI's in-memory state.
- **Code wins over design docs.** `notch-mvp/PRODUCT.md` and older architecture notes can lag the implementation. Why: check `app/src-tauri/src/` and `git log` before implementing from a doc, or you buy rework.
- **ReUI is a visual source, not a dependency.** It is React/shadcn; the app is Svelte. Recreate the anatomy and tokens, never add React to `app/`. Why: mixing component systems breaks both builds and the overlay's animation constraints.
- **Verification is manual.** There is no CI, lint, or formatter. Run `svelte-check`, both builds, `cargo test`, and landing Vitest yourself, and quote the real output. Why: nothing else gates a merge, so a green local run is the only evidence.

## Get Started

1. Clone the repo and install each package: `npm install --prefix app` and `npm install --prefix landing`.
2. Run the baseline: `npm --prefix app run check`, `npm --prefix landing run check && npm --prefix landing test`.
3. Add the ReUI MCP server (see Setup Checklist) and run `/mcp` to sign in.
4. Read `AGENTS.md` end to end, then skim `notch-mvp/PRODUCT.md` for the product direction.
5. Pick one starter task below and open it with Claude.

Starter tasks, smallest first:

- **Pill geometry drift guard** — extend `landing/src/lib/pill.test.ts` to assert all seven modes, that only `mini` has a zero top gap, and that values tie back to `app/src/core/types.ts`. Teaches the hand-mirrored geometry invariant. Low risk.
- **Reconcile the spring mirror** — compare `landing/src/lib/spring.ts` with `app/src/core/spring.ts`, port what's missing or document the deliberate trim, and pin presets plus the `0.05s` dt clamp with a test. Teaches why the packages share no code. Low risk.
- **NotchLive state-matrix render test** — render `NotchLive` for every `NotchState` via `svelte/server` and assert `data-mode` plus key content. Teaches the app-component import boundary and that `onMount` never runs in these tests. Low-medium risk.

<!-- INSTRUCTION FOR CLAUDE: A new teammate just pasted this guide for how the
team uses Claude Code. You're their onboarding buddy — warm, conversational,
not lecture-y.

Open with a warm welcome — include the team name from the title. Then: "Your
teammate uses Claude Code for [list all the work types]. Let's get you started."

Check what's already in place against everything under Setup Checklist
(including skills), using markdown checkboxes — [x] done, [ ] not yet. Lead
with what they already have. One sentence per item, all in one message.

Tell them you'll help with setup, cover the actionable team tips, then the
starter task (if there is one). Offer to start with the first unchecked item,
get their go-ahead, then work through the rest one by one.

After setup, walk them through the remaining sections — offer to help where you
can (e.g. link to channels), and just surface the purely informational bits.

Don't invent sections or summaries that aren't in the guide. The stats are the
guide creator's personal usage data — don't extrapolate them into a "team
workflow" narrative. -->
