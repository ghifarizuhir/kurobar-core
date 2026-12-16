<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { defaultWidgetsConfig } from "kurobar-ui";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import * as Card from "$lib/components/ui/card/index.js";
  import * as Field from "$lib/components/ui/field/index.js";
  import { Input } from "$lib/components/ui/input/index.js";
  import { Separator } from "$lib/components/ui/separator/index.js";
  import { Switch } from "$lib/components/ui/switch/index.js";
  import * as ToggleGroup from "$lib/components/ui/toggle-group/index.js";
  import {
    clearCrashReports,
    fetchCrashReports,
    fetchSettings,
    fetchWidgetsConfig,
    persistSettings,
    persistWidgetsConfig,
    searchLocation
  } from "./api";
  import type {
    CrashReportView,
    HubWidgetId,
    HubWidgetsConfigView,
    LocationResult,
    WorldClockEntry
  } from "./types";

  type Theme = "classic" | "instrument";

  function defaultHubWidgetsConfig(): HubWidgetsConfigView {
    const base = defaultWidgetsConfig();
    return {
      ...base,
      enabled: {
        ...base.enabled,
        football: false,
        stocks: false,
        pomodoro: true
      },
      football_leagues: ["eng.1", "esp.1", "uefa.champions"],
      stock_symbols: ["NVDA", "AAPL", "TSLA"],
      pomodoro_focus_mins: 25,
      pomodoro_short_break_mins: 5,
      pomodoro_long_break_mins: 15,
      pomodoro_sessions_before_long: 4,
      pomodoro_task_label: "Deep work"
    };
  }

  const widgetRows: { id: HubWidgetId; label: string; description: string }[] = [
    {
      id: "pomodoro",
      label: "Pomodoro",
      description: "Focus timer with duration presets and break cycles."
    },
    {
      id: "prayer",
      label: "Prayer times",
      description: "Next prayer countdown and approaching prayer glance."
    },
    {
      id: "weather",
      label: "Weather",
      description: "Current conditions and rain/change glance."
    },
    {
      id: "football",
      label: "Live football",
      description: "Live scores and upcoming fixtures, 1 match per page."
    },
    {
      id: "stocks",
      label: "Live stocks",
      description: "Live ticker prices and intraday sparklines, 1 stock per page."
    },
    {
      id: "ai_usage",
      label: "AI usage",
      description: "Existing quota rings based on local sessions."
    },
    {
      id: "world_clock",
      label: "World clock",
      description: "Up to three cities across time zones."
    },
    {
      id: "system",
      label: "System monitor",
      description: "Local CPU and memory usage."
    }
  ];

  const prayerMethods = [
    { value: "kemenag", label: "Kemenag" },
    { value: "mwl", label: "MWL" },
    { value: "isna", label: "ISNA" },
    { value: "umm_al_qura", label: "Umm al-Qura" }
  ] as const;

  let theme = $state<Theme>("classic");
  let autostart = $state(false);
  let minimizeFullscreen = $state(false);
  let alerts = $state(true);
  let keyInput = $state("");
  let maskedKey = $state<string | null>(null);
  let saved = $state(false);
  let busy = $state(false);
  let error = $state("");
  let loading = $state(true);
  let reports = $state<CrashReportView[]>([]);
  let diagnosticsMessage = $state("");

  const footballLeagueOptions = [
    { slug: "eng.1", label: "PL" },
    { slug: "esp.1", label: "LaLiga" },
    { slug: "uefa.champions", label: "UCL" },
    { slug: "ita.1", label: "Serie A" },
    { slug: "ger.1", label: "Bundesliga" },
    { slug: "fra.1", label: "Ligue 1" }
  ] as const;

  let widgetsConfig = $state<HubWidgetsConfigView>(defaultHubWidgetsConfig());
  let stockSymbolInput = $state("");
  let stockSymbolError = $state("");
  let locationQuery = $state("");
  let locationResults = $state<LocationResult[]>([]);
  let locationError = $state("");
  let locationSearching = $state(false);
  let locationTimer: ReturnType<typeof setTimeout> | null = null;
  let locationSeq = 0;
  let clockQuery = $state("");
  let clockResults = $state<LocationResult[]>([]);
  let clockError = $state("");
  let clockSearching = $state(false);
  let clockTimer: ReturnType<typeof setTimeout> | null = null;
  let clockSeq = 0;

  async function load() {
    try {
      const settings = await fetchSettings();
      theme = settings.theme === "instrument" ? "instrument" : "classic";
      autostart = settings.autostart;
      minimizeFullscreen = settings.minimize_fullscreen;
      alerts = settings.ai_quota_alerts;
      maskedKey = settings.openrouter_key_masked;
      widgetsConfig = await fetchWidgetsConfig();
      reports = await fetchCrashReports();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void load();
  });

  onDestroy(() => {
    if (locationTimer) clearTimeout(locationTimer);
    if (clockTimer) clearTimeout(clockTimer);
  });

  function clearLocationSearch() {
    locationResults = [];
    locationError = "";
    locationSearching = false;
  }

  function onLocationInput() {
    if (locationTimer) clearTimeout(locationTimer);
    const query = locationQuery.trim();
    if (!query) {
      locationSeq += 1;
      clearLocationSearch();
      return;
    }
    locationTimer = setTimeout(() => void runLocationSearch(query), 350);
  }

  async function runLocationSearch(query: string) {
    const seq = ++locationSeq;
    locationSearching = true;
    locationError = "";
    try {
      const results = await searchLocation(query);
      if (seq !== locationSeq) return;
      locationResults = results;
    } catch {
      if (seq !== locationSeq) return;
      locationResults = [];
      locationError = "Couldn't search locations. Check your connection and try again.";
    } finally {
      if (seq === locationSeq) locationSearching = false;
    }
  }

  function selectLocation(result: LocationResult) {
    widgetsConfig.location = result;
    locationQuery = "";
    clearLocationSearch();
  }

  function clearLocation() {
    widgetsConfig.location = null;
  }

  function clearClockSearch() {
    clockResults = [];
    clockError = "";
    clockSearching = false;
  }

  function onClockInput() {
    if (clockTimer) clearTimeout(clockTimer);
    const query = clockQuery.trim();
    if (!query) {
      clockSeq += 1;
      clearClockSearch();
      return;
    }
    clockTimer = setTimeout(() => void runClockSearch(query), 350);
  }

  async function runClockSearch(query: string) {
    const seq = ++clockSeq;
    clockSearching = true;
    clockError = "";
    try {
      const results = await searchLocation(query);
      if (seq !== clockSeq) return;
      clockResults = results;
    } catch {
      if (seq !== clockSeq) return;
      clockResults = [];
      clockError = "Couldn't search locations. Check your connection and try again.";
    } finally {
      if (seq === clockSeq) clockSearching = false;
    }
  }

  function addClock(result: LocationResult) {
    if (widgetsConfig.world_clocks.length >= 3) return;
    const entry: WorldClockEntry = { label: result.label, timezone: result.timezone };
    if (
      !widgetsConfig.world_clocks.some(
        (clock) => clock.label === entry.label && clock.timezone === entry.timezone
      )
    ) {
      widgetsConfig.world_clocks = [...widgetsConfig.world_clocks, entry];
    }
    clockQuery = "";
    clearClockSearch();
  }

  function removeClock(index: number) {
    widgetsConfig.world_clocks = widgetsConfig.world_clocks.filter((_, i) => i !== index);
  }

  async function apply() {
    busy = true;
    error = "";
    try {
      const updated = await persistSettings({
        theme,
        autostart,
        minimize_fullscreen: minimizeFullscreen,
        ai_quota_alerts: alerts,
        openrouter_api_key: keyInput.trim() || undefined,
      });
      const updatedWidgets = await persistWidgetsConfig(widgetsConfig);
      theme = updated.theme === "instrument" ? "instrument" : "classic";
      autostart = updated.autostart;
      minimizeFullscreen = updated.minimize_fullscreen;
      alerts = updated.ai_quota_alerts;
      maskedKey = updated.openrouter_key_masked;
      widgetsConfig = updatedWidgets;
      keyInput = "";
      saved = true;
      setTimeout(() => (saved = false), 1600);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function copyText(text: string): Promise<boolean> {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      // Fall back for WebViews where the async clipboard is unavailable.
    }
    try {
      const area = document.createElement("textarea");
      area.value = text;
      area.style.position = "fixed";
      area.style.opacity = "0";
      document.body.appendChild(area);
      area.focus();
      area.select();
      const copied = document.execCommand("copy");
      area.remove();
      return copied;
    } catch {
      return false;
    }
  }

  async function copyLatestReport() {
    const latest = reports[0];
    if (!latest) return;
    diagnosticsMessage = (await copyText(latest.body))
      ? "Latest report copied."
      : "Couldn't copy the report. Check clipboard permissions and try again.";
  }

  async function clearReports() {
    try {
      await clearCrashReports();
      reports = [];
      diagnosticsMessage = "Crash reports cleared.";
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  function reportTime(ts: number): string {
    return new Date(ts * 1000).toLocaleString();
  }

  function reset() {
    theme = "classic";
    autostart = false;
    alerts = true;
    keyInput = "";
    widgetsConfig = defaultHubWidgetsConfig();
    stockSymbolInput = "";
    stockSymbolError = "";
    locationQuery = "";
    clockQuery = "";
    locationSeq += 1;
    clockSeq += 1;
    clearLocationSearch();
    clearClockSearch();
  }
  function toggleFootballLeague(slug: string) {
    const exists = widgetsConfig.football_leagues.includes(slug);
    if (exists) {
      widgetsConfig.football_leagues = widgetsConfig.football_leagues.filter((s) => s !== slug);
      return;
    }
    if (widgetsConfig.football_leagues.length >= 3) return;
    widgetsConfig.football_leagues = [...widgetsConfig.football_leagues, slug];
  }

  function addStockSymbol() {
    const sym = stockSymbolInput.trim().toUpperCase();
    if (!sym) return;
    if (!/^[A-Z0-9.\-^]{1,12}$/.test(sym)) {
      stockSymbolError = "Use 1–12 ticker characters (e.g. NVDA, BBCA.JK, ^GSPC).";
      return;
    }
    if (widgetsConfig.stock_symbols.includes(sym)) {
      stockSymbolError = `${sym} is already in your watchlist.`;
      return;
    }
    if (widgetsConfig.stock_symbols.length >= 5) {
      stockSymbolError = "Up to 5 stock symbols are allowed.";
      return;
    }
    stockSymbolError = "";
    widgetsConfig.stock_symbols = [...widgetsConfig.stock_symbols, sym];
    stockSymbolInput = "";
  }

  function removeStockSymbol(index: number) {
    widgetsConfig.stock_symbols = widgetsConfig.stock_symbols.filter((_, i) => i !== index);
  }
</script>

<div class="mb-4">
  <h1 class="m-0 text-2xl font-semibold tracking-[-0.02em]">Settings</h1>
  <p class="mt-1 text-[13px] text-muted-foreground">These settings apply to the notch and the Hub.</p>
</div>

{#if error}
  <p class="mb-3 text-xs text-destructive">{error}</p>
{/if}

{#if loading}
  <div class="py-6 text-center text-xs text-muted-foreground">Loading settings…</div>
{:else}
  <div class="flex flex-col gap-4">
    <Card.Root class="gap-0 py-0">
      <Card.Header class="px-3.5 py-2.5">
        <Card.Title class="text-[11px] font-normal text-muted-foreground">APPEARANCE</Card.Title>
      </Card.Header>
      <Separator />
      <Card.Content class="gap-0 px-0">
        <Field.Field orientation="horizontal" class="gap-4 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label class="text-[13px] leading-snug font-normal">Theme</Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Choose how the notch looks.
            </Field.Description>
          </Field.Content>
          <ToggleGroup.Root
            type="single"
            value={theme}
            onValueChange={(value) => {
              if (value === "classic" || value === "instrument") theme = value;
            }}
            variant="outline"
            size="sm"
            aria-label="Theme"
          >
            <ToggleGroup.Item value="classic" class="h-7 px-2.5 text-xs">Classic</ToggleGroup.Item>
            <ToggleGroup.Item value="instrument" class="h-7 px-2.5 text-xs">
              Instrument
            </ToggleGroup.Item>
          </ToggleGroup.Root>
        </Field.Field>
      </Card.Content>
    </Card.Root>

    <Card.Root class="gap-0 py-0">
      <Card.Header class="px-3.5 py-2.5">
        <Card.Title class="text-[11px] font-normal text-muted-foreground">BEHAVIOR</Card.Title>
      </Card.Header>
      <Separator />
      <Card.Content class="gap-0 px-0">
        <Field.Field orientation="horizontal" class="gap-4 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label for="setting-autostart" class="text-[13px] leading-snug font-normal">
              Start at sign-in
            </Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Open KuroBar automatically when you sign in.
            </Field.Description>
          </Field.Content>
          <Switch id="setting-autostart" bind:checked={autostart} />
        </Field.Field>
        <Separator />
        <Field.Field
          orientation="horizontal"
          class="gap-4 px-3.5 py-3"
        >
          <Field.Content class="gap-0.5">
            <Field.Label for="setting-minimize-idle" class="text-[13px] leading-snug font-normal">
              Minimize when maximized
            </Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Shrink the notch to a slim bar when the active window is maximized.
            </Field.Description>
          </Field.Content>
          <Switch id="setting-minimize-idle" bind:checked={minimizeFullscreen} />
        </Field.Field>
      </Card.Content>
    </Card.Root>

    <Card.Root class="gap-0 py-0">
      <Card.Header class="px-3.5 py-2.5">
        <Card.Title class="text-[11px] font-normal text-muted-foreground">WIDGETS</Card.Title>
      </Card.Header>
      <Separator />
      <Card.Content class="gap-0 px-0">
        {#each widgetRows as row, index (row.id)}{#if index > 0}<Separator />{/if}
          <Field.Field orientation="horizontal" class="gap-4 px-3.5 py-3">
            <Field.Content class="gap-0.5">
              <Field.Label for={`widget-${row.id}`} class="text-[13px] leading-snug font-normal">
                {row.label}
              </Field.Label>
              <Field.Description class="text-[11px] leading-snug text-muted-foreground">
                {row.description}
              </Field.Description>
            </Field.Content>
            <Switch id={`widget-${row.id}`} bind:checked={widgetsConfig.enabled[row.id]} />
          </Field.Field>
        {/each}

        <Separator />
        <Field.Field class="gap-2 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label class="text-[13px] leading-snug font-normal">Location</Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Used for prayer times and weather. Search a city to update.
            </Field.Description>
          </Field.Content>
          {#if widgetsConfig.location}
            <div class="flex items-center justify-between gap-2 rounded-md border border-border bg-secondary/40 px-2.5 py-1.5">
              <div class="min-w-0">
                <div class="truncate text-xs font-medium">{widgetsConfig.location.label}</div>
                <div class="truncate text-[11px] text-muted-foreground">
                  {widgetsConfig.location.timezone}
                </div>
              </div>
              <Button type="button" variant="outline" size="sm" class="h-7 text-xs" onclick={clearLocation}>
                Clear
              </Button>
            </div>
          {/if}
          <div class="flex flex-col gap-1.5">
            <Input
              id="widget-location-search"
              placeholder="Search city…"
              autocomplete="off"
              bind:value={locationQuery}
              oninput={onLocationInput}
            />
            {#if locationSearching}
              <span class="text-[11px] text-muted-foreground">Searching…</span>
            {/if}
            {#if locationError}
              <span class="text-[11px] text-destructive">{locationError}</span>
            {/if}
            {#if locationResults.length > 0}
              <div class="flex max-h-40 flex-col overflow-auto rounded-md border border-border">
                {#each locationResults as result (`${result.label}-${result.latitude}-${result.longitude}`)}
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    class="h-auto w-full justify-between gap-2 rounded-none px-2.5 py-1.5 text-left text-xs font-normal"
                    onclick={() => selectLocation(result)}
                  >
                    <span class="truncate">{result.label}</span>
                    <span class="shrink-0 text-[11px] text-muted-foreground">{result.timezone}</span>
                  </Button>
                {/each}
              </div>
            {/if}
          </div>
        </Field.Field>

        <Separator />
        <Field.Field orientation="horizontal" class="gap-4 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label for="setting-pomodoro-task" class="text-[13px] leading-snug font-normal">
              Pomodoro task label
            </Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Shown next to the phase indicator on the notch.
            </Field.Description>
          </Field.Content>
          <Input
            id="setting-pomodoro-task"
            class="h-8 w-[170px]"
            maxlength={40}
            bind:value={widgetsConfig.pomodoro_task_label}
          />
        </Field.Field>

        <Separator />
        <Field.Field orientation="horizontal" class="gap-4 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label class="text-[13px] leading-snug font-normal">Pomodoro focus duration</Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Default focus session length (5m short breaks).
            </Field.Description>
          </Field.Content>
          <ToggleGroup.Root
            type="single"
            value={String(widgetsConfig.pomodoro_focus_mins)}
            onValueChange={(value) => {
              const next = Number(value);
              if (next === 15 || next === 25 || next === 45 || next === 60) {
                widgetsConfig.pomodoro_focus_mins = next;
              }
            }}
            variant="outline"
            size="sm"
            aria-label="Pomodoro focus duration"
          >
            <ToggleGroup.Item value="15" class="h-7 px-2 text-xs">15m</ToggleGroup.Item>
            <ToggleGroup.Item value="25" class="h-7 px-2 text-xs">25m</ToggleGroup.Item>
            <ToggleGroup.Item value="45" class="h-7 px-2 text-xs">45m</ToggleGroup.Item>
            <ToggleGroup.Item value="60" class="h-7 px-2 text-xs">60m</ToggleGroup.Item>
          </ToggleGroup.Root>
        </Field.Field>

        <Separator />
        <Field.Field class="gap-2 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label class="text-[13px] leading-snug font-normal">Prayer method</Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Calculation angles used for Fajr and Isha.
            </Field.Description>
          </Field.Content>
          <ToggleGroup.Root
            type="single"
            value={widgetsConfig.prayer_method}
            onValueChange={(value) => {
              if (value === "kemenag" || value === "mwl" || value === "isna" || value === "umm_al_qura") {
                widgetsConfig.prayer_method = value;
              }
            }}
            variant="outline"
            size="sm"
            aria-label="Prayer method"
          >
            {#each prayerMethods as method (method.value)}
              <ToggleGroup.Item value={method.value} class="h-7 px-2 text-xs">
                {method.label}
              </ToggleGroup.Item>
            {/each}
          </ToggleGroup.Root>
        </Field.Field>

        <Separator />
        <Field.Field orientation="horizontal" class="gap-4 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label class="text-[13px] leading-snug font-normal">Prayer lead time</Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Show the approaching prayer glance this many minutes before.
            </Field.Description>
          </Field.Content>
          <ToggleGroup.Root
            type="single"
            value={String(widgetsConfig.prayer_lead_minutes)}
            onValueChange={(value) => {
              const next = Number(value);
              if (next === 5 || next === 10 || next === 15 || next === 30) {
                widgetsConfig.prayer_lead_minutes = next;
              }
            }}
            variant="outline"
            size="sm"
            aria-label="Prayer lead time"
          >
            <ToggleGroup.Item value="5" class="h-7 px-2 text-xs">5m</ToggleGroup.Item>
            <ToggleGroup.Item value="10" class="h-7 px-2 text-xs">10m</ToggleGroup.Item>
            <ToggleGroup.Item value="15" class="h-7 px-2 text-xs">15m</ToggleGroup.Item>
            <ToggleGroup.Item value="30" class="h-7 px-2 text-xs">30m</ToggleGroup.Item>
          </ToggleGroup.Root>
        </Field.Field>

        <Separator />
        <Field.Field orientation="horizontal" class="gap-4 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label for="setting-weather-glances" class="text-[13px] leading-snug font-normal">
              Weather glances
            </Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Show a glance when rain approaches or the daypart weather changes.
            </Field.Description>
          </Field.Content>
          <Switch id="setting-weather-glances" bind:checked={widgetsConfig.weather_glances} />
        </Field.Field>

        <Separator />
        <Field.Field orientation="horizontal" class="gap-4 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label for="setting-quiet-hours" class="text-[13px] leading-snug font-normal">
              Quiet hours
            </Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Suppress widget glances during this window.
            </Field.Description>
          </Field.Content>
          <Switch id="setting-quiet-hours" bind:checked={widgetsConfig.quiet_hours.enabled} />
        </Field.Field>

        <Separator />
        <Field.Field orientation="horizontal" class="gap-4 px-3.5 py-3" data-disabled={!widgetsConfig.quiet_hours.enabled}>
          <Field.Content class="gap-0.5">
            <Field.Label class="text-[13px] leading-snug font-normal">Quiet hours window</Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Glances stay silent between these times.
            </Field.Description>
          </Field.Content>
          <div class="flex shrink-0 items-center gap-2">
            <Input
              type="time"
              class="h-8 w-[110px]"
              aria-label="Quiet hours start"
              bind:value={widgetsConfig.quiet_hours.start}
              disabled={!widgetsConfig.quiet_hours.enabled}
            />
            <span class="text-xs text-muted-foreground">to</span>
            <Input
              type="time"
              class="h-8 w-[110px]"
              aria-label="Quiet hours end"
              bind:value={widgetsConfig.quiet_hours.end}
              disabled={!widgetsConfig.quiet_hours.enabled}
            />
          </div>
        </Field.Field>

        <Separator />
        <Field.Field class="gap-2 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label class="text-[13px] leading-snug font-normal">Football leagues</Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Pick up to 3 competitions for the Live football widget.
            </Field.Description>
          </Field.Content>
          <div class="flex flex-wrap gap-1.5">
            {#each footballLeagueOptions as league (league.slug)}
              {@const selected = widgetsConfig.football_leagues.includes(league.slug)}
              <Button
                type="button"
                variant={selected ? "default" : "outline"}
                size="sm"
                class="h-7 px-2.5 text-xs"
                onclick={() => toggleFootballLeague(league.slug)}
              >
                {league.label}
              </Button>
            {/each}
          </div>
        </Field.Field>

        <Separator />
        <Field.Field class="gap-2 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label class="text-[13px] leading-snug font-normal">Stock watchlist</Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Add up to 5 ticker symbols (1 per page in the notch).
            </Field.Description>
          </Field.Content>
          {#if widgetsConfig.stock_symbols.length > 0}
            <div class="flex flex-wrap gap-1.5">
              {#each widgetsConfig.stock_symbols as sym, index (sym)}
                <div class="flex items-center gap-1.5 rounded-md border border-border bg-secondary/40 px-2 py-1 text-xs">
                  <span class="font-medium">{sym}</span>
                  <button
                    type="button"
                    class="text-muted-foreground hover:text-foreground"
                    aria-label={`Remove ${sym}`}
                    onclick={() => removeStockSymbol(index)}
                  >
                    ×
                  </button>
                </div>
              {/each}
            </div>
          {/if}
          {#if widgetsConfig.stock_symbols.length < 5}
            <div class="flex items-center gap-2">
              <Input
                id="widget-stock-symbol"
                placeholder="Add ticker (e.g. NVDA, AAPL, BBCA.JK)"
                autocomplete="off"
                bind:value={stockSymbolInput}
                onkeydown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    addStockSymbol();
                  }
                }}
              />
              <Button type="button" variant="outline" size="sm" class="h-8 shrink-0 text-xs" onclick={addStockSymbol}>
                Add
              </Button>
            </div>
            {#if stockSymbolError}
              <span class="text-[11px] text-destructive">{stockSymbolError}</span>
            {/if}
          {/if}
        </Field.Field>

        <Separator />
        <Field.Field class="gap-2 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label class="text-[13px] leading-snug font-normal">World clock cities</Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Add up to three cities. Only the label and timezone are saved.
            </Field.Description>
          </Field.Content>
          {#if widgetsConfig.world_clocks.length > 0}
            <div class="flex flex-col gap-1.5">
              {#each widgetsConfig.world_clocks as clock, index (clock.label + clock.timezone)}
                <div class="flex items-center justify-between gap-2 rounded-md border border-border bg-secondary/40 px-2.5 py-1.5">
                  <div class="min-w-0">
                    <div class="truncate text-xs font-medium">{clock.label}</div>
                    <div class="truncate text-[11px] text-muted-foreground">{clock.timezone}</div>
                  </div>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    class="h-7 text-xs"
                    aria-label={`Remove ${clock.label}`}
                    onclick={() => removeClock(index)}
                  >
                    Remove
                  </Button>
                </div>
              {/each}
            </div>
          {/if}
          {#if widgetsConfig.world_clocks.length < 3}
            <div class="flex flex-col gap-1.5">
              <Input
                id="widget-clock-search"
                placeholder="Search city…"
                autocomplete="off"
                bind:value={clockQuery}
                oninput={onClockInput}
              />
              {#if clockSearching}
                <span class="text-[11px] text-muted-foreground">Searching…</span>
              {/if}
              {#if clockError}
                <span class="text-[11px] text-destructive">{clockError}</span>
              {/if}
              {#if clockResults.length > 0}
                <div class="flex max-h-40 flex-col overflow-auto rounded-md border border-border">
                  {#each clockResults as result (`${result.label}-${result.latitude}-${result.longitude}`)}
                    <Button
                      type="button"
                      variant="ghost"
                      size="sm"
                      class="h-auto w-full justify-between gap-2 rounded-none px-2.5 py-1.5 text-left text-xs font-normal"
                      onclick={() => addClock(result)}
                    >
                      <span class="truncate">{result.label}</span>
                      <span class="shrink-0 text-[11px] text-muted-foreground">{result.timezone}</span>
                    </Button>
                  {/each}
                </div>
              {/if}
            </div>
          {:else}
            <span class="text-[11px] text-muted-foreground">Maximum of 3 cities reached.</span>
          {/if}
        </Field.Field>
      </Card.Content>
    </Card.Root>

    <Card.Root class="gap-0 py-0">
      <Card.Header class="px-3.5 py-2.5">
        <Card.Title class="text-[11px] font-normal text-muted-foreground">AI</Card.Title>
      </Card.Header>
      <Separator />
      <Card.Content class="gap-0 px-0">
        <Field.Field orientation="horizontal" class="gap-4 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label class="text-[13px] leading-snug font-normal">Routing mode</Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Uses local rules first and the AI model only when needed.
            </Field.Description>
          </Field.Content>
          <Badge
            variant="outline"
            class="border-success/30 bg-success/15 px-2 text-[11px] font-semibold tracking-wide text-success"
          >
            Local
          </Badge>
        </Field.Field>
        <Separator />
        <Field.Field orientation="horizontal" class="gap-4 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label for="setting-alerts" class="text-[13px] leading-snug font-normal">
              Quota alerts
            </Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Show a warning when an AI usage limit is almost reached.
            </Field.Description>
          </Field.Content>
          <Switch id="setting-alerts" bind:checked={alerts} />
        </Field.Field>
        <Separator />
        <Field.Field orientation="horizontal" class="gap-4 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label for="setting-openrouter-key" class="text-[13px] leading-snug font-normal">
              OpenRouter key
            </Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              {maskedKey ? `Saved (${maskedKey})` : "Optional. Used for AI replies when needed."}
            </Field.Description>
          </Field.Content>
          <div class="min-w-0 flex-1 max-w-[420px]">
            <Input
              id="setting-openrouter-key"
              type="password"
              bind:value={keyInput}
              placeholder="Paste your API key"
            />
          </div>
        </Field.Field>
      </Card.Content>
    </Card.Root>

    <Card.Root class="gap-0 py-0">
      <Card.Header class="px-3.5 py-2.5">
        <Card.Title class="text-[11px] font-normal text-muted-foreground">DIAGNOSTICS</Card.Title>
      </Card.Header>
      <Separator />
      <Card.Content class="gap-0 px-0">
        <Field.Field orientation="horizontal" class="gap-4 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label class="text-[13px] leading-snug font-normal">Crash reports</Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              {reports.length === 0
                ? "No crashes recorded. Reports stay on this device."
                : `${reports.length} report${reports.length === 1 ? "" : "s"} on this device · latest ${reportTime(reports[0].created_at)}`}
            </Field.Description>
          </Field.Content>
          <Badge
            variant="outline"
            class={reports.length > 0
              ? "border-warning/30 bg-warning/15 px-2 text-[11px] font-semibold tracking-wide text-warning"
              : "border-border bg-secondary px-2 text-[11px] font-semibold tracking-wide text-muted-foreground"}
          >
            {reports.length}
          </Badge>
        </Field.Field>
        <Separator />
        <Field.Field orientation="horizontal" class="gap-4 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label class="text-[13px] leading-snug font-normal">Privacy</Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Reports include error details, app version, and platform. Nothing is
              uploaded. Review a report before sharing it.
            </Field.Description>
          </Field.Content>
          <div class="flex shrink-0 items-center gap-2">
            <Button
              variant="outline"
              size="sm"
              class="text-xs"
              disabled={reports.length === 0}
              onclick={() => void copyLatestReport()}
            >
              Copy latest report
            </Button>
            <Button
              variant="outline"
              size="sm"
              class="text-xs"
              disabled={reports.length === 0}
              onclick={() => void clearReports()}
            >
              Clear reports
            </Button>
          </div>
        </Field.Field>
        {#if diagnosticsMessage}
          <Separator />
          <p class="px-3.5 py-2.5 text-[11px] text-success">{diagnosticsMessage}</p>
        {/if}
      </Card.Content>
    </Card.Root>
  </div>

  <div class="mt-4 flex items-center justify-between gap-3">
    <div>
      {#if saved}<span class="text-xs text-success">Saved</span>{/if}
    </div>
    <div class="flex items-center gap-2">
      <Button variant="outline" size="sm" class="text-xs" onclick={reset}>
        Reset to defaults
      </Button>
      <Button size="sm" class="text-xs font-semibold" disabled={busy} onclick={() => void apply()}>
        {busy ? "Applying…" : "Apply"}
      </Button>
    </div>
  </div>
{/if}
