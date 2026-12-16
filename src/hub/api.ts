import { safeInvoke } from "kurobar-ui";
import type {
  CrashReportView,
  DeviceView,
  HubNoteItem,
  HubPage,
  HubReminderItem,
  HubSettingsView,
  JoinStartView,
  LocationResult,
  PairingStartView,
  PairingStatusView,
  ParsedReminderPreview,
  SyncReportView,
  SyncStatusView,
  HubWidgetsConfigView,
} from "./types";

function requireBackend<T>(value: T | null, _what: string): T {
  if (value === null || value === undefined) {
    throw new Error("This feature is only available in the desktop app.");
  }
  return value;
}

export async function fetchNotes(): Promise<HubNoteItem[]> {
  return requireBackend(await safeInvoke<HubNoteItem[]>("list_notes"), "Notes");
}

export async function createNote(content: string): Promise<HubNoteItem> {
  return requireBackend(
    await safeInvoke<HubNoteItem>("add_note_item", { content }),
    "Add note"
  );
}

export async function renameNote(id: number, content: string): Promise<HubNoteItem> {
  return requireBackend(
    await safeInvoke<HubNoteItem>("update_note_item", { id, content }),
    "Update note"
  );
}

export async function removeNote(id: number): Promise<void> {
  await safeInvoke("delete_note_item", { id });
}

export async function fetchReminders(): Promise<HubReminderItem[]> {
  return requireBackend(
    await safeInvoke<HubReminderItem[]>("list_reminders"),
    "Reminders"
  );
}

export async function previewReminder(input: string): Promise<ParsedReminderPreview> {
  return requireBackend(
    await safeInvoke<ParsedReminderPreview>("parse_reminder_preview", { input }),
    "Reminder preview"
  );
}

export async function createReminder(input: string): Promise<HubReminderItem> {
  return requireBackend(
    await safeInvoke<HubReminderItem>("add_reminder", { input }),
    "Add reminder"
  );
}

export async function snoozeReminder(id: number): Promise<void> {
  await safeInvoke("snooze_reminder", { id });
}

export async function dismissReminder(id: number): Promise<void> {
  await safeInvoke("dismiss_reminder", { id });
}

export async function fetchSettings(): Promise<HubSettingsView> {
  return requireBackend(await safeInvoke<HubSettingsView>("get_settings"), "Settings");
}

export async function persistSettings(input: {
  theme: string;
  autostart: boolean;
  minimize_fullscreen: boolean;
  ai_quota_alerts: boolean;
  openrouter_api_key?: string;
}): Promise<HubSettingsView> {
  return requireBackend(
    await safeInvoke<HubSettingsView>("save_settings", {
      theme: input.theme,
      autostart: input.autostart,
      minimize_fullscreen: input.minimize_fullscreen,
      ai_quota_alerts: input.ai_quota_alerts,
      openrouter_api_key: input.openrouter_api_key ?? null,
    }),
    "Save settings"
  );
}

export async function fetchWidgetsConfig(): Promise<HubWidgetsConfigView> {
  return requireBackend(await safeInvoke<HubWidgetsConfigView>("get_widgets_config"), "Widgets");
}

export async function persistWidgetsConfig(
  config: HubWidgetsConfigView
): Promise<HubWidgetsConfigView> {
  return requireBackend(
    await safeInvoke<HubWidgetsConfigView>("save_widgets_config", { config }),
    "Save widgets"
  );
}

export async function searchLocation(query: string): Promise<LocationResult[]> {
  return (await safeInvoke<LocationResult[]>("search_location", { query })) ?? [];
}

export async function openHub(page?: HubPage): Promise<void> {
  await safeInvoke("open_hub", { page: page ?? null });
}

export async function fetchCrashReports(): Promise<CrashReportView[]> {
  return (await safeInvoke<CrashReportView[]>("crash_reports")) ?? [];
}

export async function clearCrashReports(): Promise<void> {
  await safeInvoke("crash_clear");
}

export async function fetchSyncStatus(): Promise<SyncStatusView> {
  return requireBackend(await safeInvoke<SyncStatusView>("sync_status"), "Sync status");
}

export async function startPairing(relayUrl: string): Promise<PairingStartView> {
  return requireBackend(
    await safeInvoke<PairingStartView>("sync_pair_start", { relayUrl }),
    "Pairing"
  );
}

export async function fetchPairingStatus(
  pairingId: string,
  token: string
): Promise<PairingStatusView> {
  return requireBackend(
    await safeInvoke<PairingStatusView>("sync_pair_status", { pairingId, token }),
    "Pairing status"
  );
}

export async function approvePairing(pairingId: string): Promise<void> {
  await safeInvoke("sync_pair_approve", { pairingId });
}

export async function joinSpace(uri: string): Promise<JoinStartView> {
  return requireBackend(
    await safeInvoke<JoinStartView>("sync_join_start", { uri }),
    "Join space"
  );
}

export async function syncNow(): Promise<SyncReportView> {
  return requireBackend(await safeInvoke<SyncReportView>("sync_now"), "Sync now");
}

export async function fetchDevices(): Promise<DeviceView[]> {
  return requireBackend(await safeInvoke<DeviceView[]>("sync_devices"), "Devices");
}

export async function revokeDevice(deviceId: string): Promise<void> {
  await safeInvoke("sync_revoke_device", { deviceId });
}

export function formatRelTime(ts: number): string {
  if (!ts) return "now";
  const diff = Math.max(0, Math.floor(Date.now() / 1000) - ts);
  if (diff < 60) return "now";
  if (diff < 3600) return `${Math.floor(diff / 60)}m ago`;
  if (diff < 86400) return `${Math.floor(diff / 3600)}h ago`;
  const days = Math.floor(diff / 86400);
  if (days === 1) return "Yesterday";
  if (days < 7) {
    const d = new Date(ts * 1000);
    return d.toLocaleDateString(undefined, { weekday: "short" });
  }
  return new Date(ts * 1000).toLocaleDateString();
}

export function formatClock(ts: number): string {
  return new Date(ts * 1000).toLocaleTimeString(undefined, {
    hour: "2-digit",
    minute: "2-digit",
  });
}
