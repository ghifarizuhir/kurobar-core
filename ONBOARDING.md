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

_TODO_

## Get Started

_TODO_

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
