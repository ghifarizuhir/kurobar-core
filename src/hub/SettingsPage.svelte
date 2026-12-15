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

<div class="hub-page-head">
  <h1 class="hub-page-title">Settings</h1>
  <p class="hub-page-desc">These settings apply to the notch and the Hub.</p>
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
        <div class="hub-setting-hint">Choose how the notch looks.</div>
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
        <div class="hub-setting-hint">Open KuroBar automatically when you sign in.</div>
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
        <div class="hub-setting-hint">Not available in this version.</div>
      </div>
      <button type="button" class="hub-toggle" aria-label="Minimize when idle" disabled></button>
    </div>
  </section>

  <section class="hub-section">
    <div class="hub-section-head">AI</div>
    <div class="hub-setting-row">
      <div>
        <div class="hub-setting-label">Routing mode</div>
        <div class="hub-setting-hint">Uses local rules first and the AI model only when needed.</div>
      </div>
      <span class="hub-badge success">Local</span>
    </div>
    <div class="hub-setting-row">
      <div>
        <div class="hub-setting-label">Quota alerts</div>
        <div class="hub-setting-hint">Show a warning when an AI usage limit is almost reached.</div>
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
          {maskedKey ? `Saved (${maskedKey})` : "Optional. Used for AI replies when needed."}
        </div>
      </div>
      <div class="hub-key-row">
        <input
          class="hub-input"
          style="height:32px"
          type="password"
          bind:value={keyInput}
          placeholder="Paste your API key"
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
            : `${reports.length} report${reports.length === 1 ? "" : "s"} on this device · latest ${reportTime(reports[0].created_at)}`}
        </div>
      </div>
      <span class="hub-badge" class:amber={reports.length > 0}>{reports.length}</span>
    </div>
    <div class="hub-setting-row">
      <div>
        <div class="hub-setting-label">Privacy</div>
        <div class="hub-setting-hint">
          Reports include error details, app version, and platform. Nothing is
          uploaded. Review a report before sharing it.
        </div>
      </div>
      <div class="hub-head-actions">
        <button
          type="button"
          class="hub-btn"
          disabled={reports.length === 0}
          onclick={() => void copyLatestReport()}
        >
          Copy latest report
        </button>
        <button
          type="button"
          class="hub-btn"
          disabled={reports.length === 0}
          onclick={() => void clearReports()}
        >
          Clear reports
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
