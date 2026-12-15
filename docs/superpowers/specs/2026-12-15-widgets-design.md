# Widget System — Design

Date: 2026-12-15
Status: Draft for approval

## Intent and why

KuroBar should offer optional, toggleable widgets (prayer times, weather, and
others) that serve two daily moments:

1. **Contextual glance:** a short, transient pill while the notch is resting,
   only when something worth noticing happens (e.g. next prayer approaching,
   weather changing from morning to afternoon). It must not be an always-on
   ticker.
2. **Full view:** when the user opens the notch, enabled widgets appear on a
   dedicated Widgets tab with one focused card at a time.

Widgets are opt-in, local-first, and quiet unless configured.

## Goals

- Enable/disable each widget independently from Hub → Settings, persisted in
  `config.json`.
- Ship six widgets: prayer times, weather, Hijri date, AI usage, world clock,
  system monitor (CPU + RAM).
- Backend Rust widget engine computes local widgets, fetches/caches weather,
  and emits snapshots + glance events.
- `kurobar-ui` provides the Widgets tab UI (single focused card + dots) and
  new icons; `kurobar-core` wires state, events, config, and Hub settings.
- Contextual glances reuse the existing `QuickPeek` notch state.
- Weather works offline from disk cache after the first successful fetch; all
  other widgets work fully offline.

## Non-goals

- No idle-pill rotation or always-visible ambient widget text.
- No widget dashboard in the Hub; Hub only configures widgets.
- No plugin/third-party widget API.
- No calendar integration beyond the Hijri date.
- No new overlay geometry or notch states; fixed `560×284` window unchanged.
- No new place for widget configuration inside the notch Settings panel.
- No replacement of the existing AI Usage tab or quota alerts.

## Anti-goals

- Spammy glances: no repeated glance for the same event, no glances during
  configured quiet hours.
- Blocking startup or failing visibly if weather cannot be fetched; stale
  cache is shown instead.
- Interrupting expanded/capture/shelf/reminder states with widget glances;
  reminders keep higher priority.
- Sending location or widget data to sync/relay; widget config stays local.

## Constraints

- Expanded shell stage is `140px` tall, panel content width ~`480px`; every
  widget card must fit without scroll.
- Overlay components/icons live in `../kurobar-ui`; a UI change is released
  there and consumed here via the tarball tag bump in `package.json`.
- No network calls from the frontend; Rust already depends on `reqwest`
  (rustls). `chrono` is already in the lockfile; add `chrono-tz` and
  `sysinfo` (both present in the local Cargo cache) if needed.
- Linux and Windows parity; `svelte-check` 0 errors/warnings; Rust unit tests
  run with `cargo test --offline`; `kurobar-ui` runs Vitest.
- Config writes keep existing 0600 permission behavior and must not break
  existing `config.json` files.

## Approaches considered

1. **Backend widget engine + thin UI (chosen):** Rust module owns config,
   providers, scheduler, cache, and glance triggering; emits Tauri events.
   `kurobar-ui` is presentational. Trade-off: most backend code, but works
   while the notch is collapsed, survives sleep/restart via cache, and keeps
   network/CORS out of the WebView.
2. **Self-contained Svelte widgets:** each widget fetches/computes in
   `kurobar-ui`. Faster to prototype, but logic spreads across the UI repo,
   WebView network calls need CORS handling, and glance timers depend on the
   frontend. Rejected.
3. **Hybrid (Rust weather only):** smaller Rust scope but splits widget
   lifecycle and config across two places. Rejected.

## Chosen design

### Config (`config.json`)

Add an optional `widgets` object to `StoredConfig`, defaulted when missing:

```json
{
  "widgets": {
    "enabled": {
      "prayer": false,
      "weather": true,
      "hijri": false,
      "ai_usage": true,
      "world_clock": false,
      "system": false
    },
    "location": null,
    "prayer_method": "kemenag",
    "prayer_lead_minutes": 15,
    "weather_glances": true,
    "quiet_hours": { "enabled": true, "start": "22:00", "end": "06:00" },
    "world_clocks": []
  }
}
```

- `location`: `{ label, latitude, longitude, timezone }` (IANA timezone from
  geocoding). Shared by prayer times and weather.
- `prayer_method`: `kemenag` (Fajr 20°, Isha 18°, default), `mwl` (18°/17°),
  `isna` (15°/15°), `umm_al_qura` (18.5°, Isha 90 min after Maghrib). Asr is
  Shafi (factor 1) for all.
- `prayer_lead_minutes`: 5, 10, 15, 30 (default 15).
- `quiet_hours`: suppresses widget glances only, across midnight when
  `start > end`; evaluated in the configured location timezone (fallback:
  system local).
- `world_clocks`: max 3 entries `{ label, timezone }`.
- Defaults (call): `weather` and `ai_usage` enabled so the feature is visible
  on first launch; prayer/weather cards show a "Set location" setup state
  until a location is saved. Other widgets default off.
- Widget order in the carousel is fixed: `prayer`, `weather`, `hijri`,
  `ai_usage`, `world_clock`, `system`, filtered by enabled.

New Tauri commands (registered in `lib.rs`):

- `get_widgets_config() -> WidgetsConfigView`
- `save_widgets_config(config) -> Result<WidgetsConfigView, String>` — persists
  to `config.json`, updates engine state, immediately broadcasts
  `widgets-config-updated` to all windows, and triggers a recompute/emit of
  snapshots.
- `search_location(query) -> Result<Vec<LocationResult>, String>` — Open-Meteo
  geocoding (`label`, `latitude`, `longitude`, `timezone`). Network/parse
  failure returns `Err` with a readable message that Hub shows inline. Also
  used by the Hub world-clock picker (only `label` + `timezone` are kept).
- `get_widgets_snapshot() -> Vec<WidgetSnapshot>` — current backend-computed
  cards for the initial load.

Events emitted by the backend (broadcast to all windows):

- `widgets-config-updated` with `WidgetsConfigView` on every successful config
  save, so an already-open notch updates enabled flags/order without reload.
- `widgets-updated` with `Vec<WidgetSnapshot>` whenever backend-computed widget
  data changes (and at least every 30s so countdowns stay fresh).
- `widgets-glance` with `{ widget_id, icon, label, value, accent, dedupe_key }`.

AI usage is not computed by the widget engine. The existing `ai-usage-updated`
listener in `App.svelte` feeds the AI usage widget card; the `ai_usage`
enabled flag only controls card visibility, not quota alerts.

### Backend module `src-tauri/src/widgets/`

- `mod.rs` — types (`WidgetId`, snapshot variants, `WidgetGlanceEvent`),
  `WidgetState` (config + latest snapshots + dedupe state), Tauri commands,
  and `spawn_widget_engine(app)` called from `lib.rs` setup.
- `prayer.rs` — pure local solar calculation from lat/lon/date/timezone;
  returns the five times plus next prayer and minutes remaining (rolls to next
  day's Fajr after Isha). Uses English labels Fajr/Dhuhr/Asr/Maghrib/Isha
  (call, consistent with the app's English UI) plus the location label.
- `weather.rs` — Open-Meteo current + hourly (next 12h) + daily high/low,
  WMO code mapping to buckets `clear | partly_cloudy | cloudy | fog | drizzle
  | rain | snow | thunderstorm`, mapping to icon names `sun | cloud-sun |
  cloud | rain | snow | storm`. Fetch every 30 min while enabled, with 8s
  timeout. Cache at `<app-data>/widgets-weather-cache.json`; includes
  `location_key` and `fetched_at`. On fetch failure keep cached data (matching
  the current location) and mark `stale: true`; if there is no matching cache,
  return an unavailable card.
- `hijri.rs` — pure local tabular Islamic (Kuwaiti) conversion (call; may
  differ from Umm al-Qura by a day); evaluates the date in the shared location
  timezone when configured, otherwise system local time, matching the prayer
  card's day. Returns weekday, day, month name, year.
- `clock.rs` — world clocks using `chrono-tz`; label, `HH:MM`, day offset
  (`-1`, `0`, `+1`). Added in Hub by picking a `search_location` result
  (network needed only while adding; only label + timezone are stored; the
  rendered clock itself is local).
- `system.rs` — CPU % and memory used/total using `sysinfo`, sampled every 5s
  only while the widget is enabled. Battery stays in the status footer.
- Engine loop runs via `tauri::async_runtime::spawn` every 30s (system sample
  on its own 5s sub-interval). On any config change it recomputes immediately.
- Glance dedupe state (prayer day/prayer keys, weather signature + last
  glance time) is persisted in `<app-data>/widgets-state.json` and pruned by
  date, so restarting during a prayer lead window does not re-glance.
- Weather cache stores `location_key` (rounded lat/lon); if the configured
  location no longer matches, the old cache is ignored and the card is
  unavailable until the first fetch for the new location succeeds.

Glance rules (backend, evaluated before emitting):

- **Prayer:** when now is within `prayer_lead_minutes` before the next prayer
  and that prayer/date has not been glanced: label `"Maghrib 18:02"`, value
  `"20m"` (or `"now"`), icon `prayer`. Once per prayer per day.
- **Weather:**
  1. Rain/storm onset: current bucket is not rain-like and rain-like weather
     is forecast within 90 minutes (or next-hour precipitation probability
     ≥ 60%): label `"Rain soon"`, value time e.g. `"14:20"`. Dedupe once per
     onset; persist key in cache.
  2. Bucket/daypart change: dayparts are morning 05–11, midday 11–15,
     afternoon 15–18, evening 18–22 (local timezone); glance when the
     `(daypart, weather bucket)` signature changes from the previously stored
     one, with at least 3 hours since the last weather glance: label e.g.
     `"Afternoon rain"`, value e.g. `"28°"`. Dedupe per `date + daypart +
     bucket`.
- All glances respect quiet hours. No glances when the relevant widget is
  disabled or data is stale/unavailable.

### `kurobar-ui` changes

- New `WidgetsPanel.svelte` (presentational; props: ordered enabled
  `WidgetCard[]`, `onManage`), internal card renderers per widget, dots
  indicator, left/right arrow-key + dot navigation, index clamped when the
  list changes. Empty state: "No widgets enabled" + "Manage widgets" button.
- New `WidgetId`, `WidgetCard`, `WeatherCondition`, `WidgetGlance` types
  exported from `index.ts`, plus snapshot types.
- Card content:
  - Prayer: next prayer name/time + countdown; row of five times; setup state
    when no location; location label.
  - Weather: condition icon, temperature, condition, high/low, rain chance,
    stale/updated hint; setup state when no location.
  - Hijri: weekday, day, month, year.
  - AI usage: compact rows/rings from existing `AiToolQuota[]`; empty hint
    when no tools.
  - World clock: up to 3 rows label + time + day offset; setup hint when empty.
  - System: CPU and RAM bars with percentages.
- `ExpandedHeader.svelte`: extend `ActiveTool` with `"widgets"`; add it as a
  primary tab with a new `widgets` icon (five primary tabs + overflow). Update
  header tests.
- New icons in `src/assets/icons/`: `widgets`, `prayer`, `sun`, `cloud-sun`,
  `cloud`, `rain`, `snow`, `storm`, `clock-world`, `cpu`; register in
  `Icon.svelte`.
- Widgets panel sketch (stage is 140px):

```text
19:42 · Tue 15 Dec     [bot][music][notes][bell][widgets][more]
 ● ● ○
┌──────────────────────────────────────────────┐
│ Maghrib 18:02 · in 20m                       │
│ Fajr 04:31 · Dhuhr 12:10 · Asr 15:22         │
│ Maghrib 18:02 · Isha 19:15    Jakarta         │
└──────────────────────────────────────────────┘
```

### `kurobar-core` frontend wiring

- `App.svelte`:
  - Load widget config + snapshot on mount; listen to
    `widgets-config-updated` (keeps enabled flags/order live when Hub saves),
    `widgets-updated`, and `widgets-glance`; clean listeners on destroy.
  - Build ordered `WidgetCard[]` from enabled flags, backend snapshots, and
    existing `aiTools`; pass to `<WidgetsPanel onManage={() => { void openHub("settings"); ... }} />`
    when `activeTool === "widgets"`.
  - Glance presentation: dedupe by `dedupe_key`. If resting (`idle` or
    `media`), show immediately using `peekData` + `notchState = "peek"` +
    `scheduleTransientReset(3500)`. If only a transient peek/volume pill is
    active, hold at most one pending glance (60s TTL) and show it when that
    pill ends. If expanded, task, capture, shelf, or a utility state is
    active, drop the glance (no long-lived queue, so stale countdowns are
    never shown). Reminders/due banners keep priority; OS peeks may supersede
    a glance. Superseded glances are not requeued.
- Hub `SettingsPage.svelte` (shadcn Card/Switch/Input/Button/ToggleGroup
  already used):
  - New "WIDGETS" card(s): per-widget switches with short descriptions;
    shared Location search (debounced `search_location`, shows selected
    label + timezone); prayer method + lead time; weather glance switch;
    quiet hours switch + start/end time inputs; world clock search/add/remove
    (max 3).
  - Existing Apply button also saves widget config; Reset restores defaults;
    loading loads both `get_settings` and `get_widgets_config`. Hub uses the
    save result directly; the notch receives `widgets-config-updated`.
  - `search_location` errors (network/geocoding) display inline in the
    Location and world-clock fields without clearing the current selection.
- Update `src/hub/api.ts` + `src/hub/types.ts` accordingly.
- Notch `SettingsPanel.svelte` and `ToolsPanel.svelte` stay unchanged.

## Verification

- Rust unit tests: prayer times against known reference (Jakarta, fixed date,
  ±1 min), next-prayer rollover after Isha; Hijri known dates; WMO mapping and
  weather cache/stale/glance signature; quiet-hours wrap; glance dedupe;
  config roundtrip/defaults/backward compatibility; system provider smoke.
- `kurobar-ui` Vitest: Widgets header tab, panel rendering/empty state/dot &
  keyboard navigation; existing header tests updated.
- `npm run check`, `npm run build`, `cargo test --manifest-path
  src-tauri/Cargo.toml --offline`; `kurobar-ui` `npm run check && npm test`.
- Manual: weather network + offline cache path on Linux; note Windows live
  verification is a known gap until tested on hardware.

## Layers / source of truth

- Backend state: Rust `widgets` module + `config.json`.
- Frontend state: `App.svelte` widget snapshots, enabled config, pending glance.
- Presentational components + types + icons: `kurobar-ui` (separate repo,
  release tag bump in `package.json`).
- Settings UI: Hub Settings page in this repo.
