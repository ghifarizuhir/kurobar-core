<script lang="ts">
  import { onMount } from "svelte";
  import { defaultPomodoroConfig } from "kurobar-ui";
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
    fetchPomodoroConfig,
    fetchSettings,
    persistPomodoroConfig,
    persistSettings
  } from "./api";
  import type { CrashReportView, PomodoroConfig } from "./types";

  type Theme = "classic" | "instrument";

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
  let pomodoroConfig = $state<PomodoroConfig>(defaultPomodoroConfig());

  async function load() {
    try {
      const settings = await fetchSettings();
      theme = settings.theme === "instrument" ? "instrument" : "classic";
      autostart = settings.autostart;
      minimizeFullscreen = settings.minimize_fullscreen;
      alerts = settings.ai_quota_alerts;
      maskedKey = settings.openrouter_key_masked;
      pomodoroConfig = await fetchPomodoroConfig();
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
      const updatedPomodoro = await persistPomodoroConfig(pomodoroConfig);
      theme = updated.theme === "instrument" ? "instrument" : "classic";
      autostart = updated.autostart;
      minimizeFullscreen = updated.minimize_fullscreen;
      alerts = updated.ai_quota_alerts;
      maskedKey = updated.openrouter_key_masked;
      pomodoroConfig = updatedPomodoro;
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
    pomodoroConfig = defaultPomodoroConfig();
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
        <Card.Title class="text-[11px] font-normal text-muted-foreground">POMODORO</Card.Title>
      </Card.Header>
      <Separator />
      <Card.Content class="gap-0 px-0">
        <Field.Field orientation="horizontal" class="gap-4 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label for="setting-pomodoro-task" class="text-[13px] leading-snug font-normal">
              Task label
            </Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Shown next to the phase indicator on the notch.
            </Field.Description>
          </Field.Content>
          <Input
            id="setting-pomodoro-task"
            class="h-8 w-[170px]"
            maxlength={40}
            bind:value={pomodoroConfig.task_label}
          />
        </Field.Field>

        <Separator />
        <Field.Field orientation="horizontal" class="gap-4 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label class="text-[13px] leading-snug font-normal">Focus duration</Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Default focus session length.
            </Field.Description>
          </Field.Content>
          <ToggleGroup.Root
            type="single"
            value={String(pomodoroConfig.focus_mins)}
            onValueChange={(value) => {
              const next = Number(value);
              if (next === 15 || next === 25 || next === 45 || next === 60) {
                pomodoroConfig.focus_mins = next;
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
        <Field.Field orientation="horizontal" class="gap-4 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label class="text-[13px] leading-snug font-normal">Short break</Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Break duration between focus sessions.
            </Field.Description>
          </Field.Content>
          <ToggleGroup.Root
            type="single"
            value={String(pomodoroConfig.short_break_mins)}
            onValueChange={(value) => {
              const next = Number(value);
              if (next === 5 || next === 10 || next === 15) {
                pomodoroConfig.short_break_mins = next;
              }
            }}
            variant="outline"
            size="sm"
            aria-label="Pomodoro short break duration"
          >
            <ToggleGroup.Item value="5" class="h-7 px-2 text-xs">5m</ToggleGroup.Item>
            <ToggleGroup.Item value="10" class="h-7 px-2 text-xs">10m</ToggleGroup.Item>
            <ToggleGroup.Item value="15" class="h-7 px-2 text-xs">15m</ToggleGroup.Item>
          </ToggleGroup.Root>
        </Field.Field>

        <Separator />
        <Field.Field orientation="horizontal" class="gap-4 px-3.5 py-3">
          <Field.Content class="gap-0.5">
            <Field.Label class="text-[13px] leading-snug font-normal">Long break</Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Rest after completing a full cycle of {pomodoroConfig.sessions_before_long} sessions.
            </Field.Description>
          </Field.Content>
          <ToggleGroup.Root
            type="single"
            value={String(pomodoroConfig.long_break_mins)}
            onValueChange={(value) => {
              const next = Number(value);
              if (next === 15 || next === 20 || next === 30) {
                pomodoroConfig.long_break_mins = next;
              }
            }}
            variant="outline"
            size="sm"
            aria-label="Pomodoro long break duration"
          >
            <ToggleGroup.Item value="15" class="h-7 px-2 text-xs">15m</ToggleGroup.Item>
            <ToggleGroup.Item value="20" class="h-7 px-2 text-xs">20m</ToggleGroup.Item>
            <ToggleGroup.Item value="30" class="h-7 px-2 text-xs">30m</ToggleGroup.Item>
          </ToggleGroup.Root>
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
