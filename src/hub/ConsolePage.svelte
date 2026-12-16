<script lang="ts">
  import { onMount } from "svelte";
  import { Icon, safeListen } from "kurobar-ui";
  import { Button } from "$lib/components/ui/button/index.js";
  import { cn } from "$lib/utils.js";
  import type { HubPage } from "./types";
  import {
    createNote,
    createReminder,
    dismissReminder,
    fetchNotes,
    fetchReminders,
    formatClock,
    formatRelTime,
    previewReminder,
    removeNote,
    snoozeReminder,
  } from "./api";

  interface Props {
    onNavigate: (page: HubPage) => void;
  }

  let { onNavigate }: Props = $props();

  interface LastAction {
    kind: "reminder" | "note";
    id: number;
    title: string;
    meta: string;
    badge: string;
    snoozed?: boolean;
  }

  interface RecentRow {
    kind: "reminder" | "note";
    id: number;
    label: string;
    ts: number;
    badge: string;
  }

  let input = $state("");
  let busy = $state(false);
  let error = $state("");
  let last = $state<LastAction | null>(null);
  let recent = $state<RecentRow[]>([]);
  let inputEl: HTMLInputElement | null = $state(null);

  const examples = ["20m review PR #42", "Standup tomorrow 9am"];

  let looksLikeReminder = $derived(
    /\b(\d+\s*(m|min|mins|minute|minutes|h|hr|hrs|hour|hours|d|day|days)|tomorrow|today|tonight|at\s+\d{1,2})\b/i.test(
      input.trim(),
    ),
  );

  function notifyHubRefresh() {
    window.dispatchEvent(new CustomEvent("kurobar:hub-refresh"));
  }

  function firstLine(text: string): string {
    return text.split("\n")[0]?.slice(0, 64) || "Untitled";
  }

  function rel(ts: number): string {
    if (!ts) return "";
    if (ts > Date.now() / 1000) {
      const diff = Math.floor(ts - Date.now() / 1000);
      if (diff < 3600) return `in ${Math.max(1, Math.floor(diff / 60))}m`;
      if (diff < 86400) return `in ${Math.floor(diff / 3600)}h`;
      return `in ${Math.floor(diff / 86400)}d`;
    }
    return formatRelTime(ts);
  }

  function isParserMessage(message: string): boolean {
    return (
      message.startsWith("Format:") ||
      message.startsWith("Add a reminder title") ||
      message.startsWith("Enter a time")
    );
  }

  async function loadRecent() {
    try {
      const [notes, reminders] = await Promise.all([fetchNotes(), fetchReminders()]);
      const rows: RecentRow[] = [
        ...notes.map((note) => ({
          kind: "note" as const,
          id: note.id,
          label: firstLine(note.content),
          ts: note.updated_at,
          badge: "Note",
        })),
        ...reminders
          .filter((reminder) => reminder.status !== "dismissed")
          .map((reminder) => ({
            kind: "reminder" as const,
            id: reminder.id,
            label: reminder.title,
            ts: reminder.due_at,
            badge: `Due ${formatClock(reminder.due_at)}`,
          })),
      ];
      recent = rows.sort((a, b) => b.ts - a.ts).slice(0, 5);
    } catch {
      recent = [];
    }
  }

  onMount(() => {
    void loadRecent();
    let unlisten: (() => void) | undefined;
    void (async () => {
      unlisten = await safeListen("sync-updated", () => {
        void loadRecent();
      });
    })();
    return () => unlisten?.();
  });

  async function submit(event?: SubmitEvent) {
    event?.preventDefault();
    const value = input.trim();
    if (!value || busy) return;
    busy = true;
    error = "";

    try {
      let preview;
      try {
        preview = await previewReminder(value);
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        if (!isParserMessage(message)) throw err;
        const note = await createNote(value);
        last = {
          kind: "note",
          id: note.id,
          title: firstLine(note.content),
          meta: `Note · ${formatClock(note.created_at)}`,
          badge: `Saved · ${formatClock(note.created_at)}`,
        };
        input = "";
        await loadRecent();
        notifyHubRefresh();
        return;
      }

      const created = await createReminder(value);
      last = {
        kind: "reminder",
        id: created.id,
        title: preview.title,
        meta: `Reminder · ${rel(preview.due_at)}`,
        badge: `Scheduled · ${formatClock(preview.due_at)}`,
      };
      input = "";
      await loadRecent();
      notifyHubRefresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function snooze() {
    if (!last || last.kind !== "reminder") return;
    try {
      await snoozeReminder(last.id);
      last = { ...last, snoozed: true, meta: `${last.meta} · snoozed 10m` };
      await loadRecent();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function convertToNote() {
    if (!last || last.kind !== "reminder") return;
    try {
      const note = await createNote(last.title);
      await dismissReminder(last.id);
      last = {
        kind: "note",
        id: note.id,
        title: firstLine(note.content),
        meta: `Converted to note · ${formatClock(note.created_at)}`,
        badge: `Saved · ${formatClock(note.created_at)}`,
      };
      await loadRecent();
      notifyHubRefresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function complete() {
    if (!last) return;
    try {
      if (last.kind === "reminder") await dismissReminder(last.id);
      else await removeNote(last.id);
      last = null;
      await loadRecent();
      notifyHubRefresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  function applyExample(text: string) {
    input = text;
    inputEl?.focus();
  }

  function handleShortcut(event: KeyboardEvent) {
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
      event.preventDefault();
      inputEl?.focus();
    }
  }
</script>

<svelte:window onkeydown={handleShortcut} />

<div class="mb-5">
  <h1 class="m-0 text-[26px] font-bold tracking-[-0.025em] text-[#FAFAFA]">Console</h1>
  <p class="mt-1 text-[13px] text-[#A1A1AA]">
    Add a reminder like "20m review PR #42" or jot down a quick note.
  </p>
</div>

<form
  class="mb-3 flex items-center gap-2 rounded-full border border-[#27272A] bg-[#111113] p-1.5 pl-4 transition-colors focus-within:border-[#3F3F46]"
  onsubmit={submit}
>
  <input
    bind:this={inputEl}
    bind:value={input}
    type="text"
    class="min-w-0 flex-1 bg-transparent text-[13px] text-[#FAFAFA] placeholder:text-[#71717A] focus:outline-none"
    placeholder="e.g. 20m review PR #42, tomorrow 9am standup, or a quick note..."
    aria-label="Note or reminder"
    disabled={busy}
  />
  {#if input.trim()}
    <span
      class={cn(
        "shrink-0 rounded-full border px-2.5 py-1 text-[11px] font-medium",
        looksLikeReminder
          ? "border-[#F59E0B]/30 bg-[#422006]/60 text-[#F59E0B]"
          : "border-[#27272A] bg-[#18181B] text-[#A1A1AA]",
      )}
    >
      {looksLikeReminder ? "Reminder · Auto" : "Note · Auto"}
    </span>
  {:else}
    <kbd class="hidden shrink-0 rounded-full border border-[#27272A] bg-[#18181B] px-2.5 py-1 font-mono text-[10px] text-[#71717A] sm:inline-block">
      ⌘K
    </kbd>
  {/if}
  <Button
    type="submit"
    class="h-9 rounded-full bg-[#FAFAFA] px-5 text-[13px] font-semibold text-[#09090B] hover:bg-white disabled:opacity-40"
    disabled={busy || !input.trim()}
  >
    {busy ? "Adding…" : "Add"}
  </Button>
</form>

<div class="mb-5 flex flex-wrap items-center gap-2">
  <span class="text-[12px] text-[#71717A]">Try:</span>
  {#each examples as example (example)}
    <button
      type="button"
      class="rounded-full border border-[#27272A] bg-[#141417] px-3 py-1 text-[12px] text-[#D4D4D8] transition-colors hover:border-[#3F3F46] hover:bg-[#18181B]"
      onclick={() => applyExample(example)}
    >
      {example}
    </button>
  {/each}
</div>

{#if error}
  <p class="mb-4 text-xs text-destructive">{error}</p>
{/if}

<div class="mb-4 rounded-[16px] border border-[#27272A] bg-[#111113] p-4">
  <div class="flex items-center justify-between gap-2">
    <span class="text-[11px] font-semibold tracking-[0.06em] text-[#71717A] uppercase">
      Latest Action
    </span>
    {#if last}
      <span
        class={cn(
          "rounded-full border px-2.5 py-0.5 text-[11px] font-medium",
          last.kind === "reminder"
            ? "border-[#F59E0B]/30 bg-[#422006]/60 text-[#F59E0B]"
            : "border-[#10B981]/30 bg-[#052E16]/60 text-[#10B981]",
        )}
      >
        {last.badge}
      </span>
    {/if}
  </div>

  {#if last}
    <div class="mt-3 flex items-center gap-3 rounded-[12px] border border-[#27272A] bg-[#161619] p-3.5">
      <span
        class={cn(
          "inline-flex size-9 shrink-0 items-center justify-center rounded-[10px] border",
          last.kind === "reminder"
            ? "border-[#F59E0B]/25 bg-[#422006]/50 text-[#F59E0B]"
            : "border-[#27272A] bg-[#18181B] text-[#A1A1AA]",
        )}
      >
        <Icon name={last.kind === "reminder" ? "bell-reminder" : "notes"} size={16} />
      </span>
      <div class="min-w-0 flex-1">
        <div class="truncate text-[14px] font-semibold text-[#FAFAFA]">{last.title}</div>
        <div class="mt-0.5 text-[12px] text-[#A1A1AA]">{last.meta}</div>
      </div>
    </div>

    <div class="mt-3 flex flex-wrap items-center gap-2">
      {#if last.kind === "reminder" && !last.snoozed}
        <Button
          variant="outline"
          class="h-9 rounded-full border-[#27272A] bg-[#1C1C20] px-4 text-[12px] font-medium text-[#FAFAFA] hover:bg-[#27272A]"
          onclick={() => void snooze()}
        >
          Snooze 10m
        </Button>
      {/if}
      {#if last.kind === "reminder"}
        <Button
          variant="outline"
          class="h-9 rounded-full border-[#27272A] bg-[#1C1C20] px-4 text-[12px] font-medium text-[#FAFAFA] hover:bg-[#27272A]"
          onclick={() => void convertToNote()}
        >
          Convert to Note
        </Button>
      {/if}
      <Button
        class="h-9 rounded-full bg-[#FAFAFA] px-5 text-[12px] font-semibold text-[#09090B] hover:bg-white"
        onclick={() => void complete()}
      >
        {last.kind === "reminder" ? "Done" : "Delete"}
      </Button>
    </div>
  {:else}
    <div class="mt-3 flex items-center gap-3 rounded-[12px] border border-[#27272A] bg-[#161619] p-3.5">
      <span class="inline-flex size-9 shrink-0 items-center justify-center rounded-[10px] border border-[#27272A] bg-[#18181B] text-[#A1A1AA]">
        <Icon name="sparkles-ai" size={16} />
      </span>
      <div class="min-w-0">
        <div class="text-[13px] font-semibold text-[#FAFAFA]">Ready for capture</div>
        <div class="mt-0.5 text-[12px] text-[#A1A1AA]">
          Try “20m review PR #42” for a reminder, or enter text to save a note.
        </div>
      </div>
    </div>
  {/if}
</div>

<div class="rounded-[16px] border border-[#27272A] bg-[#111113] p-4">
  <div class="flex items-center justify-between gap-2 pb-2">
    <span class="text-[13px] font-semibold text-[#FAFAFA]">
      Today's Stream · {recent.length} {recent.length === 1 ? "item" : "items"}
    </span>
    <Button
      variant="outline"
      class="h-8 rounded-full border-[#27272A] bg-[#18181B] px-3.5 text-[12px] font-medium text-[#FAFAFA] hover:bg-[#27272A]"
      onclick={() => onNavigate("notes")}
    >
      Open Notes
    </Button>
  </div>

  {#if recent.length === 0}
    <div class="py-5 text-center text-[12px] text-[#71717A]">
      No recent items yet. Notes and reminders you add will appear here.
    </div>
  {:else}
    <div class="divide-y divide-[#1F1F23]">
      {#each recent as row (row.kind + "-" + row.id)}
        <button
          type="button"
          class="flex w-full items-center gap-2.5 py-2.5 text-left transition-colors hover:opacity-90"
          onclick={() => onNavigate(row.kind === "note" ? "notes" : "reminders")}
        >
          <span
            class={cn(
              "size-1.5 shrink-0 rounded-full",
              row.kind === "reminder" ? "bg-[#F59E0B]" : "bg-[#71717A]",
            )}
          ></span>
          <span class="min-w-0 truncate text-[13px] font-medium text-[#FAFAFA]">{row.label}</span>
          <span
            class={cn(
              "shrink-0 rounded-full border px-2 py-0.5 text-[11px] font-medium",
              row.kind === "reminder"
                ? "border-[#F59E0B]/30 bg-[#422006]/60 text-[#F59E0B]"
                : "border-[#27272A] bg-[#18181B] text-[#A1A1AA]",
            )}
          >
            {row.badge}
          </span>
          <span class="ml-auto shrink-0 text-[12px] text-[#71717A] tabular-nums">{rel(row.ts)}</span>
        </button>
      {/each}
    </div>
  {/if}
</div>
