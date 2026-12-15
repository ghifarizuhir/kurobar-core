<script lang="ts">
  import { onMount } from "svelte";
  import { Icon, safeListen } from "kurobar-ui";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import * as Card from "$lib/components/ui/card/index.js";
  import { Input } from "$lib/components/ui/input/index.js";
  import { Textarea } from "$lib/components/ui/textarea/index.js";
  import { cn } from "$lib/utils.js";
  import type { HubNoteItem } from "./types";
  import { createNote, fetchNotes, formatRelTime, removeNote, renameNote } from "./api";

  let notes = $state<HubNoteItem[]>([]);
  let query = $state("");
  let selectedId = $state<number | null>(null);
  let draft = $state("");
  let editing = $state(false);
  let composing = $state(false);
  let error = $state("");
  let copied = $state(false);
  let loading = $state(true);

  let filtered = $derived(
    notes.filter((note) =>
      note.content.toLowerCase().includes(query.trim().toLowerCase())
    )
  );
  let selected = $derived(notes.find((note) => note.id === selectedId) ?? null);

  function firstLine(text: string): string {
    return text.split("\n")[0]?.slice(0, 72) || "Untitled";
  }

  async function load(preserve?: number | null) {
    try {
      notes = await fetchNotes();
      const target = preserve !== undefined ? preserve : selectedId;
      if (target && notes.some((note) => note.id === target)) {
        selectedId = target;
      } else {
        selectedId = notes[0]?.id ?? null;
      }
      const current = notes.find((note) => note.id === selectedId);
      draft = current?.content ?? "";
      editing = false;
      composing = false;
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void load();
    let unlisten: (() => void) | undefined;
    void (async () => {
      unlisten = await safeListen("sync-updated", () => {
        if (!editing && !composing) void load();
      });
    })();
    return () => unlisten?.();
  });

  function select(note: HubNoteItem) {
    selectedId = note.id;
    draft = note.content;
    editing = false;
    composing = false;
    copied = false;
  }

  function startNew() {
    composing = true;
    editing = true;
    selectedId = null;
    draft = "";
    error = "";
  }

  function startEdit() {
    if (!selected) return;
    draft = selected.content;
    editing = true;
    composing = false;
  }

  function cancel() {
    editing = false;
    composing = false;
    draft = selected?.content ?? "";
  }

  async function save() {
    const value = draft.trim();
    if (!value) {
      error = "Enter some text for the note.";
      return;
    }
    error = "";
    try {
      if (composing) {
        const created = await createNote(value);
        await load(created.id);
        selectedId = created.id;
      } else if (selected) {
        await renameNote(selected.id, value);
        await load(selected.id);
      }
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function remove() {
    if (!selected) return;
    try {
      await removeNote(selected.id);
      selectedId = null;
      await load(null);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function copy() {
    const text = selected?.content ?? draft;
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      copied = true;
      setTimeout(() => (copied = false), 1200);
    } catch {
      error = "Couldn't copy the note. Check clipboard permissions and try again.";
    }
  }
</script>

<div class="mb-4 flex items-start justify-between gap-4">
  <div>
    <h1 class="m-0 text-2xl font-semibold tracking-[-0.02em]">Notes</h1>
    <p class="mt-1 text-[11px] text-muted-foreground">
      {notes.length} note{notes.length === 1 ? "" : "s"} · recently updated first
    </p>
  </div>
  <div class="flex items-center gap-2">
    {#if copied}<span class="text-xs text-success">Copied</span>{/if}
    <Button variant="outline" size="sm" class="text-xs [&_svg]:size-3!" onclick={startNew}>
      <Icon name="plus" size={12} /> New note
    </Button>
  </div>
</div>

{#if error}
  <p class="mb-3 text-xs text-destructive">{error}</p>
{/if}

{#if loading}
  <div class="py-6 text-center text-xs text-muted-foreground">Loading notes…</div>
{:else}
  <div class="grid grid-cols-[292px_minmax(0,1fr)] items-start gap-4">
    <Card.Root class="gap-0 overflow-hidden bg-background py-0">
      <div class="border-b border-border p-2.5">
        <Input
          bind:value={query}
          class="h-8 text-xs"
          placeholder="Search notes"
          aria-label="Search notes"
        />
      </div>
      {#if filtered.length === 0}
        <div class="px-3.5 py-6 text-center text-xs text-muted-foreground">
          {notes.length === 0 ? "No notes yet." : "No matching notes."}
        </div>
      {:else}
        <div class="flex flex-col">
          {#each filtered as note (note.id)}
            <button
              type="button"
              class={cn(
                "block w-full border-t border-border px-3 py-2.5 text-left first:border-t-0",
                note.id === selectedId && !composing ? "bg-secondary" : "hover:bg-card",
              )}
              onclick={() => select(note)}
            >
              <div class="truncate text-xs font-semibold">{firstLine(note.content)}</div>
              <div class="mt-0.5 text-[10px] text-muted-foreground">
                {formatRelTime(note.updated_at)}
              </div>
            </button>
          {/each}
        </div>
      {/if}
    </Card.Root>

    <Card.Root class="min-h-[360px] gap-3 bg-background px-3.5 py-3.5">
      {#if editing}
        <div class="flex items-center justify-between gap-2">
          <span class="text-[11px] text-muted-foreground">
            {composing ? "New note" : "Editing"}
          </span>
          <Badge
            variant="outline"
            class="border-border bg-secondary px-2 text-[10px] font-semibold tracking-wide text-muted-foreground"
          >
            Draft
          </Badge>
        </div>
        <Textarea
          class="min-h-[220px] flex-1 resize-none text-[13px] leading-relaxed"
          bind:value={draft}
          placeholder="Write a note…"
          aria-label="Note content"
        ></Textarea>
        <div class="flex justify-end gap-1.5">
          <Button variant="outline" size="sm" class="h-7 px-2.5 text-xs" onclick={cancel}>
            Cancel
          </Button>
          <Button size="sm" class="h-7 px-2.5 text-xs font-semibold" onclick={() => void save()}>
            Save
          </Button>
        </div>
      {:else if selected}
        <div class="flex items-center justify-between gap-2">
          <span class="text-[11px] text-muted-foreground">
            Updated {formatRelTime(selected.updated_at)}
          </span>
          <div class="flex justify-end gap-1.5">
            <Button
              variant="outline"
              size="sm"
              class="h-7 px-2.5 text-xs [&_svg]:size-3!"
              onclick={() => void copy()}
            >
              <Icon name="copy" size={11} /> Copy
            </Button>
            <Button variant="outline" size="sm" class="h-7 px-2.5 text-xs" onclick={startEdit}>
              Edit
            </Button>
            <Button
              variant="outline"
              size="sm"
              class="h-7 px-2.5 text-xs"
              onclick={() => void remove()}
            >
              Delete
            </Button>
          </div>
        </div>
        <div class="flex-1 text-[13px] leading-[1.6] whitespace-pre-wrap">{selected.content}</div>
      {:else}
        <div class="flex flex-1 flex-col items-center justify-center px-3.5 py-6 text-center text-xs text-muted-foreground">
          Select a note, or start a new one.<br />
          <Button
            variant="outline"
            size="sm"
            class="mt-2.5 h-7 px-2.5 text-xs [&_svg]:size-3!"
            onclick={startNew}
          >
            <Icon name="plus" size={11} /> New note
          </Button>
        </div>
      {/if}
    </Card.Root>
  </div>
{/if}
