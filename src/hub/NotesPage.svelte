<script lang="ts">
  import { onMount } from "svelte";
  import { Icon, safeListen } from "kurobar-ui";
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

<div class="hub-head-row">
  <div class="hub-page-head" style="margin-bottom:0">
    <h1 class="hub-page-title">Notes</h1>
    <p class="hub-page-meta">
      {notes.length} note{notes.length === 1 ? "" : "s"} · recently updated first
    </p>
  </div>
  <div class="hub-head-actions">
    {#if copied}<span class="hub-saved">Copied</span>{/if}
    <button type="button" class="hub-btn" onclick={startNew}>
      <Icon name="plus" size={12} /> New note
    </button>
  </div>
</div>

{#if error}
  <p class="hub-error">{error}</p>
{/if}

{#if loading}
  <div class="hub-empty">Loading notes…</div>
{:else}
  <div class="hub-notes-layout">
    <div class="hub-note-list">
      <div class="hub-note-list-head">
        <input class="hub-search" bind:value={query} placeholder="Search notes" aria-label="Search notes" />
      </div>
      {#if filtered.length === 0}
        <div class="hub-empty">{notes.length === 0 ? "No notes yet." : "No matching notes."}</div>
      {:else}
        {#each filtered as note (note.id)}
          <button
            type="button"
            class="hub-note-row"
            class:selected={note.id === selectedId && !composing}
            onclick={() => select(note)}
          >
            <div class="hub-note-row-title">{firstLine(note.content)}</div>
            <div class="hub-note-row-meta">{formatRelTime(note.updated_at)}</div>
          </button>
        {/each}
      {/if}
    </div>

    <div class="hub-note-detail">
      {#if editing}
        <div class="hub-note-detail-head">
          <span class="hub-note-detail-meta">{composing ? "New note" : "Editing"}</span>
          <span class="hub-badge muted">Draft</span>
        </div>
        <textarea
          class="hub-note-body"
          bind:value={draft}
          placeholder="Write a note…"
          aria-label="Note content"
        ></textarea>
        <div class="hub-note-actions">
          <button type="button" class="hub-btn hub-btn-sm" onclick={cancel}>Cancel</button>
          <button type="button" class="hub-btn-primary hub-btn-sm" onclick={() => void save()}>
            Save
          </button>
        </div>
      {:else if selected}
        <div class="hub-note-detail-head">
          <span class="hub-note-detail-meta">
            Updated {formatRelTime(selected.updated_at)}
          </span>
          <div class="hub-note-actions">
            <button type="button" class="hub-btn hub-btn-sm" onclick={() => void copy()}>
              <Icon name="copy" size={11} /> Copy
            </button>
            <button type="button" class="hub-btn hub-btn-sm" onclick={startEdit}>Edit</button>
            <button type="button" class="hub-btn hub-btn-sm" onclick={() => void remove()}>
              Delete
            </button>
          </div>
        </div>
        <div class="hub-note-text">{selected.content}</div>
      {:else}
        <div class="hub-empty">
          Select a note, or start a new one.<br />
          <button type="button" class="hub-btn hub-btn-sm" style="margin-top:10px" onclick={startNew}>
            <Icon name="plus" size={11} /> New note
          </button>
        </div>
      {/if}
    </div>
  </div>
{/if}
