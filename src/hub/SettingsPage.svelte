<script lang="ts">
  import { onMount } from "svelte";
  import { defaultPomodoroConfig } from "kurobar-ui";
  import { Button } from "$lib/components/ui/button/index.js";
  import { Switch } from "$lib/components/ui/switch/index.js";
  import { cn } from "$lib/utils.js";
  import {
    clearCrashReports,
    fetchCrashReports,
    fetchPomodoroConfig,
    fetchSettings,
    persistPomodoroConfig,
    persistSettings,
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
    minimizeFullscreen = false;
    alerts = true;
    keyInput = "";
    pomodoroConfig = defaultPomodoroConfig();
  }
</script>

<div class="mb-5">
  <h1 class="m-0 text-[26px] font-bold tracking-[-0.025em] text-[#FAFAFA]">Settings</h1>
  <p class="mt-1 text-[13px] text-[#A1A1AA]">
    These settings apply immediately to both the desktop Notch and Hub.
  </p>
</div>

{#if error}
  <p class="mb-4 text-xs text-destructive">{error}</p>
{/if}

{#if loading}
  <div class="py-8 text-center text-xs text-[#71717A]">Loading settings…</div>
{:else}
  <div class="flex flex-col gap-4">
    <!-- Notch Live Preview -->
    <div class="rounded-[16px] border border-[#27272A] bg-[#111113] p-4">
      <div class="flex items-center justify-between">
        <span class="text-[11px] font-semibold tracking-[0.06em] text-[#71717A] uppercase">
          Notch Live Preview
        </span>
        <span class="text-[12px] text-[#A1A1AA]">
          {theme === "classic" ? "Classic Theme" : "Instrument Theme"}
        </span>
      </div>

      <div class="mt-4 mb-1 flex justify-center">
        <div
          class={cn(
            "flex h-[50px] w-full max-w-[380px] items-center justify-between gap-3 rounded-full border px-4 transition-colors",
            theme === "classic"
              ? "border-[#27272A] bg-[#000000]"
              : "border-[#3F3F46] bg-[#141418]",
          )}
        >
          <div class="flex min-w-0 items-center gap-2">
            <span class="size-2 shrink-0 rounded-full bg-[#F59E0B]"></span>
            <span class="text-[11px] font-bold tracking-[0.06em] text-[#F59E0B] uppercase">
              Focus
            </span>
            <span class="text-[#52525B]">·</span>
            <span class="truncate text-[13px] font-medium text-[#FAFAFA]">
              {pomodoroConfig.task_label.trim() || "Focus"}
            </span>
          </div>
          <div class="flex shrink-0 items-center gap-2.5">
            <span class="font-mono text-[14px] font-semibold text-[#FAFAFA] tabular-nums">
              {String(pomodoroConfig.focus_mins).padStart(2, "0")}:00
            </span>
            <span class="rounded-full bg-[#FAFAFA] px-3 py-1 text-[11px] font-semibold text-[#09090B]">
              Pause
            </span>
          </div>
        </div>
      </div>
    </div>

    <!-- General & Notch -->
    <div class="divide-y divide-[#1F1F23] rounded-[16px] border border-[#27272A] bg-[#111113]">
      <div class="flex items-center justify-between gap-4 px-4 py-3.5">
        <div>
          <div class="text-[14px] font-medium text-[#FAFAFA]">Theme</div>
          <div class="mt-0.5 text-[12px] text-[#A1A1AA]">
            Choose how the desktop notch surface looks.
          </div>
        </div>
        <div class="flex items-center gap-1 rounded-full border border-[#27272A] bg-[#141417] p-1">
          <button
            type="button"
            class={cn(
              "h-8 rounded-full px-3.5 text-[12px] font-semibold transition-colors",
              theme === "classic"
                ? "bg-[#FAFAFA] text-[#09090B]"
                : "text-[#A1A1AA] hover:text-[#FAFAFA]",
            )}
            onclick={() => (theme = "classic")}
          >
            Classic
          </button>
          <button
            type="button"
            class={cn(
              "h-8 rounded-full px-3.5 text-[12px] font-semibold transition-colors",
              theme === "instrument"
                ? "bg-[#FAFAFA] text-[#09090B]"
                : "text-[#A1A1AA] hover:text-[#FAFAFA]",
            )}
            onclick={() => (theme = "instrument")}
          >
            Instrument
          </button>
        </div>
      </div>

      <div class="flex items-center justify-between gap-4 px-4 py-3.5">
        <div>
          <label for="setting-autostart" class="text-[14px] font-medium text-[#FAFAFA]">
            Start at sign-in
          </label>
          <div class="mt-0.5 text-[12px] text-[#A1A1AA]">
            Launch KuroBar automatically on sign-in.
          </div>
        </div>
        <Switch id="setting-autostart" bind:checked={autostart} />
      </div>

      <div class="flex items-center justify-between gap-4 px-4 py-3.5">
        <div>
          <label for="setting-minimize-idle" class="text-[14px] font-medium text-[#FAFAFA]">
            Minimize when maximized
          </label>
          <div class="mt-0.5 text-[12px] text-[#A1A1AA]">
            Shrink the notch when the active window is maximized.
          </div>
        </div>
        <Switch id="setting-minimize-idle" bind:checked={minimizeFullscreen} />
      </div>
    </div>

    <!-- Pomodoro -->
    <div class="divide-y divide-[#1F1F23] rounded-[16px] border border-[#27272A] bg-[#111113]">
      <div class="flex items-center justify-between gap-4 px-4 py-3.5">
        <div>
          <label for="setting-pomodoro-task" class="text-[14px] font-medium text-[#FAFAFA]">
            Task label
          </label>
          <div class="mt-0.5 text-[12px] text-[#A1A1AA]">
            Shown next to the phase indicator on the notch.
          </div>
        </div>
        <input
          id="setting-pomodoro-task"
          type="text"
          maxlength={40}
          bind:value={pomodoroConfig.task_label}
          class="h-9 w-[180px] rounded-full border border-[#27272A] bg-[#141417] px-4 text-[13px] text-[#FAFAFA] focus:border-[#3F3F46] focus:outline-none"
        />
      </div>

      <div class="flex items-center justify-between gap-4 px-4 py-3.5">
        <div>
          <div class="text-[14px] font-medium text-[#FAFAFA]">Focus duration</div>
          <div class="mt-0.5 text-[12px] text-[#A1A1AA]">Default focus session length.</div>
        </div>
        <div class="flex items-center gap-1 rounded-full border border-[#27272A] bg-[#141417] p-1">
          {#each [15, 25, 45, 60] as mins (mins)}
            <button
              type="button"
              class={cn(
                "h-8 rounded-full px-3 text-[12px] font-semibold transition-colors",
                pomodoroConfig.focus_mins === mins
                  ? "bg-[#FAFAFA] text-[#09090B]"
                  : "text-[#A1A1AA] hover:text-[#FAFAFA]",
              )}
              onclick={() => (pomodoroConfig.focus_mins = mins)}
            >
              {mins}m
            </button>
          {/each}
        </div>
      </div>

      <div class="flex items-center justify-between gap-4 px-4 py-3.5">
        <div>
          <div class="text-[14px] font-medium text-[#FAFAFA]">Short break</div>
          <div class="mt-0.5 text-[12px] text-[#A1A1AA]">
            Break duration between focus sessions.
          </div>
        </div>
        <div class="flex items-center gap-1 rounded-full border border-[#27272A] bg-[#141417] p-1">
          {#each [5, 10, 15] as mins (mins)}
            <button
              type="button"
              class={cn(
                "h-8 rounded-full px-3 text-[12px] font-semibold transition-colors",
                pomodoroConfig.short_break_mins === mins
                  ? "bg-[#FAFAFA] text-[#09090B]"
                  : "text-[#A1A1AA] hover:text-[#FAFAFA]",
              )}
              onclick={() => (pomodoroConfig.short_break_mins = mins)}
            >
              {mins}m
            </button>
          {/each}
        </div>
      </div>

      <div class="flex items-center justify-between gap-4 px-4 py-3.5">
        <div>
          <div class="text-[14px] font-medium text-[#FAFAFA]">Long break</div>
          <div class="mt-0.5 text-[12px] text-[#A1A1AA]">
            Rest after completing {pomodoroConfig.sessions_before_long} focus sessions.
          </div>
        </div>
        <div class="flex items-center gap-1 rounded-full border border-[#27272A] bg-[#141417] p-1">
          {#each [15, 20, 30] as mins (mins)}
            <button
              type="button"
              class={cn(
                "h-8 rounded-full px-3 text-[12px] font-semibold transition-colors",
                pomodoroConfig.long_break_mins === mins
                  ? "bg-[#FAFAFA] text-[#09090B]"
                  : "text-[#A1A1AA] hover:text-[#FAFAFA]",
              )}
              onclick={() => (pomodoroConfig.long_break_mins = mins)}
            >
              {mins}m
            </button>
          {/each}
        </div>
      </div>
    </div>

    <!-- AI & Diagnostics -->
    <div class="divide-y divide-[#1F1F23] rounded-[16px] border border-[#27272A] bg-[#111113]">
      <div class="flex items-center justify-between gap-4 px-4 py-3.5">
        <div>
          <label for="setting-alerts" class="text-[14px] font-medium text-[#FAFAFA]">
            AI quota alerts
          </label>
          <div class="mt-0.5 text-[12px] text-[#A1A1AA]">
            Show a warning when an AI usage limit is almost reached.
          </div>
        </div>
        <Switch id="setting-alerts" bind:checked={alerts} />
      </div>

      <div class="flex items-center justify-between gap-4 px-4 py-3.5">
        <div>
          <label for="setting-openrouter-key" class="text-[14px] font-medium text-[#FAFAFA]">
            OpenRouter key
          </label>
          <div class="mt-0.5 text-[12px] text-[#A1A1AA]">
            {maskedKey ? `Saved (${maskedKey})` : "Optional. Used for AI replies when needed."}
          </div>
        </div>
        <input
          id="setting-openrouter-key"
          type="password"
          bind:value={keyInput}
          placeholder="Paste your API key"
          class="h-9 w-[240px] rounded-full border border-[#27272A] bg-[#141417] px-4 text-[13px] text-[#FAFAFA] placeholder:text-[#71717A] focus:border-[#3F3F46] focus:outline-none"
        />
      </div>

      <div class="flex flex-wrap items-center justify-between gap-4 px-4 py-3.5">
        <div>
          <div class="flex items-center gap-2 text-[14px] font-medium text-[#FAFAFA]">
            <span>Crash reports</span>
            <span class="rounded-full border border-[#27272A] bg-[#18181B] px-2 py-0.5 text-[11px] font-medium text-[#A1A1AA]">
              {reports.length}
            </span>
          </div>
          <div class="mt-0.5 text-[12px] text-[#A1A1AA]">
            {reports.length === 0
              ? "No crashes recorded. Reports stay local on this device."
              : `Latest report: ${reportTime(reports[0].created_at)}`}
          </div>
          {#if diagnosticsMessage}
            <div class="mt-1 text-[11px] text-[#10B981]">{diagnosticsMessage}</div>
          {/if}
        </div>
        <div class="flex items-center gap-2">
          <Button
            variant="outline"
            class="h-8 rounded-full border-[#27272A] bg-[#1C1C20] px-3.5 text-[12px] font-medium text-[#FAFAFA] hover:bg-[#27272A]"
            disabled={reports.length === 0}
            onclick={() => void copyLatestReport()}
          >
            Copy latest
          </Button>
          <Button
            variant="outline"
            class="h-8 rounded-full border-[#27272A] bg-[#1C1C20] px-3.5 text-[12px] font-medium text-[#FAFAFA] hover:bg-[#27272A]"
            disabled={reports.length === 0}
            onclick={() => void clearReports()}
          >
            Clear
          </Button>
        </div>
      </div>
    </div>
  </div>

  <div class="mt-5 flex items-center justify-between gap-3">
    <div>
      {#if saved}
        <span class="text-[12px] font-medium text-[#10B981]">Settings saved</span>
      {/if}
    </div>
    <div class="flex items-center gap-2">
      <Button
        variant="outline"
        class="h-9 rounded-full border-[#27272A] bg-[#1C1C20] px-4 text-[12px] font-medium text-[#FAFAFA] hover:bg-[#27272A]"
        onclick={reset}
      >
        Reset to defaults
      </Button>
      <Button
        class="h-9 rounded-full bg-[#FAFAFA] px-5 text-[12px] font-semibold text-[#09090B] hover:bg-white"
        disabled={busy}
        onclick={() => void apply()}
      >
        {busy ? "Applying…" : "Apply Changes"}
      </Button>
    </div>
  </div>
{/if}
