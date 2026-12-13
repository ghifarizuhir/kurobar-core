<script lang="ts">
  import { onMount } from "svelte";
  import { Icon, safeListen } from "kurobar-ui";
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
    snoozed?: boolean;
  }

  interface RecentRow {
    kind: "reminder" | "note";
    id: number;
    label: string;
    ts: number;
  }

  let input = $state("");
  let busy = $state(false);
  let error = $state("");
  let last = $state<LastAction | null>(null);
  let recent = $state<RecentRow[]>([]);
  let inputEl: HTMLInputElement | null = $state(null);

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
        })),
        ...reminders
          .filter((reminder) => reminder.status !== "dismissed")
          .map((reminder) => ({
            kind: "reminder" as const,
            id: reminder.id,
            label: reminder.title,
            ts: reminder.due_at,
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
          meta: `Saved as note · ${formatClock(note.created_at)}`,
        };
        input = "";
        await loadRecent();
        return;
      }

      const created = await createReminder(value);
      last = {
        kind: "reminder",
        id: created.id,
        title: preview.title,
        meta: `${preview.formatted_due} · ${rel(preview.due_at)}`,
      };
      input = "";
      await loadRecent();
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
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  function edit() {
    if (!last) return;
    input = last.title;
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

<div class="hub-page-head">
  <h1 class="hub-page-title">Console</h1>
  <p class="hub-page-desc">One intent in. One clear result out.</p>
</div>

<form class="hub-intent" onsubmit={submit}>
  <input
    bind:this={inputEl}
    bind:value={input}
    class="hub-input"
    placeholder={'Type a command — "20m jemur cucian"'}
    aria-label="Intent"
    disabled={busy}
  />
  <span class="hub-kbd">&#8984;K</span>
  <button type="submit" class="hub-btn-primary" disabled={busy || !input.trim()}>
    {busy ? "Routing…" : "Run"}
  </button>
</form>

{#if error}
  <p class="hub-error">{error}</p>
{/if}

{#if last}
  <div class="hub-card" style="margin-bottom:16px">
    <div class="hub-card-head">
      <span>Last action</span>
      <span class:amber={last.kind === "reminder"} class:success={last.kind === "note"} class="hub-badge">
        {last.kind === "reminder" ? "Scheduled" : "Saved"}
      </span>
    </div>
    <div class="hub-card-body">
      <div class="hub-result-panel">
        <span class="hub-icon-tile" class:neutral={last.kind === "note"}>
          <Icon name={last.kind === "reminder" ? "bell-reminder" : "notes"} size={15} />
        </span>
        <div>
          <div class="hub-result-title">{last.title}</div>
          <div class="hub-result-meta">{last.meta}</div>
        </div>
      </div>
      <div class="hub-result-actions">
        {#if last.kind === "reminder" && !last.snoozed}
          <button type="button" class="hub-btn hub-btn-sm" onclick={() => void snooze()}>
            Snooze 10m
          </button>
        {/if}
        <button type="button" class="hub-btn hub-btn-sm" onclick={edit}>Edit</button>
        <button type="button" class="hub-btn hub-btn-sm" onclick={() => void complete()}>
          Done
        </button>
        <button type="button" class="hub-btn hub-btn-sm" onclick={() => void complete()}>
          Undo
        </button>
      </div>
    </div>
  </div>
{:else}
  <div class="hub-card" style="margin-bottom:16px">
    <div class="hub-card-body">
      <div class="hub-result-panel">
        <span class="hub-icon-tile neutral"><Icon name="sparkles-ai" size={15} /></span>
        <div>
          <div class="hub-result-title">No action yet</div>
          <div class="hub-result-meta">
            Try “20m jemur cucian” for a reminder, or anything else to save a note.
          </div>
        </div>
      </div>
    </div>
  </div>
{/if}

<div class="hub-card">
  <div class="hub-card-head">
    <span>Recent</span>
    <button type="button" class="hub-btn hub-btn-sm" onclick={() => onNavigate("notes")}>
      View all
    </button>
  </div>
  {#if recent.length === 0}
    <div class="hub-empty">Nothing here yet. Your first intent lands here.</div>
  {:else}
    {#each recent as row (row.kind + "-" + row.id)}
      <button
        type="button"
        class="hub-recent-row"
        onclick={() => onNavigate(row.kind === "note" ? "notes" : "reminders")}
      >
        <span class="hub-icon-tile neutral" style="width:24px;height:24px;border-radius:6px">
          <Icon name={row.kind === "note" ? "notes" : "bell-reminder"} size={12} />
        </span>
        <span class="hub-recent-text">{row.label}</span>
        <span class="hub-recent-time">{rel(row.ts)}</span>
      </button>
    {/each}
  {/if}
</div>
