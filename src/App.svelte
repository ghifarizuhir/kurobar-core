<script lang="ts">
  import { onDestroy, onMount, tick } from "svelte";
  import {
    CapturePreview,
    DropTarget,
    ExpandedShell,
    IdlePill,
    MediaCompact,
    MediaPlayerCard,
    NotchShell,
    QuickPeek,
    ShelfPanel,
    TaskBanner,
    VoiceStage,
    VolumePeek,
    WidgetsPanel,
    PENDING_GLANCE_TTL_MS,
    canAcceptDrop,
    canShowShortcutNotice,
    canStartCapture,
    glanceActionForState,
    isUtilityState,
    safeInvoke,
    safeListen,
    setKeyboardMode,
    shouldClearGlanceForState,
    shouldQueueDue,
    type ActiveTool,
    type AiToolQuota,
    type AppSettingsView,
    type BatterySnapshot,
    type BluetoothDevice,
    type CaptureReadyPayload,
    type DropValidation,
    type IconName,
    type MediaSnapshot,
    type NotchState,
    type PomodoroAction,
    type PomodoroWidgetData,
    type ReminderItem,
    type ShelfItemView,
    type ShelfRow,
    type ShelfStatsView,
    type VolumeSnapshot,
    type WidgetCard,
    type WidgetGlance,
    type WidgetId,
    type WidgetSnapshot,
    type WidgetsConfigView
  } from "kurobar-ui";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { openHub } from "./hub/api";
  import type { HubPage } from "./hub/types";

  interface OsSnapshot {
    media: MediaSnapshot;
    volume: VolumeSnapshot;
    battery: BatterySnapshot;
    bluetooth: BluetoothDevice[];
    caps_lock: boolean;
    fullscreen_active?: boolean;
    maximized_active?: boolean;
  }

  type AppSettingsPayload = AppSettingsView & {
    minimize_fullscreen?: boolean;
  };

  type OsPeekPayload =
    | { kind: "volume"; percent: number; muted: boolean }
    | { kind: "caps_lock"; enabled: boolean }
    | { kind: "battery"; percent: number; charging: boolean }
    | { kind: "bluetooth"; name: string; battery_percent: number | null };

  let notchState = $state<NotchState>("idle");
  let activeTool = $state<ActiveTool>("home");
  let autoListenNonce = $state(0);
  let inputFocused = $state(false);
  let keyboardMode = $state(false);
  let hotkeyOpening = false;
  let hotkeyOpeningTimer: ReturnType<typeof setTimeout> | null = null;
  let blurTimer: ReturnType<typeof setTimeout> | null = null;
  let sliderDragging = $state(false);
  let reminders = $state<ReminderItem[]>([]);
  let dueBanner = $state<ReminderItem | null>(null);
  let dueQueue = $state<ReminderItem[]>([]);
  let undoItem = $state<ReminderItem | null>(null);
  let bannerError = $state("");
  let aiTools = $state<AiToolQuota[]>([]);
  let widgetsConfig = $state<WidgetsConfigView | null>(null);
  let widgetSnapshots = $state<WidgetSnapshot[]>([]);
  let pendingGlance = $state<{ glance: WidgetGlance; expiresAt: number } | null>(null);
  let activeGlanceKey = $state<string | null>(null);
  let theme = $state<"classic" | "instrument">("classic");
  let aiQuotaAlerts = $state(true);
  let hasOpenrouterKey = $state<boolean | null>(null);
  let minimizeFullscreen = $state(false);
  let overlayHidden = false;

  const WIDGET_ORDER = [
    "pomodoro",
    "prayer",
    "weather",
    "football",
    "stocks",
    "ai_usage",
    "world_clock",
    "system",
  ] as const;

  let widgetCards = $derived.by(() => {
    const cfg = widgetsConfig as (WidgetsConfigView & { enabled: Record<string, boolean> }) | null;
    if (!cfg) return [] as WidgetCard[];
    const cards: WidgetCard[] = [];
    for (const id of WIDGET_ORDER) {
      if (!cfg.enabled[id]) continue;
      if (id === "ai_usage") {
        cards.push({ id: "ai_usage", tools: aiTools });
        continue;
      }
      const snapshot = (widgetSnapshots as unknown as Array<{ id: string }>).find((item) => item.id === id);
      if (snapshot) cards.push(snapshot as WidgetCard);
    }
    return cards;
  });

  let activePomodoro = $derived.by(() => {
    const snap = (widgetSnapshots as unknown as WidgetCard[]).find(
      (item): item is PomodoroWidgetData => item.id === "pomodoro"
    );
    if (!snap || snap.status !== "running") return null;
    return snap.formatted;
  });

  async function handlePomodoroAction(action: PomodoroAction) {
    const updated = await safeInvoke<PomodoroWidgetData>("pomodoro_action", { action });
    if (updated) {
      const nextSnap = { ...updated, id: "pomodoro" as const };
      const idx = (widgetSnapshots as unknown as Array<{ id: string }>).findIndex(
        (item) => item.id === "pomodoro"
      );
      if (idx >= 0) {
        widgetSnapshots = widgetSnapshots.map((item, i) =>
          i === idx ? (nextSnap as unknown as WidgetSnapshot) : item
        );
      } else {
        widgetSnapshots = [...widgetSnapshots, nextSnap as unknown as WidgetSnapshot];
      }
    }
  }

  $effect(() => {
    if (shouldClearGlanceForState(notchState)) {
      pendingGlance = null;
      activeGlanceKey = null;
    }
  });
  let miniMode = $state(false);
  let miniLookX = $state(0);
  let miniLookY = $state(0);
  let captureMode = $state<"preview" | "drop" | "discarded" | null>(null);
  let captureItem = $state<CaptureReadyPayload | null>(null);
  let captureError = $state("");
  let captureStarting = false;
  let captureSaving = $state(false);
  let captureDiscarding = $state(false);
  let discardTimer: ReturnType<typeof setTimeout> | null = null;
  let shelfItems = $state<ShelfRow[]>([]);
  let shelfError = $state("");
  let shelfStatus = $state("");
  let exportingUuid = $state<string | null>(null);
  let shelfStatusTimer: ReturnType<typeof setTimeout> | null = null;
  let shelfEmptyTimer: ReturnType<typeof setTimeout> | null = null;
  let dragActive = false;
  let dragPaths = $state<string[]>([]);
  let dropValidation = $state<DropValidation | null>(null);
  let dropError = $state("");
  let dropResetTimer: ReturnType<typeof setTimeout> | null = null;
  let dropValidationSeq = 0;
  let returnState: NotchState = "idle";
  let shelfStats = $state<ShelfStatsView>({
    count: 0,
    total_bytes: 0,
    max_items: 20,
    max_total_bytes: 1_073_741_824,
  });
  let captureShelfFull = $derived(
    captureItem
      ? shelfStats.count >= shelfStats.max_items ||
        shelfStats.total_bytes + captureItem.size_bytes > shelfStats.max_total_bytes
      : false,
  );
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
    notchState === "expanded" && activeTool === "media" && os.media.has_media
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
  let undoTimer: ReturnType<typeof setTimeout> | null = null;
  let isCollapsing = $state(false);
  let unlistenDue: (() => void) | null = null;
  let unlistenOs: (() => void) | null = null;
  let unlistenPeek: (() => void) | null = null;
  let unlistenAi: (() => void) | null = null;
  let unlistenCursor: (() => void) | null = null;
  let unlistenHotkey: (() => void) | null = null;
  let unlistenCaptureHotkey: (() => void) | null = null;
  let unlistenCaptureReady: (() => void) | null = null;
  let unlistenCaptureError: (() => void) | null = null;
  let unlistenCaptureCancelled: (() => void) | null = null;
  let unlistenDrag: (() => void) | null = null;
  let unlistenWidgetsConfig: (() => void) | null = null;
  let unlistenWidgets: (() => void) | null = null;
  let unlistenWidgetsGlance: (() => void) | null = null;
  let unlistenSettings: (() => void) | null = null;
  let destroyed = false;

  function handleShellStateChange(next: NotchState) {
    if (notchState === "expanded" && activeTool === "shelf" && next !== "expanded") {
      shelfError = "";
      clearShelfStatusMessage();
      clearShelfEmptyTimer();
    }
    if (next === "expanded") {
      if (collapseTimer) {
        clearTimeout(collapseTimer);
        collapseTimer = null;
      }
      isCollapsing = false;
      if (dueBanner) {
        dueQueue = [dueBanner, ...dueQueue];
        dueBanner = null;
        bannerError = "";
      }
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
        showNextDue();
      }, 90);
      return;
    }
    notchState = target;
    showNextDue();
  }

  function restingState(): NotchState {
    if (miniMode || (minimizeFullscreen && os.maximized_active)) return "mini";
    return os.media.has_media && os.media.playing ? "media" : "idle";
  }

  function syncFullscreenVisibility(fullscreen: boolean) {
    if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) return;
    if (fullscreen && !overlayHidden && notchState !== "capture") {
      overlayHidden = true;
      void getCurrentWindow()
        .hide()
        .catch(() => {
          overlayHidden = false;
        });
    } else if (!fullscreen && overlayHidden) {
      overlayHidden = false;
      void getCurrentWindow()
        .show()
        .catch(() => {});
    }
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
      if (notchState === "volume" || notchState === "peek") {
        peekData = null;
        activeGlanceKey = null;
        notchState = restingState();
        showNextDue();
      }
    }, ms);
  }

  function showWidgetGlance(glance: WidgetGlance) {
    peekData = {
      icon: glance.icon,
      label: glance.label,
      value: glance.value,
      accent: glance.accent,
    };
    notchState = "peek";
    activeGlanceKey = glance.dedupe_key;
    pendingGlance = null;
    scheduleTransientReset(3500);
  }

  function handleWidgetGlance(glance: WidgetGlance) {
    if (glance.dedupe_key === activeGlanceKey) return;
    if (pendingGlance?.glance.dedupe_key === glance.dedupe_key) return;
    const action = glanceActionForState(notchState);
    if (action === "show") {
      showWidgetGlance(glance);
    } else if (action === "hold") {
      if (!pendingGlance || Date.now() > pendingGlance.expiresAt) {
        pendingGlance = { glance, expiresAt: Date.now() + PENDING_GLANCE_TTL_MS };
      }
    }
  }

  function presentDue(item: ReminderItem) {
    if (transientTimer) {
      clearTimeout(transientTimer);
      transientTimer = null;
    }
    peekData = null;
    activeGlanceKey = null;
    pendingGlance = null;
    bannerError = "";
    dueBanner = item;
    notchState = "task";
  }

  function enqueueDue(item: ReminderItem) {
    if (dueBanner?.id === item.id || undoItem?.id === item.id) return;
    if (dueQueue.some((queued) => queued.id === item.id)) return;
    if (!dueBanner && !undoItem && !shouldQueueDue(notchState, inputFocused)) {
      presentDue(item);
      return;
    }
    dueQueue = [...dueQueue, item];
  }

  function showNextDue() {
    if (isUtilityState(notchState)) return;
    if (dueBanner || undoItem || inputFocused || notchState === "expanded") return;
    const [next, ...rest] = dueQueue;
    if (next) {
      dueQueue = rest;
      presentDue(next);
      return;
    }
    if (pendingGlance) {
      if (Date.now() > pendingGlance.expiresAt) {
        pendingGlance = null;
        return;
      }
      showWidgetGlance(pendingGlance.glance);
    }
  }

  function handleOsPeek(ev: OsPeekPayload) {
    if (isUtilityState(notchState)) return;
    if (notchState === "expanded" || notchState === "task") return;
    activeGlanceKey = null;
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
        label: ev.charging ? "Battery charging" : "Battery low",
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

  function finishUndoWindow() {
    if (undoTimer) {
      clearTimeout(undoTimer);
      undoTimer = null;
    }
    undoItem = null;
    bannerError = "";
    showNextDue();
    void tick().then(() => {
      if (keyboardMode) focusKeyboardTarget();
    });
    if (!dueBanner && notchState === "task") {
      notchState = restingState();
      if (keyboardMode) exitKeyboardMode();
    }
  }

  async function handleBannerDismiss() {
    if (!dueBanner) return;
    bannerError = "";
    const item = dueBanner;
    try {
      await safeInvoke("dismiss_reminder", { id: item.id });
    } catch {
      bannerError = "Couldn't dismiss reminder. Try again.";
      return;
    }
    reminders = reminders.filter((r) => r.id !== item.id);
    dueBanner = null;
    undoItem = item;
    if (undoTimer) clearTimeout(undoTimer);
    undoTimer = setTimeout(finishUndoWindow, 5000);
    await tick();
    if (keyboardMode) focusKeyboardTarget();
  }

  async function handleUndoDismiss() {
    if (!undoItem) return;
    bannerError = "";
    const item = undoItem;
    try {
      await safeInvoke("restore_reminder", { id: item.id });
    } catch {
      if (undoTimer) {
        clearTimeout(undoTimer);
        undoTimer = null;
      }
      bannerError = "Couldn't restore reminder. Try again.";
      return;
    }
    if (undoTimer) {
      clearTimeout(undoTimer);
      undoTimer = null;
    }
    undoItem = null;
    dueBanner = item;
    try {
      const list = await safeInvoke<ReminderItem[]>("list_reminders");
      if (list) reminders = list;
    } catch {
      // The restore already succeeded; the local list can wait for the next refetch.
    }
    await tick();
    if (keyboardMode) focusKeyboardTarget();
  }

  async function handleBannerSnooze() {
    if (!dueBanner) return;
    bannerError = "";
    try {
      await safeInvoke("snooze_reminder", { id: dueBanner.id });
    } catch {
      bannerError = "Couldn't snooze reminder. Try again.";
      return;
    }
    try {
      const list = await safeInvoke<ReminderItem[]>("list_reminders");
      if (list) reminders = list;
    } catch {
      // Keep the local list; the snooze already succeeded.
    }
    dueBanner = null;
    showNextDue();
    if (!dueBanner && notchState === "task") {
      notchState = restingState();
      if (keyboardMode) exitKeyboardMode();
    }
  }

  function toggleMiniMode() {
    miniMode = !miniMode;
    try {
      localStorage.setItem("kurobar.miniMode", String(miniMode));
    } catch {
      // Mini mode is a local preference; storage may be unavailable.
    }
  }

  function openVoiceSettings() {
    handleOpenHub("settings");
  }

  function handleOpenHub(page?: HubPage) {
    void openHub(page);
    activeTool = "home";
    inputFocused = false;
    sliderDragging = false;
    notchState = restingState();
    showNextDue();
  }

  updateClock();
  const clockInterval = setInterval(updateClock, 15_000);

  function exitKeyboardMode() {
    keyboardMode = false;
    hotkeyOpening = false;
    if (hotkeyOpeningTimer) {
      clearTimeout(hotkeyOpeningTimer);
      hotkeyOpeningTimer = null;
    }
    if (blurTimer) {
      clearTimeout(blurTimer);
      blurTimer = null;
    }
    setKeyboardMode(false);
    if (document.activeElement instanceof HTMLElement) {
      document.activeElement.blur();
    }
    void safeInvoke("set_notch_focusable", { focusable: false });
  }

  function focusKeyboardTarget() {
    if (!keyboardMode) return;
    const selector =
      notchState === "task"
        ? ".task-banner .pill.primary"
        : ".expanded-header .icon-btn[tabindex='0']";
    document.querySelector<HTMLElement>(selector)?.focus();
  }

  async function handleHotkey() {
    if (isUtilityState(notchState)) return;
    keyboardMode = true;
    hotkeyOpening = true;
    if (hotkeyOpeningTimer) clearTimeout(hotkeyOpeningTimer);
    hotkeyOpeningTimer = setTimeout(() => {
      hotkeyOpening = false;
      hotkeyOpeningTimer = null;
    }, 800);
    setKeyboardMode(true);
    void safeInvoke("set_notch_focusable", { focusable: true });

    if (notchState !== "expanded" && notchState !== "task") {
      notchState = "expanded";
    }
    await tick();
    focusKeyboardTarget();
    setTimeout(focusKeyboardTarget, 160);
    setTimeout(focusKeyboardTarget, 420);
  }

  function captureUrl(path: string, version?: number | string): string {
    try {
      const url = convertFileSrc(path);
      return version === undefined ? url : `${url}?v=${version}`;
    } catch {
      return path;
    }
  }

  interface ShortcutStatus {
    notch: boolean;
    screenshot: boolean;
  }

  interface ShelfExportResult {
    saved: boolean;
    file_name: string | null;
  }

  async function showShortcutNotice() {
    try {
      const status = await safeInvoke<ShortcutStatus>("shortcut_status");
      if (!status || (status.notch && status.screenshot)) return;
      if (
        !canShowShortcutNotice(
          notchState,
          inputFocused,
          Boolean(dueBanner) || dueQueue.length > 0
        )
      ) {
        return;
      }
      const screenshotFailed = !status.screenshot;
      peekData = {
        icon: "close",
        label: "Shortcut unavailable",
        value: screenshotFailed ? "Ctrl+Alt+S in use" : "Ctrl+Alt+Space in use",
        accent: "var(--status-red)",
      };
      notchState = "peek";
      scheduleTransientReset(3000);
    } catch {
      // Shortcut status is optional; capture reports failures when used.
    }
  }

  function clearShelfStatusMessage() {
    shelfStatus = "";
    if (shelfStatusTimer) {
      clearTimeout(shelfStatusTimer);
      shelfStatusTimer = null;
    }
  }

  function clearShelfEmptyTimer() {
    if (shelfEmptyTimer) {
      clearTimeout(shelfEmptyTimer);
      shelfEmptyTimer = null;
    }
  }

  function scheduleShelfEmptyClose() {
    clearShelfEmptyTimer();
    if (notchState !== "expanded" || activeTool !== "shelf" || shelfItems.length > 0 || exportingUuid) {
      return;
    }
    shelfEmptyTimer = setTimeout(() => {
      shelfEmptyTimer = null;
      if (notchState === "expanded" && activeTool === "shelf" && shelfItems.length === 0 && !exportingUuid) {
        closeShelf();
      }
    }, 2000);
  }

  async function fetchShelf() {
    const list = await safeInvoke<ShelfItemView[]>("shelf_list");
    const stats = await safeInvoke<ShelfStatsView>("shelf_stats");
    if (list) {
      shelfItems = list.map((item) => ({
        ...item,
        file_url: captureUrl(item.file_path),
        thumb_url: item.thumb_path ? captureUrl(item.thumb_path) : null,
      }));
      if (shelfItems.length > 0) clearShelfEmptyTimer();
    }
    if (stats) shelfStats = stats;
  }

  async function handleExportShelf(uuid: string) {
    if (exportingUuid || notchState !== "expanded" || activeTool !== "shelf") return;
    shelfError = "";
    clearShelfStatusMessage();
    exportingUuid = uuid;
    try {
      try {
        const result = await safeInvoke<ShelfExportResult>("shelf_export_item", { uuid });
        if (result?.saved) {
          shelfStatus = "Saved a copy";
          shelfStatusTimer = setTimeout(() => {
            shelfStatusTimer = null;
            shelfStatus = "";
          }, 2500);
        }
      } catch (error) {
        shelfError = typeof error === "string" ? error : "Couldn't save a copy.";
      }
      await fetchShelf().catch(() => {});
    } finally {
      exportingUuid = null;
      if (notchState === "expanded" && activeTool === "shelf") {
        await tick();
        scheduleShelfEmptyClose();
      }
    }
  }

  function releaseUtilityFocus() {
    if (document.activeElement instanceof HTMLElement) {
      document.activeElement.blur();
    }
    void safeInvoke("release_notch_focus");
  }

  function showCaptureError() {
    captureMode = null;
    captureItem = null;
    captureError = "";
    captureSaving = false;
    captureDiscarding = false;
    releaseUtilityFocus();
    peekData = {
      icon: "close",
      label: "Screenshot failed",
      value: "",
      accent: "var(--status-red)",
    };
    notchState = "peek";
    scheduleTransientReset(3000);
  }

  function returnToResting() {
    captureMode = null;
    captureItem = null;
    captureError = "";
    captureSaving = false;
    captureDiscarding = false;
    if (discardTimer) {
      clearTimeout(discardTimer);
      discardTimer = null;
    }
    releaseUtilityFocus();
    notchState = restingState();
    showNextDue();
  }

  async function handleScreenshotHotkey() {
    if (captureStarting || !canStartCapture(notchState, inputFocused)) return;
    captureStarting = true;
    try {
      await safeInvoke("capture_start");
    } catch {
      captureStarting = false;
      showCaptureError();
    }
  }

  function handleCaptureReady(payload: CaptureReadyPayload) {
    captureStarting = false;
    captureSaving = false;
    captureDiscarding = false;
    captureItem = payload;
    captureMode = "preview";
    captureError = "";
    notchState = "capture";
    void safeInvoke("set_notch_focusable", { focusable: true });
    void tick().then(() => {
      document.querySelector<HTMLElement>(".capture-save")?.focus();
    });
  }

  function handleCaptureError() {
    captureStarting = false;
    showCaptureError();
  }

  async function handleSaveCapture() {
    if (!captureItem || captureSaving || captureDiscarding) return;
    captureSaving = true;
    captureError = "";
    try {
      await safeInvoke("shelf_save_capture");
    } catch {
      captureError = "Couldn't save the screenshot. Try again.";
      captureSaving = false;
      return;
    }
    captureSaving = false;
    returnToResting();
    void fetchShelf().catch(() => {});
  }

  function handleDiscardCapture() {
    if (!captureItem || captureSaving || captureDiscarding) return;
    captureError = "";
    captureMode = "discarded";
    if (discardTimer) clearTimeout(discardTimer);
    discardTimer = setTimeout(() => {
      discardTimer = null;
      void finishDiscard();
    }, 5000);
    void tick().then(() => {
      document.querySelector<HTMLElement>(".capture-save")?.focus();
    });
  }

  async function finishDiscard() {
    if (discardTimer) {
      clearTimeout(discardTimer);
      discardTimer = null;
    }
    if (captureDiscarding || captureMode !== "discarded") return;
    captureDiscarding = true;
    captureError = "";
    try {
      await safeInvoke("shelf_discard_capture");
    } catch {
      captureDiscarding = false;
      captureError = "Couldn't discard. Press Esc to retry.";
      return;
    }
    captureDiscarding = false;
    returnToResting();
  }

  function handleUndoDiscard() {
    if (captureDiscarding) return;
    if (discardTimer) {
      clearTimeout(discardTimer);
      discardTimer = null;
    }
    captureError = "";
    captureMode = "preview";
    void tick().then(() => {
      document.querySelector<HTMLElement>(".capture-save")?.focus();
    });
  }

  async function validateDrop(paths: string[], seq: number) {
    try {
      const validation = await safeInvoke<DropValidation>("shelf_validate_drop", { paths });
      if (seq !== dropValidationSeq || captureMode !== "drop") return;
      if (validation) dropValidation = validation;
    } catch {
      if (seq !== dropValidationSeq || captureMode !== "drop") return;
      dropError = "Couldn't read these files.";
    }
  }

  function resetDrop() {
    dropValidationSeq += 1;
    if (dropResetTimer) {
      clearTimeout(dropResetTimer);
      dropResetTimer = null;
    }
    dragActive = false;
    dragPaths = [];
    dropValidation = null;
    dropError = "";
    captureMode = null;
  }

  function scheduleDropReset() {
    if (dropResetTimer) clearTimeout(dropResetTimer);
    dropResetTimer = setTimeout(() => {
      dropResetTimer = null;
      if (captureMode !== "drop") return;
      resetDrop();
      notchState = returnState;
      showNextDue();
    }, 4000);
  }

  function handleDragEnter(paths: string[]) {
    if (exportingUuid || !canAcceptDrop(notchState)) return;
    if (dropResetTimer) {
      clearTimeout(dropResetTimer);
      dropResetTimer = null;
    }
    returnState = notchState;
    dragActive = true;
    dragPaths = paths;
    dropValidation = null;
    dropError = "";
    captureMode = "drop";
    notchState = "capture";
    dropValidationSeq += 1;
    void validateDrop(paths, dropValidationSeq);
  }

  function handleDragLeave() {
    if (!dragActive) return;
    resetDrop();
    notchState = returnState;
    showNextDue();
  }

  async function handleDrop(paths: string[]) {
    if (!dragActive) return;
    dropValidationSeq += 1;
    dragActive = false;
    try {
      await safeInvoke("shelf_add_files", { paths });
    } catch (error) {
      dropError = typeof error === "string" ? error : "Couldn't add these files.";
      dragActive = true;
      captureMode = "drop";
      notchState = "capture";
      scheduleDropReset();
      return;
    }
    if (dropResetTimer) {
      clearTimeout(dropResetTimer);
      dropResetTimer = null;
    }
    await fetchShelf().catch(() => {});
    dragPaths = [];
    dropValidation = null;
    dropError = "";
    captureMode = null;
    activeTool = "shelf";
    notchState = "expanded";
    shelfError = "";
    clearShelfStatusMessage();
  }

  async function handleOpenShelf() {
    shelfError = "";
    clearShelfStatusMessage();
    clearShelfEmptyTimer();
    await fetchShelf().catch(() => {
      shelfError = "Couldn't load the shelf.";
    });
    activeTool = "shelf";
    notchState = "expanded";
    scheduleShelfEmptyClose();
  }

  function closeShelf() {
    if (exportingUuid) return;
    shelfError = "";
    clearShelfStatusMessage();
    clearShelfEmptyTimer();
    notchState = restingState();
    showNextDue();
  }

  async function handleRemoveShelf(uuid: string) {
    if (exportingUuid) return;
    clearShelfStatusMessage();
    try {
      await safeInvoke("shelf_remove_item", { uuid });
      await fetchShelf();
      if (shelfItems.length === 0) closeShelf();
    } catch {
      shelfError = "Couldn't remove this item.";
    }
  }

  async function handleClearShelf() {
    if (exportingUuid) return;
    clearShelfStatusMessage();
    try {
      await safeInvoke("shelf_clear");
      await fetchShelf();
      closeShelf();
    } catch {
      shelfError = "Couldn't clear the shelf.";
    }
  }

  function handleGlobalKey(event: KeyboardEvent) {
    if (event.key !== "Escape" || event.defaultPrevented) return;
    if (inputFocused) return;
    if (notchState === "capture") {
      event.preventDefault();
      if (captureMode === "preview") {
        if (!captureSaving && !captureDiscarding) handleDiscardCapture();
      } else if (captureMode === "discarded") {
        void finishDiscard();
      } else if (captureMode === "drop") {
        resetDrop();
        notchState = returnState;
        showNextDue();
      }
      return;
    }
    if (notchState === "task") {
      event.preventDefault();
      exitKeyboardMode();
      return;
    }
    if (notchState !== "expanded") return;
    if (activeTool === "shelf" && exportingUuid) return;
    event.preventDefault();
    exitKeyboardMode();
    notchState = restingState();
    showNextDue();
  }

  function handleWindowBlur() {
    if (!keyboardMode || hotkeyOpening) return;
    if (blurTimer) clearTimeout(blurTimer);
    blurTimer = setTimeout(() => {
      blurTimer = null;
      if (!keyboardMode || hotkeyOpening || document.hasFocus()) return;
      keyboardMode = false;
      setKeyboardMode(false);
      void safeInvoke("set_notch_focusable", { focusable: false });
      if (notchState === "expanded") {
        notchState = restingState();
        showNextDue();
      }
    }, 80);
  }

  onMount(async () => {
    try {
      miniMode = localStorage.getItem("kurobar.miniMode") === "true";
    } catch {
      // Mini mode stays at its default when storage is unavailable.
    }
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
      const cfg = await safeInvoke<AppSettingsPayload>("get_settings");
      if (cfg) {
        applyTheme(cfg.theme);
        aiQuotaAlerts = cfg.ai_quota_alerts;
        hasOpenrouterKey = cfg.has_openrouter_key;
        minimizeFullscreen = Boolean(cfg.minimize_fullscreen);
      }
      if (notchState === "idle" || notchState === "media" || notchState === "mini") {
        notchState = restingState();
      }
      syncFullscreenVisibility(Boolean(os.fullscreen_active));
    } catch {
      // Ignore; listeners still need to register below.
      if (hasOpenrouterKey === null) hasOpenrouterKey = false;
    }
    try {
      const list = await safeInvoke<ReminderItem[]>("list_reminders");
      if (list) {
        reminders = list;
        for (const item of list) {
          if (item.status === "due") enqueueDue(item);
        }
      }
    } catch {
      // Reminders are optional at startup; the due listener will still fire.
    }
    try {
      const [widgetCfg, snaps] = await Promise.all([
        safeInvoke<WidgetsConfigView>("get_widgets_config"),
        safeInvoke<WidgetSnapshot[]>("get_widgets_snapshot"),
      ]);
      if (widgetCfg) widgetsConfig = widgetCfg;
      if (snaps) widgetSnapshots = snaps;
    } catch {
      // Widgets are optional at startup; listeners will still fire.
    }
    unlistenDue = await safeListen<ReminderItem>("reminder-due", enqueueDue);
    unlistenAi = await safeListen<AiToolQuota[]>("ai-usage-updated", (list) => {
      aiTools = list;
      if (!aiQuotaAlerts || isUtilityState(notchState)) return;
      for (const tool of list) {
        if (tool.used_percent >= 85 && !alertedQuotaIds.has(tool.id)) {
          alertedQuotaIds.add(tool.id);
          if (notchState !== "expanded" && notchState !== "task") {
            peekData = {
              icon: "sparkles-ai",
              label: `${tool.name} quota`,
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
      if (notchState === "mini" || notchState === "idle" || notchState === "media") {
        notchState = restingState();
      }
      syncFullscreenVisibility(Boolean(snap.fullscreen_active));
    });
    unlistenSettings = await safeListen<AppSettingsPayload>("settings-changed", (cfg) => {
      applyTheme(cfg.theme);
      aiQuotaAlerts = cfg.ai_quota_alerts;
      hasOpenrouterKey = cfg.has_openrouter_key;
      minimizeFullscreen = Boolean(cfg.minimize_fullscreen);
      if (notchState === "mini" || notchState === "idle" || notchState === "media") {
        notchState = restingState();
      }
    });
    unlistenPeek = await safeListen<OsPeekPayload>("os-peek", handleOsPeek);
    unlistenWidgetsConfig = await safeListen<WidgetsConfigView>(
      "widgets-config-updated",
      (cfg) => {
        widgetsConfig = cfg;
      }
    );
    unlistenWidgets = await safeListen<WidgetSnapshot[]>("widgets-updated", (snaps) => {
      widgetSnapshots = snaps;
    });
    unlistenWidgetsGlance = await safeListen<WidgetGlance>(
      "widgets-glance",
      handleWidgetGlance
    );
    try {
      const queuedGlances = await safeInvoke<WidgetGlance[]>("widgets_ready");
      if (queuedGlances) {
        for (const glance of queuedGlances) handleWidgetGlance(glance);
      }
    } catch {
      // Widget readiness is optional outside the desktop shell.
    }
    unlistenCursor = await safeListen<{ x: number; y: number }>("cursor-look", (pt) => {
      miniLookX = pt.x;
      miniLookY = pt.y;
    });
    unlistenHotkey = await safeListen("notch-hotkey", () => void handleHotkey());
    unlistenCaptureHotkey = await safeListen("capture-hotkey", () => void handleScreenshotHotkey());
    unlistenCaptureReady = await safeListen<CaptureReadyPayload>("capture-ready", handleCaptureReady);
    unlistenCaptureError = await safeListen<{ message: string }>("capture-error", () => {
      void handleCaptureError();
    });
    unlistenCaptureCancelled = await safeListen("capture-cancelled", () => {
      captureStarting = false;
    });
    try {
      unlistenDrag = await getCurrentWebview().onDragDropEvent((event) => {
        if (event.payload.type === "enter") {
          handleDragEnter(event.payload.paths);
        } else if (event.payload.type === "leave") {
          handleDragLeave();
        } else if (event.payload.type === "drop") {
          void handleDrop(event.payload.paths);
        }
      });
    } catch {
      // Drag-to-shelf is unavailable; keyboard capture still works.
    }
    if (destroyed) {
      unlistenCaptureHotkey?.();
      unlistenCaptureReady?.();
      unlistenCaptureError?.();
      unlistenCaptureCancelled?.();
      unlistenDrag?.();
      unlistenWidgetsConfig?.();
      unlistenWidgets?.();
      unlistenWidgetsGlance?.();
      return;
    }
    void fetchShelf().catch(() => {});
    window.addEventListener("keydown", handleGlobalKey);
    window.addEventListener("blur", handleWindowBlur);
    void showShortcutNotice();
  });

  onDestroy(() => {
    destroyed = true;
    clearInterval(clockInterval);
    if (transientTimer) clearTimeout(transientTimer);
    if (collapseTimer) clearTimeout(collapseTimer);
    if (hotkeyOpeningTimer) clearTimeout(hotkeyOpeningTimer);
    if (blurTimer) clearTimeout(blurTimer);
    if (undoTimer) clearTimeout(undoTimer);
    if (discardTimer) clearTimeout(discardTimer);
    if (dropResetTimer) clearTimeout(dropResetTimer);
    if (shelfStatusTimer) clearTimeout(shelfStatusTimer);
    if (shelfEmptyTimer) clearTimeout(shelfEmptyTimer);
    unlistenDue?.();
    unlistenOs?.();
    unlistenPeek?.();
    unlistenAi?.();
    unlistenCursor?.();
    unlistenHotkey?.();
    unlistenCaptureHotkey?.();
    unlistenCaptureReady?.();
    unlistenCaptureError?.();
    unlistenCaptureCancelled?.();
    unlistenDrag?.();
    unlistenWidgetsConfig?.();
    unlistenWidgets?.();
    unlistenWidgetsGlance?.();
    unlistenSettings?.();
    window.removeEventListener("keydown", handleGlobalKey);
    window.removeEventListener("blur", handleWindowBlur);
  });
</script>

<main>
  <NotchShell
    {notchState}
    pauseCollapse={inputFocused ||
      sliderDragging ||
      keyboardMode ||
      captureMode === "preview" ||
      captureMode === "discarded" ||
      exportingUuid !== null}
    backgroundStyle={activeWash}
    onStateChange={handleShellStateChange}
  >
    {#if notchState === "idle"}
      <IdlePill
        {clock}
        reminder={reminders.length > 0 ? reminders[0].formatted_due : null}
        pomodoro={activePomodoro}
        lookX={miniLookX}
        lookY={miniLookY}
        shelfCount={shelfStats.count}
        onOpenShelf={handleOpenShelf}
      />
    {:else if notchState === "media"}
      <MediaCompact
        playing={os.media.playing}
        artUrl={os.media.art_url}
        shelfCount={shelfStats.count}
        onOpenShelf={handleOpenShelf}
      />
    {:else if notchState === "volume"}
      <VolumePeek percent={os.volume.percent} muted={os.volume.muted} />
    {:else if notchState === "peek" && peekData}
      <QuickPeek
        icon={peekData.icon}
        label={peekData.label}
        value={peekData.value}
        accentColor={peekData.accent}
      />
    {:else if notchState === "task" && undoItem}
      <TaskBanner
        title="Reminder dismissed"
        subtitle={undoItem.title}
        tone="blue"
        error={bannerError}
        primaryLabel="Undo"
        secondaryLabel={null}
        onPrimary={handleUndoDismiss}
      />
    {:else if notchState === "task" && dueBanner}
      <TaskBanner
        title={dueBanner.title}
        subtitle={`Reminder · ${dueBanner.formatted_due}${
          dueQueue.length > 0 ? ` · ${dueQueue.length + 1} due` : ""
        }`}
        error={bannerError}
        primaryLabel="Dismiss"
        onPrimary={handleBannerDismiss}
        onSecondary={handleBannerSnooze}
      />
    {:else if notchState === "capture" && captureMode === "preview" && captureItem}
      <CapturePreview
        imageUrl={captureUrl(captureItem.path, captureItem.generation)}
        width={captureItem.width}
        height={captureItem.height}
        sizeBytes={captureItem.size_bytes}
        mode="preview"
        error={captureError}
        shelfCount={captureShelfFull ? shelfStats.max_items : shelfStats.count}
        maxItems={shelfStats.max_items}
        saving={captureSaving || captureDiscarding}
        onSave={handleSaveCapture}
        onDiscard={handleDiscardCapture}
        onUndo={() => {}}
      />
    {:else if notchState === "capture" && captureMode === "discarded"}
      <CapturePreview
        imageUrl=""
        width={0}
        height={0}
        sizeBytes={0}
        mode="discarded"
        error={captureError}
        shelfCount={0}
        maxItems={20}
        saving={captureSaving || captureDiscarding}
        onSave={() => {}}
        onDiscard={() => {}}
        onUndo={handleUndoDiscard}
      />
    {:else if notchState === "capture" && captureMode === "drop"}
      <DropTarget
        fileCount={dragPaths.length}
        validation={dropValidation}
        error={dropError}
        shelfCount={shelfStats.count}
        maxItems={shelfStats.max_items}
      />
    {:else if notchState === "expanded"}
      <ExpandedShell
        {clock}
        {dateLabel}
        {activeTool}
        {keyboardMode}
        onSelectTool={(t) => {
          activeTool = t;
          inputFocused = false;
          sliderDragging = false;
          if (t === "shelf") {
            shelfError = "";
            clearShelfStatusMessage();
            clearShelfEmptyTimer();
            void fetchShelf().catch(() => {
              shelfError = "Couldn't load the shelf.";
            });
          }
        }}
        onOpenHub={() => handleOpenHub()}
        shelfCount={shelfStats.count}
        battery={os.battery}
        bluetooth={os.bluetooth}
        volume={os.volume}
        onVolumeChange={handleVolumeChange}
        onToggleMute={handleToggleMute}
        onDraggingChange={(d) => (sliderDragging = d)}
        collapsing={isCollapsing}
      >
        {#key activeTool}
          {#if activeTool === "media"}
            <MediaPlayerCard
              media={os.media}
              onAction={handleMediaAction}
              onDraggingChange={(d) => (sliderDragging = d)}
            />
          {:else if activeTool === "widgets"}
            <WidgetsPanel
              cards={widgetCards}
              onPomodoroAction={handlePomodoroAction}
              onManage={() => handleOpenHub("settings")}
            />
          {:else if activeTool === "shelf"}
            <ShelfPanel
              items={shelfItems}
              stats={shelfStats}
              error={shelfError}
              status={shelfStatus}
              {exportingUuid}
              onExport={handleExportShelf}
              onRemove={handleRemoveShelf}
              onClear={handleClearShelf}
            />
          {:else}
            <VoiceStage
              active={notchState === "expanded" && activeTool === "home"}
              {autoListenNonce}
              {hasOpenrouterKey}
              onAddKey={openVoiceSettings}
              onTypeInstead={() => handleOpenHub("notes")}
              onAutoListenConsumed={() => (autoListenNonce = 0)}
              onDataMutated={async () => {
                const list = await safeInvoke<ReminderItem[]>("list_reminders");
                if (list) reminders = list;
              }}
            />
          {/if}
        {/key}
      </ExpandedShell>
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










  @keyframes pill-fade-in {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }
</style>
