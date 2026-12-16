<script lang="ts">
  import { onMount } from "svelte";
  import { safeListen } from "kurobar-ui";
  import { Button } from "$lib/components/ui/button/index.js";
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
      note.content.toLowerCase().includes(query.trim().toLowerCase()),
    ),
  );
  let selected = $derived(notes.find((note) => note.id === selectedId) ?? null);

  let activeWordCount = $derived.by(() => {
    const text = editing ? draft : (selected?.content ?? "");
    const trimmed = text.trim();
    return trimmed ? trimmed.split(/\s+/).length : 0;
  });

  function notifyHubRefresh() {
    window.dispatchEvent(new CustomEvent("kurobar:hub-refresh"));
  }

  function firstLine(text: string): string {
    return text.split("\n")[0]?.slice(0, 72) || "Untitled";
  }

  function bodyPreview(text: string): string {
    const lines = text.split("\n").slice(1).join(" ").trim();
    return lines || "No additional text";
  }

  function noteBody(text: string): string {
    const idx = text.indexOf("\n");
    return idx === -1 ? "" : text.slice(idx + 1).replace(/^\n+/, "");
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
      notifyHubRefresh();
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
      notifyHubRefresh();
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
      setTimeout(() => (copied = false), 1400);
    } catch {
      error = "Couldn't copy the note. Check clipboard permissions and try again.";
    }
  }
</script>

{#if loading}
  <div class="flex h-full items-center justify-center text-xs text-[#71717A]">Loading notes…</div>
{:else}
  <div class="flex h-full bg-[#09090B]">
    <div class="flex w-[272px] shrink-0 flex-col border-r border-[#1F1F23] bg-[#0B0B0D] p-4">
      <div class="flex items-start justify-between gap-2">
        <div>
          <h1 class="m-0 text-[22px] font-bold tracking-[-0.02em] text-[#FAFAFA]">Notes</h1>
          <p class="mt-0.5 text-[12px] text-[#71717A]">
            {notes.length} note{notes.length === 1 ? "" : "s"} · newest first
          </p>
        </div>
        <Button
          type="button"
          class="h-8 rounded-full bg-[#FAFAFA] px-3.5 text-[12px] font-semibold text-[#09090B] hover:bg-white"
          onclick={startNew}
        >
          + New
        </Button>
      </div>

      <input
        bind:value={query}
        type="search"
        class="mt-3 h-9 w-full rounded-full border border-[#27272A] bg-[#141417] px-3.5 text-[12px] text-[#FAFAFA] placeholder:text-[#71717A] focus:border-[#3F3F46] focus:outline-none"
        placeholder="Search notes..."
        aria-label="Search notes"
      />

      {#if filtered.length === 0}
        <div class="py-8 text-center text-[12px] text-[#71717A]">
          {notes.length === 0 ? "No notes yet." : "No matching notes."}
        </div>
      {:else}
        <div class="mt-3 flex-1 space-y-1.5 overflow-y-auto pr-0.5">
          {#each filtered as note (note.id)}
            <button
              type="button"
              class={cn(
                "block w-full rounded-[12px] border p-3 text-left transition-colors",
                note.id === selectedId && !composing
                  ? "border-[#3F3F46] bg-[#18181B]"
                  : "border-transparent hover:bg-[#141417]",
              )}
              onclick={() => select(note)}
            >
              <div class="truncate text-[13px] font-semibold text-[#FAFAFA]">
                {firstLine(note.content)}
              </div>
              <div class="mt-0.5 truncate text-[12px] text-[#A1A1AA]">
                {bodyPreview(note.content)}
              </div>
              <div class="mt-1 text-[11px] text-[#71717A]">
                {formatRelTime(note.updated_at)}
              </div>
            </button>
          {/each}
        </div>
      {/if}
    </div>

    <div class="flex min-w-0 flex-1 flex-col bg-[#09090B]">
      <div class="flex h-13 shrink-0 items-center justify-between border-b border-[#1F1F23] px-6">
        <div class="flex items-center gap-2 text-[12px] text-[#A1A1AA]">
          <span
            class={cn(
              "size-1.5 rounded-full",
              editing ? "bg-[#F59E0B]" : "bg-[#10B981]",
            )}
          ></span>
          <span>
            {#if composing}
              New draft
            {:else if editing}
              Editing
            {:else if copied}
              Copied to clipboard
            {:else if selected}
              Saved
            {:else}
              No selection
            {/if}
          </span>
        </div>

        <div class="flex items-center gap-2">
          {#if editing}
            <Button
              variant="outline"
              class="h-8 rounded-full border-[#27272A] bg-[#18181B] px-3.5 text-[12px] font-medium text-[#FAFAFA] hover:bg-[#27272A]"
              onclick={cancel}
            >
              Cancel
            </Button>
            <Button
              class="h-8 rounded-full bg-[#FAFAFA] px-4 text-[12px] font-semibold text-[#09090B] hover:bg-white"
              onclick={() => void save()}
            >
              Save
            </Button>
          {:else if selected}
            <Button
              variant="outline"
              class="h-8 rounded-full border-[#27272A] bg-[#18181B] px-3.5 text-[12px] font-medium text-[#FAFAFA] hover:bg-[#27272A]"
              onclick={() => void copy()}
            >
              {copied ? "Copied" : "Copy"}
            </Button>
            <Button
              variant="outline"
              class="h-8 rounded-full border-[#27272A] bg-[#18181B] px-3.5 text-[12px] font-medium text-[#FAFAFA] hover:bg-[#27272A]"
              onclick={startEdit}
            >
              Edit
            </Button>
            <Button
              variant="outline"
              class="h-8 rounded-full border-[#27272A] bg-[#18181B] px-3.5 text-[12px] font-medium text-[#FAFAFA] hover:bg-[#27272A]"
              onclick={() => void remove()}
            >
              Delete
            </Button>
          {/if}
        </div>
      </div>

      {#if error}
        <p class="border-b border-[#1F1F23] bg-destructive/10 px-6 py-2 text-xs text-destructive">
          {error}
        </p>
      {/if}

      <div class="min-h-0 flex-1 overflow-y-auto px-7 py-6">
        {#if editing}
          <textarea
            class="h-full min-h-[320px] w-full resize-none bg-transparent text-[14px] leading-[1.65] text-[#FAFAFA] placeholder:text-[#71717A] focus:outline-none"
            bind:value={draft}
            placeholder="Write a note…"
            aria-label="Note content"
          ></textarea>
        {:else if selected}
          <h2 class="m-0 text-[22px] font-bold tracking-[-0.02em] text-[#FAFAFA]">
            {firstLine(selected.content)}
          </h2>
          {#if noteBody(selected.content)}
            <div class="mt-3 text-[14px] leading-[1.65] whitespace-pre-wrap text-[#D4D4D8]">
              {noteBody(selected.content)}
            </div>
          {/if}
        {:else}
          <div class="flex h-full flex-col items-center justify-center text-center text-[13px] text-[#71717A]">
            <p class="m-0">Select a note, or create a new one.</p>
            <Button
              class="mt-3 h-8 rounded-full bg-[#FAFAFA] px-4 text-[12px] font-semibold text-[#09090B] hover:bg-white"
              onclick={startNew}
            >
              + New Note
            </Button>
          </div>
        {/if}
      </div>

      <div class="flex h-10 shrink-0 items-center justify-between border-t border-[#1F1F23] px-6 text-[11px] text-[#71717A]">
        <span>
          {#if editing}
            {composing ? "New note" : "Editing"}
          {:else if selected}
            Updated {formatRelTime(selected.updated_at)}
          {:else}
            —
          {/if}
        </span>
        <span class="tabular-nums">{activeWordCount} {activeWordCount === 1 ? "word" : "words"}</span>
      </div>
    </div>
  </div>
{/if}
