<script lang="ts">
  import { onMount } from "svelte";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import * as Card from "$lib/components/ui/card/index.js";
  import * as Field from "$lib/components/ui/field/index.js";
  import { Input } from "$lib/components/ui/input/index.js";
  import { Separator } from "$lib/components/ui/separator/index.js";
  import { Switch } from "$lib/components/ui/switch/index.js";
  import * as ToggleGroup from "$lib/components/ui/toggle-group/index.js";
  import { clearCrashReports, fetchCrashReports, fetchSettings, persistSettings } from "./api";
  import type { CrashReportView } from "./types";

  type Theme = "classic" | "instrument";

  let theme = $state<Theme>("classic");
  let autostart = $state(false);
  let alerts = $state(true);
  let keyInput = $state("");
  let maskedKey = $state<string | null>(null);
  let saved = $state(false);
  let busy = $state(false);
  let error = $state("");
  let loading = $state(true);
  let reports = $state<CrashReportView[]>([]);
  let diagnosticsMessage = $state("");

  async function load() {
    try {
      const settings = await fetchSettings();
      theme = settings.theme === "instrument" ? "instrument" : "classic";
      autostart = settings.autostart;
      alerts = settings.ai_quota_alerts;
      maskedKey = settings.openrouter_key_masked;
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
        ai_quota_alerts: alerts,
        openrouter_api_key: keyInput.trim() || undefined,
      });
      maskedKey = updated.openrouter_key_masked;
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
          data-disabled={true}
        >
          <Field.Content class="gap-0.5">
            <Field.Label for="setting-minimize-idle" class="text-[13px] leading-snug font-normal">
              Minimize when idle
            </Field.Label>
            <Field.Description class="text-[11px] leading-snug text-muted-foreground">
              Not available in this version.
            </Field.Description>
          </Field.Content>
          <Switch id="setting-minimize-idle" disabled />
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
            class="border-success/30 bg-success/15 px-2 text-[10px] font-semibold tracking-wide text-success"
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
              ? "border-warning/30 bg-warning/15 px-2 text-[10px] font-semibold tracking-wide text-warning"
              : "border-border bg-secondary px-2 text-[10px] font-semibold tracking-wide text-muted-foreground"}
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
