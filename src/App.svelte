<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import NotchShell from "./components/NotchShell.svelte";
  import ExpandedHeader, { type ActiveTool } from "./components/ExpandedHeader.svelte";
  import NotesPanel from "./components/NotesPanel.svelte";
  import RemindersPanel, { type ReminderItem } from "./components/RemindersPanel.svelte";
  import TaskBanner from "./components/TaskBanner.svelte";
  import MediaPlayerCard, { type MediaSnapshot } from "./components/MediaPlayerCard.svelte";
  import MediaCompact from "./components/MediaCompact.svelte";
  import VolumePeek from "./components/VolumePeek.svelte";
  import QuickPeek from "./components/QuickPeek.svelte";
  import AiUsagePanel, { type AiToolQuota } from "./components/AiUsagePanel.svelte";
  import VoiceStage from "./components/VoiceStage.svelte";
  import SettingsPanel, { type AppSettingsView } from "./components/SettingsPanel.svelte";
  import StatusFooter, {
    type BatterySnapshot,
    type BluetoothDevice,
    type VolumeSnapshot,
  } from "./components/StatusFooter.svelte";
  import type { IconName } from "./components/Icon.svelte";
  import type { NotchState } from "./core/types";
  import { safeInvoke, safeListen } from "./core/tauri";

  interface OsSnapshot {
    media: MediaSnapshot;
    volume: VolumeSnapshot;
    battery: BatterySnapshot;
    bluetooth: BluetoothDevice[];
    caps_lock: boolean;
  }

  type OsPeekPayload =
    | { kind: "volume"; percent: number; muted: boolean }
    | { kind: "caps_lock"; enabled: boolean }
    | { kind: "battery"; percent: number; charging: boolean }
    | { kind: "bluetooth"; name: string; battery_percent: number | null };

  let notchState = $state<NotchState>("idle");
  let activeTool = $state<ActiveTool>("home");
  let autoListenNonce = $state(0);
  let inputFocused = $state(false);
  let sliderDragging = $state(false);
  let reminders = $state<ReminderItem[]>([]);
  let dueBanner = $state<ReminderItem | null>(null);
  let aiTools = $state<AiToolQuota[]>([]);
  let theme = $state<"classic" | "instrument">("classic");
  let aiQuotaAlerts = $state(true);
  let miniMode = $state(false);
  let miniLookX = $state(0);
  let miniLookY = $state(0);
  const alertedQuotaIds = new Set<string>();

  function applyTheme(next: "classic" | "instrument") {
    theme = next;
    if (typeof document !== "undefined") {
      document.documentElement.dataset.theme = next;
    }
  }

  let os = $state<OsSnapshot>({
    media: {
      has_media: false,
      playing: false,
      title: "",
      artist: "",
      source_app: "",
      art_url: "",
      position_secs: 0,
      duration_secs: 0,
      shuffle: false,
      repeat: false,
    },
    volume: { percent: 64, muted: false },
    battery: { present: true, percent: 84, charging: false },
    bluetooth: [],
    caps_lock: false,
  });

  const DEFAULT_WASH = "linear-gradient(135deg, #2a144d 0%, #0b2b3c 100%)";
  let mediaWash = $state<string>(DEFAULT_WASH);
  let lastWashKey = "";

  function fallbackWashFromTitle(seed: string): string {
    if (!seed) return DEFAULT_WASH;
    let h = 2166136261;
    for (let i = 0; i < seed.length; i++) {
      h ^= seed.charCodeAt(i);
      h = Math.imul(h, 16777619);
    }
    const h1 = Math.abs(h) % 360;
    const h2 = (h1 + 65) % 360;
    return `linear-gradient(135deg, hsl(${h1} 58% 18%) 0%, hsl(${h2} 62% 14%) 100%)`;
  }

  function updateMediaWash(artUrl: string, title: string) {
    const key = `${artUrl}|${title}`;
    if (key === lastWashKey) return;
    lastWashKey = key;

    const fallback = fallbackWashFromTitle(title);
    if (!artUrl || typeof document === "undefined") {
      mediaWash = fallback;
      return;
    }

    const img = new Image();
    img.crossOrigin = "anonymous";
    img.onload = () => {
      try {
        const canvas = document.createElement("canvas");
        canvas.width = 8;
        canvas.height = 8;
        const ctx = canvas.getContext("2d");
        if (!ctx) {
          mediaWash = fallback;
          return;
        }
        ctx.drawImage(img, 0, 0, 8, 8);
        const data = ctx.getImageData(0, 0, 8, 8).data;

        const pickVibrant = (yStart: number, yEnd: number): [number, number, number] | null => {
          let best: [number, number, number] | null = null;
          let bestScore = -1;
          for (let y = yStart; y < yEnd; y++) {
            for (let x = 1; x < 7; x++) {
              const i = (y * 8 + x) * 4;
              const r = data[i];
              const g = data[i + 1];
              const b = data[i + 2];
              const max = Math.max(r, g, b);
              const min = Math.min(r, g, b);
              if (max < 30) continue; // skip black letterbox bars
              const sat = max - min;
              const score = sat * 2 + max * 0.4;
              if (score > bestScore) {
                bestScore = score;
                best = [r, g, b];
              }
            }
          }
          return best;
        };

        const toneWash = (rgb: [number, number, number]): [number, number, number] => {
          const max = Math.max(rgb[0], rgb[1], rgb[2], 1);
          // Target rich ambience peak channel around 78 (matching FigCraft #2A144D / #0B2B3C)
          const targetPeak = Math.min(96, Math.max(58, max * 0.48));
          const scale = targetPeak / max;
          return [
            Math.round(rgb[0] * scale),
            Math.round(rgb[1] * scale),
            Math.round(rgb[2] * scale),
          ];
        };

        const top = pickVibrant(1, 4);
        const bot = pickVibrant(4, 7);
        if (!top && !bot) {
          mediaWash = fallback;
          return;
        }
        const c1 = toneWash(top ?? bot!);
        const c2 = toneWash(bot ?? top!);
        mediaWash = `linear-gradient(135deg, rgb(${c1[0]}, ${c1[1]}, ${c1[2]}) 0%, rgb(${c2[0]}, ${c2[1]}, ${c2[2]}) 100%)`;
      } catch {
        mediaWash = fallback;
      }
    };
    img.onerror = () => {
      mediaWash = fallback;
    };
    img.src = artUrl;
  }

  $effect(() => {
    if (os.media.has_media) {
      updateMediaWash(os.media.art_url ?? "", os.media.title);
    }
  });

  let activeWash = $derived(
    os.media.has_media && notchState === "expanded" && activeTool === "media"
      ? mediaWash
      : ""
  );

  let peekData = $state<{
    icon: IconName;
    label: string;
    value: string;
    accent: string;
  } | null>(null);

  let clock = $state("19:06");
  let dateLabel = $state("Fri 11 Dec");

  let transientTimer: ReturnType<typeof setTimeout> | null = null;
  let collapseTimer: ReturnType<typeof setTimeout> | null = null;
  let isCollapsing = $state(false);
  let unlistenDue: (() => void) | null = null;
  let unlistenOs: (() => void) | null = null;
  let unlistenPeek: (() => void) | null = null;
  let unlistenAi: (() => void) | null = null;
  let unlistenCursor: (() => void) | null = null;

  function handleShellStateChange(next: NotchState) {
    if (next === "expanded") {
      if (collapseTimer) {
        clearTimeout(collapseTimer);
        collapseTimer = null;
      }
      isCollapsing = false;
      if (notchState === "media") {
        activeTool = "media";
      }
      notchState = "expanded";
      return;
    }
    const target = next === "idle" ? restingState() : next;
    if (notchState === "expanded" && target !== "expanded") {
      if (collapseTimer) clearTimeout(collapseTimer);
      isCollapsing = true;
      collapseTimer = setTimeout(() => {
        collapseTimer = null;
        isCollapsing = false;
        notchState = target;
      }, 90);
      return;
    }
    notchState = target;
  }

  function restingState(): NotchState {
    if (miniMode) return "mini";
    return os.media.has_media && os.media.playing ? "media" : "idle";
  }

  function updateClock() {
    const now = new Date();
    clock = now.toLocaleTimeString([], {
      hour: "2-digit",
      minute: "2-digit",
      hour12: false,
    });
    dateLabel = now.toLocaleDateString("en-GB", {
      weekday: "short",
      day: "2-digit",
      month: "short",
    });
  }

  function scheduleTransientReset(ms: number) {
    if (transientTimer) clearTimeout(transientTimer);
    transientTimer = setTimeout(() => {
      if (notchState === "volume" || notchState === "peek" || notchState === "task") {
        dueBanner = null;
        peekData = null;
        notchState = restingState();
      }
    }, ms);
  }

  function showTaskBanner(item: ReminderItem) {
    dueBanner = item;
    notchState = "task";
    scheduleTransientReset(5000);
  }

  function handleOsPeek(ev: OsPeekPayload) {
    if (notchState === "expanded") return;
    if (ev.kind === "volume") {
      os.volume = { percent: ev.percent, muted: ev.muted };
      notchState = "volume";
      scheduleTransientReset(1600);
    } else if (ev.kind === "caps_lock") {
      peekData = {
        icon: "capslock",
        label: ev.enabled ? "Caps Lock on" : "Caps Lock off",
        value: ev.enabled ? "ABC" : "abc",
        accent: ev.enabled ? "var(--status-amber)" : "var(--ink-dim)",
      };
      notchState = "peek";
      scheduleTransientReset(3000);
    } else if (ev.kind === "battery") {
      peekData = {
        icon: "battery-bolt",
        label: ev.charging ? "Battery Charging" : "Battery Low",
        value: `${ev.percent}%`,
        accent: ev.charging ? "var(--status-green)" : "var(--status-red)",
      };
      notchState = "peek";
      scheduleTransientReset(3000);
    } else if (ev.kind === "bluetooth") {
      peekData = {
        icon: "bluetooth",
        label: ev.name,
        value: ev.battery_percent !== null ? `${ev.battery_percent}%` : "Connected",
        accent: "var(--accent)",
      };
      notchState = "peek";
      scheduleTransientReset(3000);
    }
  }

  async function handleMediaAction(action: string, positionSecs?: number) {
    try {
      const next = await safeInvoke<OsSnapshot>("media_action", {
        action,
        positionSecs: positionSecs ?? null,
      });
      if (next) os = next;
    } catch {
      // Ignore
    }
  }

  async function handleVolumeChange(percent: number) {
    os.volume = { percent, muted: percent === 0 };
    try {
      const next = await safeInvoke<OsSnapshot>("set_volume", { percent });
      if (next) os = next;
    } catch {
      // Ignore
    }
  }

  async function handleToggleMute() {
    os.volume = { ...os.volume, muted: !os.volume.muted };
    try {
      const next = await safeInvoke<OsSnapshot>("toggle_mute");
      if (next) os = next;
    } catch {
      // Ignore
    }
  }

  async function handleBannerOk() {
    if (dueBanner) {
      const id = dueBanner.id;
      try {
        await safeInvoke("dismiss_reminder", { id });
      } catch {
        // Ignore
      }
      reminders = reminders.filter((r) => r.id !== id);
    }
    dueBanner = null;
    notchState = restingState();
  }

  async function handleBannerSnooze() {
    if (dueBanner) {
      try {
        await safeInvoke("snooze_reminder", { id: dueBanner.id });
      } catch {
        // Ignore
      }
    }
    dueBanner = null;
    notchState = restingState();
  }

  updateClock();
  const clockInterval = setInterval(updateClock, 15_000);

  onMount(async () => {
    try {
      const snap = await safeInvoke<OsSnapshot>("get_os_snapshot");
      if (snap) {
        os = snap;
        if (snap.media.has_media && snap.media.playing) {
          notchState = "media";
        }
      }
      const usage = await safeInvoke<AiToolQuota[]>("get_ai_usage");
      if (usage) aiTools = usage;
      const cfg = await safeInvoke<AppSettingsView>("get_settings");
      if (cfg) {
        applyTheme(cfg.theme);
        aiQuotaAlerts = cfg.ai_quota_alerts;
      }
    } catch {
      // Ignore
    }
    unlistenDue = await safeListen<ReminderItem>("reminder-due", showTaskBanner);
    unlistenAi = await safeListen<AiToolQuota[]>("ai-usage-updated", (list) => {
      aiTools = list;
      if (!aiQuotaAlerts) return;
      for (const tool of list) {
        if (tool.used_percent >= 85 && !alertedQuotaIds.has(tool.id)) {
          alertedQuotaIds.add(tool.id);
          if (notchState !== "expanded") {
            peekData = {
              icon: "sparkles-ai",
              label: `${tool.name} Quota`,
              value: `${tool.used_percent}%`,
              accent: "var(--status-amber)",
            };
            notchState = "peek";
            scheduleTransientReset(3000);
          }
          break;
        } else if (tool.used_percent < 80) {
          alertedQuotaIds.delete(tool.id);
        }
      }
    });
    unlistenOs = await safeListen<OsSnapshot>("os-snapshot", (snap) => {
      os = snap;
      if (notchState === "idle" && snap.media.has_media && snap.media.playing && !miniMode) {
        notchState = "media";
      } else if (notchState === "media" && (!snap.media.has_media || !snap.media.playing)) {
        notchState = restingState();
      }
    });
    unlistenPeek = await safeListen<OsPeekPayload>("os-peek", handleOsPeek);
    unlistenCursor = await safeListen<{ x: number; y: number }>("cursor-look", (pt) => {
      miniLookX = pt.x;
      miniLookY = pt.y;
    });
  });

  onDestroy(() => {
    clearInterval(clockInterval);
    if (transientTimer) clearTimeout(transientTimer);
    if (collapseTimer) clearTimeout(collapseTimer);
    unlistenDue?.();
    unlistenOs?.();
    unlistenPeek?.();
    unlistenAi?.();
    unlistenCursor?.();
  });
</script>

<main>
  <NotchShell
    {notchState}
    pauseCollapse={inputFocused || sliderDragging}
    backgroundStyle={activeWash}
    onStateChange={handleShellStateChange}
  >
    {#if notchState === "idle"}
      <div class="idle-pill">
        <span class="clock tnum">{clock}</span>
        {#if reminders.length > 0}
          <span class="next-rem tnum">{reminders[0].formatted_due}</span>
        {:else}
          <svg class="mini-bot" width="26" height="20" viewBox="0 0 26 20" aria-label="AI Ready">
            <rect x="0" y="7" width="3" height="6" rx="1.5" fill="#8b9d9f" />
            <rect x="23" y="7" width="3" height="6" rx="1.5" fill="#8b9d9f" />
            <rect x="5" y="2" width="18" height="16" rx="6" fill="#4b585a" />
            <rect
              x="3"
              y="2.5"
              width="18"
              height="16"
              rx="6"
              fill="#8b9d9f"
              stroke="#a6b8ba"
              stroke-width="0.8"
            />
            <rect x="5" y="4.5" width="14" height="12" rx="4.5" fill="#181a1d" />
            <g
              class="mini-eyes"
              style:transform={`translate(${(miniLookX * 1.6).toFixed(2)}px, ${(miniLookY * 1.1).toFixed(2)}px)`}
            >
              <rect class="mini-eye" x="8" y="8" width="2.5" height="5" rx="1.25" fill="#ffffff" />
              <rect class="mini-eye" x="13.5" y="8" width="2.5" height="5" rx="1.25" fill="#ffffff" />
            </g>
          </svg>
        {/if}
      </div>
    {:else if notchState === "media"}
      <MediaCompact playing={os.media.playing} artUrl={os.media.art_url} />
    {:else if notchState === "volume"}
      <VolumePeek percent={os.volume.percent} muted={os.volume.muted} />
    {:else if notchState === "peek" && peekData}
      <QuickPeek
        icon={peekData.icon}
        label={peekData.label}
        value={peekData.value}
        accentColor={peekData.accent}
      />
    {:else if notchState === "task" && dueBanner}
      <TaskBanner
        title={dueBanner.title}
        subtitle={`Reminder · ${dueBanner.formatted_due}`}
        onPrimary={handleBannerOk}
        onSecondary={handleBannerSnooze}
      />
    {:else if notchState === "expanded"}
      <div class="expanded-shell" class:collapsing={isCollapsing}>
        <div class="shell-chrome">
          <ExpandedHeader
            {clock}
            {dateLabel}
            {activeTool}
            onSelectTool={(t) => {
              activeTool = t;
              inputFocused = false;
              sliderDragging = false;
            }}
          />
        </div>

        <div class="main-stage">
          {#key activeTool}
            <div class="stage-panel">
              {#if activeTool === "notes"}
                <NotesPanel
                  onFocusChange={(f) => (inputFocused = f)}
                  onAskAgent={() => {
                    inputFocused = false;
                    activeTool = "home";
                    autoListenNonce += 1;
                  }}
                />
              {:else if activeTool === "reminders"}
                <RemindersPanel
                  {reminders}
                  onRemindersChange={(list) => (reminders = list)}
                  onAskAgent={() => {
                    inputFocused = false;
                    activeTool = "home";
                    autoListenNonce += 1;
                  }}
                />
              {:else if activeTool === "ai"}
                <AiUsagePanel tools={aiTools} />
              {:else if activeTool === "settings"}
                <SettingsPanel
                  {theme}
                  {aiQuotaAlerts}
                  {miniMode}
                  onThemeChange={applyTheme}
                  onAlertsChange={(enabled) => (aiQuotaAlerts = enabled)}
                  onToggleMini={() => {
                    miniMode = !miniMode;
                  }}
                  onFocusChange={(f) => (inputFocused = f)}
                />
              {:else if activeTool === "media"}
                <MediaPlayerCard
                  media={os.media}
                  onAction={handleMediaAction}
                  onDraggingChange={(d) => (sliderDragging = d)}
                />
              {:else}
                <VoiceStage
                  active={notchState === "expanded" && activeTool === "home"}
                  {autoListenNonce}
                  onAutoListenConsumed={() => (autoListenNonce = 0)}
                  onDataMutated={async () => {
                    const list = await safeInvoke<ReminderItem[]>("list_reminders");
                    if (list) reminders = list;
                  }}
                />
              {/if}
            </div>
          {/key}
        </div>

        <div class="shell-chrome">
          <StatusFooter
            battery={os.battery}
            bluetooth={os.bluetooth}
            volume={os.volume}
            onVolumeChange={handleVolumeChange}
            onToggleMute={handleToggleMute}
            onDraggingChange={(d) => (sliderDragging = d)}
          />
        </div>
      </div>
    {/if}
  </NotchShell>
</main>

<style>
  main {
    width: 100%;
    display: flex;
    justify-content: center;
    align-items: flex-start;
  }

  .idle-pill {
    width: 100%;
    height: 100%;
    padding: 0 14px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 11px;
    font-weight: 600;
    animation: pill-fade-in 140ms ease-out both;
  }

  .clock {
    color: var(--ink-dim);
  }

  .next-rem {
    color: var(--status-amber);
  }

  .mini-bot {
    display: block;
    flex-shrink: 0;
  }

  .mini-eyes {
    transition: transform 110ms ease-out;
  }

  .mini-eye {
    transform-origin: center 10.5px;
    animation: mini-blink 4.6s ease-in-out infinite;
  }

  @keyframes mini-blink {
    0%,
    94%,
    100% {
      transform: scaleY(1);
    }
    97% {
      transform: scaleY(0.15);
    }
  }

  .expanded-shell {
    width: 100%;
    height: 100%;
    padding: 14px 20px 18px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    transition:
      opacity 90ms ease-out,
      transform 90ms ease-out;
  }

  .expanded-shell.collapsing {
    opacity: 0;
    transform: translate3d(0, 4px, 0);
  }

  .shell-chrome {
    animation: content-rise 160ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }

  .main-stage {
    height: 140px;
    display: flex;
    align-items: center;
    animation: content-rise 160ms cubic-bezier(0.22, 1, 0.36, 1) 50ms both;
  }

  .stage-panel {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    animation: stage-crossfade 130ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }

  @keyframes pill-fade-in {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }

  @keyframes content-rise {
    from {
      opacity: 0;
      transform: translate3d(0, 6px, 0);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0);
    }
  }

  @keyframes stage-crossfade {
    from {
      opacity: 0;
      transform: translate3d(0, 4px, 0);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0);
    }
  }
</style>
