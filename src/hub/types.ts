export type HubPage = "console" | "notes" | "reminders" | "devices" | "settings";

import type {
  EnabledWidgets,
  WidgetId,
  WidgetsConfigView
} from "kurobar-ui";

export type {
  EnabledWidgets,
  LocationResult,
  PrayerMethod,
  QuietHours,
  WidgetId,
  WidgetsConfigView,
  WorldClockEntry
} from "kurobar-ui";

export type HubWidgetId = WidgetId | "football" | "stocks" | "pomodoro";

export type HubEnabledWidgets = EnabledWidgets & {
  football: boolean;
  stocks: boolean;
  pomodoro: boolean;
};

export interface HubWidgetsConfigView extends Omit<WidgetsConfigView, "enabled"> {
  enabled: HubEnabledWidgets;
  football_leagues: string[];
  stock_symbols: string[];
  pomodoro_focus_mins: number;
  pomodoro_short_break_mins: number;
  pomodoro_long_break_mins: number;
  pomodoro_sessions_before_long: number;
  pomodoro_task_label: string;
}

export interface HubNoteItem {
  id: number;
  content: string;
  created_at: number;
  updated_at: number;
}

export interface HubReminderItem {
  id: number;
  title: string;
  due_at: number;
  formatted_due: string;
  status: string;
}

export interface HubSettingsView {
  theme: string;
  autostart: boolean;
  minimize_fullscreen: boolean;
  ai_quota_alerts: boolean;
  has_openrouter_key: boolean;
  openrouter_key_masked: string | null;
}

export interface ParsedReminderPreview {
  title: string;
  due_at: number;
  formatted_due: string;
}

export interface SyncStatusView {
  paired: boolean;
  connected: boolean;
  space_id: string | null;
  device_id: string | null;
  device_name: string | null;
  cursor: number;
  pending_outbox: number;
  last_sync_at: number | null;
  error: string | null;
  protection?: string | null;
}

export interface PairingStartView {
  pairing_id: string;
  token: string;
  uri: string;
  qr_svg: string;
  expires_at: string;
}

export interface PendingDeviceView {
  device_id: string;
  device_name: string;
  platform: string;
  ed25519_pub: string;
  x25519_pub: string;
}

export interface PairingStatusView {
  status: string;
  expires_at: string;
  pending_device: PendingDeviceView | null;
  sas: string | null;
}

export interface JoinStartView {
  space_id: string;
  sas: string;
  expires_at: string;
}

export interface DeviceView {
  id: string;
  name: string;
  platform: string;
  ed25519_pub: string;
  x25519_pub: string;
  created_at: string;
  last_seen_at: string | null;
  revoked_at: string | null;
}

export interface SyncReportView {
  pushed: number;
  pulled: number;
  applied: number;
  updated: string[];
}

export interface CrashReportView {
  file: string;
  created_at: number;
  body: string;
}
