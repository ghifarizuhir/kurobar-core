<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { safeInvoke, setFocusGuard } from "../core/tauri";

  export interface AppSettingsView {
    theme: "classic" | "instrument";
    autostart: boolean;
    ai_quota_alerts: boolean;
    has_openrouter_key: boolean;
    openrouter_key_masked: string | null;
  }

  interface Props {
    theme: "classic" | "instrument";
    aiQuotaAlerts: boolean;
    miniMode: boolean;
    onThemeChange: (theme: "classic" | "instrument") => void;
    onAlertsChange: (enabled: boolean) => void;
    onToggleMini: () => void;
    onFocusChange: (focused: boolean) => void;
  }

  let {
    theme,
    aiQuotaAlerts,
    miniMode,
    onThemeChange,
    onAlertsChange,
    onToggleMini,
    onFocusChange,
  }: Props = $props();

  let apiKeyInput = $state("");
  let autostart = $state(false);
  let maskedKey = $state<string | null>(null);
  let savedBanner = $state(false);

  onMount(async () => {
    try {
      const cfg = await safeInvoke<AppSettingsView>("get_settings");
      if (cfg) {
        autostart = cfg.autostart;
        maskedKey = cfg.openrouter_key_masked;
        onThemeChange(cfg.theme);
        onAlertsChange(cfg.ai_quota_alerts);
      }
    } catch {
      // Ignore outside Tauri
    }
  });

  async function save(
    nextTheme: "classic" | "instrument" = theme,
    nextAlerts: boolean = aiQuotaAlerts
  ) {
    onThemeChange(nextTheme);
    onAlertsChange(nextAlerts);
    try {
      const updated = await safeInvoke<AppSettingsView>("save_settings", {
        theme: nextTheme,
        autostart,
        aiQuotaAlerts: nextAlerts,
        openrouterApiKey: apiKeyInput.trim() ? apiKeyInput.trim() : null,
      });
      if (updated) {
        maskedKey = updated.openrouter_key_masked;
      }
      apiKeyInput = "";
      savedBanner = true;
      setTimeout(() => (savedBanner = false), 1500);
    } catch {
      // Ignore
    }
  }

  onDestroy(() => {
    onFocusChange(false);
    void setFocusGuard(false);
  });
</script>

<section class="settings-panel">
  <div class="head-row">
    <span class="caption">SETTINGS</span>
    <div class="head-actions">
      {#if savedBanner}
        <span class="saved-tag">Saved</span>
      {/if}
      <button
        type="button"
        class="mini-btn"
        class:lit={aiQuotaAlerts}
        onclick={() => void save(theme, !aiQuotaAlerts)}
      >
        Alerts: {aiQuotaAlerts ? "On" : "Off"}
      </button>
      <button
        type="button"
        class="mini-btn"
        class:lit={autostart}
        onclick={() => {
          autostart = !autostart;
          void save(theme, aiQuotaAlerts);
        }}
      >
        Autostart: {autostart ? "On" : "Off"}
      </button>
      <button type="button" class="mini-btn" class:lit={miniMode} onclick={onToggleMini}>
        Mini: {miniMode ? "On" : "Off"}
      </button>
    </div>
  </div>

  <div class="setting-row">
    <span class="label">Theme</span>
    <div class="seg">
      <button
        type="button"
        class:active={theme === "classic"}
        onclick={() => save("classic")}
      >
        Classic
      </button>
      <button
        type="button"
        class:active={theme === "instrument"}
        onclick={() => save("instrument")}
      >
        Instrument
      </button>
    </div>
  </div>

  <form
    class="setting-row"
    onsubmit={(e) => {
      e.preventDefault();
      void save();
    }}
  >
    <span class="label">OpenRouter Key</span>
    <div class="key-wrap">
      <input
        type="password"
        class="key-input"
        bind:value={apiKeyInput}
        onfocus={() => {
          onFocusChange(true);
          void setFocusGuard(true);
        }}
        onblur={() => {
          onFocusChange(false);
          void setFocusGuard(false);
        }}
        placeholder={maskedKey ? `Configured (${maskedKey})` : "sk-or-v1-..."}
      />
      <button type="submit" class="save-pill">Save</button>
    </div>
  </form>
</section>

<style>
  .settings-panel {
    width: 100%;
    height: 140px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 10px;
  }

  .head-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .caption {
    font-size: 11px;
    font-weight: 600;
    color: var(--ink-dim);
    letter-spacing: 0.03em;
  }

  .head-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .saved-tag {
    font-size: 11px;
    font-weight: 600;
    color: var(--status-green);
  }

  .mini-btn {
    border: 0;
    height: 22px;
    padding: 0 10px;
    border-radius: var(--r-pill);
    background: var(--surface-card-strong);
    color: var(--ink-dim);
    font-family: var(--font-sans);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
  }

  .mini-btn:hover {
    color: var(--ink-primary);
  }

  .mini-btn.lit {
    background: var(--status-green);
    color: #000000;
  }

  .setting-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    background: var(--surface-card);
    border-radius: var(--r-row);
    padding: 7px 12px;
  }

  .label {
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-primary);
    flex-shrink: 0;
  }

  .seg {
    display: flex;
    gap: 4px;
  }

  .seg button {
    border: 0;
    height: 24px;
    padding: 0 10px;
    border-radius: var(--r-pill);
    background: transparent;
    color: var(--ink-dim);
    font-family: var(--font-sans);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
  }

  .seg button.active {
    background: var(--surface-selected);
    color: var(--ink-primary);
  }

  .key-wrap {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 6px;
    max-width: 280px;
  }

  .key-input {
    flex: 1;
    min-width: 0;
    height: 26px;
    background: rgba(0, 0, 0, 0.35);
    border: 1px solid var(--border-input-rest);
    border-radius: 8px;
    padding: 0 8px;
    color: var(--ink-primary);
    font-family: var(--font-mono);
    font-size: 11px;
    outline: none;
    user-select: text;
  }

  .key-input:focus {
    border-color: var(--accent);
  }

  .save-pill {
    border: 0;
    height: 26px;
    padding: 0 12px;
    border-radius: var(--r-pill);
    background: var(--accent);
    color: var(--on-accent);
    font-family: var(--font-sans);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
    flex-shrink: 0;
  }
</style>
