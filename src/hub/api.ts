import { safeInvoke } from "../core/tauri";
import type {
  HubNoteItem,
  HubReminderItem,
  HubSettingsView,
  ParsedReminderPreview,
} from "./types";

function requireBackend<T>(value: T | null, what: string): T {
  if (value === null || value === undefined) {
    throw new Error(`${what} is unavailable outside the Tauri runtime.`);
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
  ai_quota_alerts: boolean;
  openrouter_api_key?: string;
}): Promise<HubSettingsView> {
  return requireBackend(
    await safeInvoke<HubSettingsView>("save_settings", {
      theme: input.theme,
      autostart: input.autostart,
      ai_quota_alerts: input.ai_quota_alerts,
      openrouter_api_key: input.openrouter_api_key ?? null,
    }),
    "Save settings"
  );
}

export async function openHub(): Promise<void> {
  await safeInvoke("open_hub");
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
