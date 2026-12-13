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
- [ ] kurobar-core — https://github.com/ghifarizuhir/kurobar-core (Tauri v2 + Svelte 5 app)
- [ ] kurobar-ui — https://github.com/ghifarizuhir/kurobar-ui (shared overlay components and tokens)
- [ ] kurobar-landing — https://github.com/ghifarizuhir/kurobar-landing (static Vite marketing site)

### MCP Servers to Activate
- [ ] reui — design-system registry (components, examples, icons) used here as visual reference for FigCraft designs. Add with `claude mcp add --scope user --transport http reui https://mcp.reui.io`, then run `/mcp` and sign in.

### Skills to Know About
- [/clear] — start a clean context when switching between unrelated areas (core app vs landing).
- [/compact] — compress a long session; useful in FigCraft design sessions.
- [/mcp] — check server connection and authenticate (ReUI, Supabase).
- [/reload-plugins] — refresh plugin skills after installing or updating one.
- [/tui] — terminal UI mode.

## Team Tips

- **Each repository has its own lockfile.** Install with `npm install` inside `kurobar-core`, `kurobar-ui`, and `kurobar-landing`; never add a root workspace.
- **Shared overlay UI lives in `kurobar-ui`.** `NotchShell`, `IdlePill`, `ExpandedShell`, the panels, icons, tokens, and `core/{types,tauri,perf,spring}` are consumed as a pinned GitHub tag tarball. Change them there, tag a release, then run `npm install https://github.com/ghifarizuhir/kurobar-ui/archive/refs/tags/<tag>.tar.gz` here.
- **The landing uses the real components.** `kurobar-landing` imports `kurobar-ui` and aliases `@tauri-apps/api` to a stub, so a shared-component change can break the site even when core checks pass.
- **Some values are mirrored by hand and pinned by tests.** `NOTCH_GEOMETRY` in `kurobar-ui/src/core/types.ts` ↔ `PILL_GEOMETRY` in `kurobar-landing/src/lib/pill.ts`. Update both when a state changes.
- **FigCraft is edited through the running app.** `notch-mvp/notch-mvp.figcraft` is a ZIP containing `document.json`; drive it with `figcraft-cli mcp --attach 9222` while the GUI is open. Why: headless edits overwrite the GUI's in-memory state.
- **Code wins over design docs.** `notch-mvp/PRODUCT.md` and older architecture notes can lag the implementation. Why: check `src-tauri/src/` and `git log` before implementing from a doc, or you buy rework.
- **ReUI is a visual source, not a dependency.** It is React/shadcn; the app is Svelte. Recreate the anatomy and tokens, never add React to the overlay. Why: mixing component systems breaks both builds and the overlay's animation constraints.
- **Verification is manual.** There is no CI, lint, or formatter in core or UI. Run `svelte-check`, `npm run build`, and `cargo test` yourself, and quote the real output. Why: nothing else gates a merge, so a green local run is the only evidence.

## Get Started

1. Clone `kurobar-core` and run `npm install`.
2. Run the baseline: `npm run check` and `cargo test --manifest-path src-tauri/Cargo.toml --offline`, plus `cargo test --manifest-path ../kurobar-sync/Cargo.toml --workspace --offline`.
3. Add the ReUI MCP server (see Setup Checklist) and run `/mcp` to sign in.
4. Read `AGENTS.md` end to end, then skim `notch-mvp/PRODUCT.md` for the product direction.
5. Pick one starter task below and open it with Claude.

Starter tasks, smallest first:

- **Hub command smoke test** — exercise `open_hub` plus one note/reminder command through `safeInvoke`, and assert the fallback path outside Tauri. Teaches the command registration and focus boundaries. Low risk.
- **Pill geometry drift guard** — update `kurobar-landing/src/lib/pill.test.ts` to assert all seven modes and tie the values back to `kurobar-ui/src/core/types.ts`. Teaches the hand-mirrored geometry invariant. Low risk.
- **Shared component release** — make a small component change in `kurobar-ui`, run its check/tests, tag a patch release, and bump the tag in `kurobar-core` and `kurobar-landing`. Teaches the three-repo dependency flow. Low-medium risk.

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
