<script lang="ts">
  import { onMount } from "svelte";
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
      ? "Latest report copied"
      : "Clipboard is unavailable";
  }

  async function clearReports() {
    try {
      await clearCrashReports();
      reports = [];
      diagnosticsMessage = "Crash reports cleared";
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

<div class="hub-page-head">
  <h1 class="hub-page-title">Settings</h1>
  <p class="hub-page-desc">Preferences apply to the overlay and the Hub.</p>
</div>

{#if error}
  <p class="hub-error">{error}</p>
{/if}

{#if loading}
  <div class="hub-empty">Loading settings…</div>
{:else}
  <section class="hub-section">
    <div class="hub-section-head">APPEARANCE</div>
    <div class="hub-setting-row">
      <div>
        <div class="hub-setting-label">Theme</div>
        <div class="hub-setting-hint">How the notch surface is rendered.</div>
      </div>
      <div class="hub-seg">
        <button type="button" class:active={theme === "classic"} onclick={() => (theme = "classic")}>
          Classic
        </button>
        <button
          type="button"
          class:active={theme === "instrument"}
          onclick={() => (theme = "instrument")}
        >
          Instrument
        </button>
      </div>
    </div>
  </section>

  <section class="hub-section">
    <div class="hub-section-head">BEHAVIOR</div>
    <div class="hub-setting-row">
      <div>
        <div class="hub-setting-label">Start at sign-in</div>
        <div class="hub-setting-hint">Launch KuroBar with the desktop session.</div>
      </div>
      <button
        type="button"
        class="hub-toggle"
        class:on={autostart}
        aria-label="Start at sign-in"
        aria-pressed={autostart}
        onclick={() => (autostart = !autostart)}
      ></button>
    </div>
    <div class="hub-setting-row">
      <div>
        <div class="hub-setting-label">Minimize when idle</div>
        <div class="hub-setting-hint">Not wired yet — needs a backend command.</div>
      </div>
      <button type="button" class="hub-toggle" aria-label="Minimize when idle" disabled></button>
    </div>
  </section>

  <section class="hub-section">
    <div class="hub-section-head">AI</div>
    <div class="hub-setting-row">
      <div>
        <div class="hub-setting-label">Routing mode</div>
        <div class="hub-setting-hint">Deterministic local routing first, LLM only for ambiguity.</div>
      </div>
      <span class="hub-badge success">Local</span>
    </div>
    <div class="hub-setting-row">
      <div>
        <div class="hub-setting-label">Quota alerts</div>
        <div class="hub-setting-hint">Warn before an AI quota runs out.</div>
      </div>
      <button
        type="button"
        class="hub-toggle"
        class:on={alerts}
        aria-label="Quota alerts"
        aria-pressed={alerts}
        onclick={() => (alerts = !alerts)}
      ></button>
    </div>
    <div class="hub-setting-row">
      <div>
        <div class="hub-setting-label">OpenRouter key</div>
        <div class="hub-setting-hint">
          {maskedKey ? `Configured (${maskedKey})` : "Optional — used for LLM fallback."}
        </div>
      </div>
      <div class="hub-key-row">
        <input
          class="hub-input"
          style="height:32px"
          type="password"
          bind:value={keyInput}
          placeholder="sk-or-v1-…"
          aria-label="OpenRouter API key"
        />
      </div>
    </div>
  </section>

  <section class="hub-section">
    <div class="hub-section-head">DIAGNOSTICS</div>
    <div class="hub-setting-row">
      <div>
        <div class="hub-setting-label">Crash reports</div>
        <div class="hub-setting-hint">
          {reports.length === 0
            ? "No crashes recorded. Reports stay on this device."
            : `${reports.length} local report${reports.length === 1 ? "" : "s"} · latest ${reportTime(reports[0].created_at)}`}
        </div>
      </div>
      <span class="hub-badge" class:amber={reports.length > 0}>{reports.length}</span>
    </div>
    <div class="hub-setting-row">
      <div>
        <div class="hub-setting-label">Privacy</div>
        <div class="hub-setting-hint">
          Reports contain a panic message or stack, app version, and platform.
          Nothing is uploaded; review a report before sharing it.
        </div>
      </div>
      <div class="hub-head-actions">
        <button
          type="button"
          class="hub-btn"
          disabled={reports.length === 0}
          onclick={() => void copyLatestReport()}
        >
          Copy latest
        </button>
        <button
          type="button"
          class="hub-btn"
          disabled={reports.length === 0}
          onclick={() => void clearReports()}
        >
          Clear
        </button>
      </div>
    </div>
    {#if diagnosticsMessage}<p class="hub-saved">{diagnosticsMessage}</p>{/if}
  </section>

  <div class="hub-footer">
    <div>
      {#if saved}<span class="hub-saved">Saved</span>{/if}
    </div>
    <div class="hub-head-actions">
      <button type="button" class="hub-btn" onclick={reset}>Reset to defaults</button>
      <button type="button" class="hub-btn-primary" disabled={busy} onclick={() => void apply()}>
        {busy ? "Applying…" : "Apply"}
      </button>
    </div>
  </div>
{/if}
