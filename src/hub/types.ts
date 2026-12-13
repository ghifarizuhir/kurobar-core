export type HubPage = "console" | "notes" | "reminders" | "settings";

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
  ai_quota_alerts: boolean;
  has_openrouter_key: boolean;
  openrouter_key_masked: string | null;
}

export interface ParsedReminderPreview {
  title: string;
  due_at: number;
  formatted_due: string;
}
