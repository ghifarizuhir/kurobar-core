<script lang="ts">
  import { onMount } from "svelte";
  import { Icon, safeListen } from "kurobar-ui";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import * as Card from "$lib/components/ui/card/index.js";
  import { Input } from "$lib/components/ui/input/index.js";
  import { Kbd } from "$lib/components/ui/kbd/index.js";
  import { Separator } from "$lib/components/ui/separator/index.js";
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
      last = { ...last, snoozed: true, meta: `${last.meta} · snoozed 10 min` };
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

<div class="mb-4">
  <h1 class="m-0 text-2xl font-semibold tracking-[-0.02em]">Console</h1>
  <p class="mt-1 text-[13px] text-muted-foreground">Add a note or reminder from one line.</p>
</div>

<form class="mb-4 flex items-center gap-2" onsubmit={submit}>
  <Input
    bind:ref={inputEl}
    bind:value={input}
    class="flex-1"
    placeholder="Add a note or reminder, e.g. 20 min review"
    aria-label="Note or reminder"
    disabled={busy}
  />
  <Kbd>&#8984;K</Kbd>
  <Button type="submit" size="sm" class="text-xs" disabled={busy || !input.trim()}>
    {busy ? "Adding…" : "Add"}
  </Button>
</form>

{#if error}
  <p class="mb-3 text-xs text-destructive">{error}</p>
{/if}

{#if last}
  <Card.Root class="mb-4 gap-0 py-0">
    <Card.Header class="flex flex-row items-center justify-between px-3.5 py-2.5">
      <Card.Title class="text-[11px] font-normal text-muted-foreground">Last result</Card.Title>
      <Badge
        variant="outline"
        class={cn(
          "px-2 text-[11px] font-semibold tracking-wide",
          last.kind === "reminder"
            ? "border-warning/30 bg-warning/15 text-warning"
            : "border-success/30 bg-success/15 text-success",
        )}
      >
        {last.kind === "reminder" ? "Scheduled" : "Saved"}
      </Badge>
    </Card.Header>
    <Separator />
    <Card.Content class="px-3.5 py-3">
      <div class="flex items-start gap-3 rounded-lg border border-border bg-secondary p-3">
        <span
          class={cn(
            "inline-flex size-8 shrink-0 items-center justify-center rounded-lg border",
            last.kind === "reminder"
              ? "border-warning/35 bg-warning/10 text-warning"
              : "border-border bg-card text-muted-foreground",
          )}
        >
          <Icon name={last.kind === "reminder" ? "bell-reminder" : "notes"} size={15} />
        </span>
        <div class="min-w-0">
          <div class="text-[13px] font-semibold">{last.title}</div>
          <div class="mt-0.5 text-[11px] text-muted-foreground">{last.meta}</div>
        </div>
      </div>
      <div class="mt-2.5 flex flex-wrap gap-1.5">
        {#if last.kind === "reminder" && !last.snoozed}
          <Button
            variant="outline"
            size="sm"
            class="h-7 px-2.5 text-xs"
            onclick={() => void snooze()}
          >
            Snooze 10 min
          </Button>
        {/if}
        <Button variant="outline" size="sm" class="h-7 px-2.5 text-xs" onclick={edit}>
          Edit
        </Button>
        <Button
          variant="outline"
          size="sm"
          class="h-7 px-2.5 text-xs"
          onclick={() => void complete()}
        >
          {last.kind === "reminder" ? "Done" : "Delete"}
        </Button>
      </div>
    </Card.Content>
  </Card.Root>
{:else}
  <Card.Root class="mb-4 gap-0 py-0">
    <Card.Content class="px-3.5 py-3">
      <div class="flex items-start gap-3 rounded-lg border border-border bg-secondary p-3">
        <span class="inline-flex size-8 shrink-0 items-center justify-center rounded-lg border border-border bg-card text-muted-foreground">
          <Icon name="sparkles-ai" size={15} />
        </span>
        <div class="min-w-0">
          <div class="text-[13px] font-semibold">Nothing added yet</div>
          <div class="mt-0.5 text-[11px] text-muted-foreground">
            Try “20 min review” to set a reminder, or enter a note to save it.
          </div>
        </div>
      </div>
    </Card.Content>
  </Card.Root>
{/if}

<Card.Root class="gap-0 py-0">
  <Card.Header class="flex flex-row items-center justify-between px-3.5 py-2.5">
    <Card.Title class="text-[11px] font-normal text-muted-foreground">Recent</Card.Title>
    <Button
      variant="outline"
      size="sm"
      class="h-7 px-2.5 text-xs"
      onclick={() => onNavigate("notes")}
    >
      Open Notes
    </Button>
  </Card.Header>
  <Separator />
  {#if recent.length === 0}
    <Card.Content class="px-3.5 py-6 text-center text-xs text-muted-foreground">
      No recent items yet. Notes and reminders you add will appear here.
    </Card.Content>
  {:else}
    <Card.Content class="gap-0 px-0">
      {#each recent as row (row.kind + "-" + row.id)}
        <button
          type="button"
          class="flex w-full items-center gap-2.5 border-t border-border px-3.5 py-2.5 text-left first:border-t-0 hover:bg-card"
          onclick={() => onNavigate(row.kind === "note" ? "notes" : "reminders")}
        >
          <span class="inline-flex size-6 shrink-0 items-center justify-center rounded-md border border-border bg-card text-muted-foreground">
            <Icon name={row.kind === "note" ? "notes" : "bell-reminder"} size={12} />
          </span>
          <span class="min-w-0 flex-1 truncate text-xs">{row.label}</span>
          <span class="shrink-0 text-[11px] text-muted-foreground">{rel(row.ts)}</span>
        </button>
      {/each}
    </Card.Content>
  {/if}
</Card.Root>
