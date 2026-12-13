<script lang="ts">
  import { onDestroy, onMount, tick } from "svelte";
  import Icon from "./Icon.svelte";
  import { safeInvoke, setFocusGuard } from "../core/tauri";

  export interface NoteItem {
    id: number;
    content: string;
    created_at: number;
    updated_at: number;
  }

  interface Props {
    onFocusChange: (focused: boolean) => void;
    onAskAgent: () => void;
    demoNotes?: NoteItem[] | null;
  }

  let { onFocusChange, onAskAgent, demoNotes = null }: Props = $props();

  // Demo data seeds the panel once; the app leaves it null and loads from SQLite.
  // svelte-ignore state_referenced_locally
  let notes = $state<NoteItem[]>(demoNotes ?? []);
  let editingId = $state<number | null>(null);
  let editDraft = $state("");
  let copiedId = $state<number | "all" | null>(null);

  let editInputEl = $state<HTMLInputElement | null>(null);
  let copyTimer: ReturnType<typeof setTimeout> | null = null;

  onMount(async () => {
    if (demoNotes !== null) return;

    try {
      const list = await safeInvoke<NoteItem[]>("list_notes");
      if (list) notes = list;
    } catch {
      // Fallback outside Tauri
    }
  });

  function formatRelTime(ts: number): string {
    if (!ts) return "now";
    const diff = Math.max(0, Math.floor(Date.now() / 1000) - ts);
    if (diff < 60) return "now";
    if (diff < 3600) return `${Math.floor(diff / 60)}m`;
    if (diff < 86400) return `${Math.floor(diff / 3600)}h`;
    return `${Math.floor(diff / 86400)}d`;
  }

  function handleFocus() {
    onFocusChange(true);
    void setFocusGuard(true);
  }

  function handleBlur() {
    onFocusChange(false);
    void setFocusGuard(false);
  }

  async function startEdit(item: NoteItem) {
    editingId = item.id;
    editDraft = item.content;
    await tick();
    editInputEl?.focus();
  }

  async function commitEdit(id: number) {
    const val = editDraft.trim();
    if (!val) {
      editingId = null;
      handleBlur();
      return;
    }
    try {
      const updated = await safeInvoke<NoteItem>("update_note_item", { id, content: val });
      if (updated) {
        notes = [updated, ...notes.filter((n) => n.id !== id)];
      }
    } catch {
      notes = notes.map((n) => (n.id === id ? { ...n, content: val } : n));
    }
    editingId = null;
    handleBlur();
  }

  function handleEditKey(e: KeyboardEvent, id: number) {
    if (e.key === "Enter") {
      e.preventDefault();
      void commitEdit(id);
    } else if (e.key === "Escape") {
      editingId = null;
      handleBlur();
    }
  }

  async function removeNote(id: number) {
    try {
      await safeInvoke("delete_note_item", { id });
    } catch {
      // Ignore
    }
    notes = notes.filter((n) => n.id !== id);
  }

  async function copyText(text: string, target: number | "all") {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      // Clipboard may be unavailable in headless preview
    }
    copiedId = target;
    if (copyTimer) clearTimeout(copyTimer);
    copyTimer = setTimeout(() => {
      copiedId = null;
    }, 1200);
  }

  onDestroy(() => {
    if (copyTimer) clearTimeout(copyTimer);
    onFocusChange(false);
    void setFocusGuard(false);
  });
</script>

<section class="notes-panel">
  <div class="panel-header">
    <span class="caption">NOTES · {notes.length}</span>
    {#if notes.length > 0}
      <div class="header-actions">
        <button type="button" class="agent-pill" onclick={onAskAgent} title="Dictate note via Voice Agent">
          <Icon name="mic" size={12} />
          <span>Dictate</span>
        </button>
        <button
          type="button"
          class="icon-btn"
          aria-label="Copy all notes"
          title="Copy all notes"
          onclick={() => copyText(notes.map((n) => n.content).join("\n"), "all")}
        >
          <Icon name={copiedId === "all" ? "check" : "copy"} size={12} />
        </button>
      </div>
    {/if}
  </div>

  {#if notes.length === 0}
    <div class="empty-card">
      <span class="empty-hint">No notes yet — ask Agent to jot something down</span>
      <button type="button" class="primary-cta" onclick={onAskAgent}>
        <Icon name="mic" size={12} />
        <span>Dictate Note</span>
      </button>
    </div>
  {:else}
    <div class="notes-list">
      {#each notes as item (item.id)}
        <div class="note-card">
          {#if editingId === item.id}
            <input
              bind:this={editInputEl}
              type="text"
              class="inline-edit"
              bind:value={editDraft}
              onfocus={handleFocus}
              onblur={() => void commitEdit(item.id)}
              onkeydown={(e) => handleEditKey(e, item.id)}
            />
          {:else}
            <button
              type="button"
              class="note-body"
              title="Click to edit typo"
              onclick={() => void startEdit(item)}
            >
              {item.content}
            </button>
          {/if}

          <div class="card-meta">
            <span class="rel-time tnum">{formatRelTime(item.updated_at)}</span>
            <button
              type="button"
              class="row-action"
              aria-label="Copy note"
              onclick={() => copyText(item.content, item.id)}
            >
              <Icon name={copiedId === item.id ? "check" : "copy"} size={12} />
            </button>
            <button
              type="button"
              class="row-action danger"
              aria-label="Delete note"
              onclick={() => void removeNote(item.id)}
            >
              <Icon name="close" size={12} />
            </button>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</section>

<style>
  .notes-panel {
    width: 100%;
    height: 140px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .panel-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 22px;
  }

  .caption {
    font-size: 11px;
    font-weight: 600;
    color: var(--ink-dim);
    letter-spacing: 0.03em;
  }

  .header-actions {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .agent-pill {
    height: 22px;
    padding: 0 8px;
    border-radius: 11px;
    border: 1px solid rgba(10, 132, 255, 0.35);
    background: rgba(10, 132, 255, 0.16);
    color: #64b5ff;
    font-size: 11px;
    font-weight: 600;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    cursor: pointer;
    transition: background 120ms ease, border-color 120ms ease;
  }

  .agent-pill:hover {
    background: rgba(10, 132, 255, 0.26);
    border-color: rgba(10, 132, 255, 0.6);
  }

  .icon-btn {
    width: 22px;
    height: 22px;
    border-radius: 11px;
    border: none;
    background: var(--surface-card);
    color: var(--ink-dim);
    display: grid;
    place-items: center;
    cursor: pointer;
    transition: background 120ms ease, color 120ms ease;
  }

  .icon-btn:hover {
    background: var(--surface-hover);
    color: var(--ink-primary);
  }

  .empty-card {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 12px;
  }

  .empty-hint {
    font-size: 12.5px;
    color: rgba(255, 255, 255, 0.55);
    text-align: center;
  }

  .primary-cta {
    height: 26px;
    padding: 0 12px;
    border-radius: 13px;
    border: none;
    background: var(--accent);
    color: #ffffff;
    font-size: 12px;
    font-weight: 600;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    cursor: pointer;
    transition: filter 120ms ease;
  }

  .primary-cta:hover {
    filter: brightness(1.1);
  }

  .notes-list {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
    scrollbar-width: none;
  }

  .notes-list::-webkit-scrollbar {
    display: none;
  }

  .note-card {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 8px 12px;
    border-radius: 12px;
    background: var(--surface-card);
    flex-shrink: 0;
  }

  .note-body {
    flex: 1;
    min-width: 0;
    border: none;
    background: transparent;
    padding: 0;
    text-align: left;
    color: var(--ink-primary);
    font-family: var(--font-sans);
    font-size: 13px;
    line-height: 1.38;
    cursor: text;
    word-break: break-word;
  }

  .inline-edit {
    flex: 1;
    min-width: 0;
    background: rgba(0, 0, 0, 0.25);
    border: 1px solid var(--accent);
    border-radius: 6px;
    padding: 2px 6px;
    color: var(--ink-primary);
    font-family: var(--font-sans);
    font-size: 13px;
    outline: none;
    user-select: text;
  }

  .card-meta {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .rel-time {
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 500;
    color: var(--ink-faint);
  }

  .row-action {
    width: 20px;
    height: 20px;
    border-radius: 6px;
    border: none;
    background: transparent;
    color: var(--ink-faint);
    display: grid;
    place-items: center;
    cursor: pointer;
    opacity: 0.72;
    transition: background 120ms ease, color 120ms ease, opacity 120ms ease;
  }

  .note-card:hover .row-action {
    opacity: 1;
  }

  .row-action:hover {
    background: var(--surface-hover);
    color: var(--ink-primary);
  }

  .row-action.danger:hover {
    color: var(--danger);
  }
</style>
