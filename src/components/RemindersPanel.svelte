<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "./Icon.svelte";
  import { safeInvoke } from "../core/tauri";

  export interface ReminderItem {
    id: number;
    title: string;
    due_at: number;
    formatted_due: string;
    status: string;
  }

  interface Props {
    reminders: ReminderItem[];
    onRemindersChange: (items: ReminderItem[]) => void;
    onAskAgent: () => void;
  }

  let { reminders, onRemindersChange, onAskAgent }: Props = $props();

  onMount(async () => {
    try {
      const list = await safeInvoke<ReminderItem[]>("list_reminders");
      if (list) onRemindersChange(list);
    } catch {
      // Ignore outside Tauri
    }
  });

  async function dismiss(id: number) {
    try {
      await safeInvoke("dismiss_reminder", { id });
    } catch {
      // Ignore
    }
    onRemindersChange(reminders.filter((r) => r.id !== id));
  }

  function isSoon(dueAt: number): boolean {
    const diff = dueAt - Math.floor(Date.now() / 1000);
    return diff <= 1800;
  }
</script>

<section class="reminders-panel">
  <div class="panel-header">
    <span class="caption">
      {reminders.length > 0 ? `REMINDERS · ${reminders.length} ACTIVE` : "REMINDERS · 0"}
    </span>
    {#if reminders.length > 0}
      <button type="button" class="agent-pill" onclick={onAskAgent} title="Ask Voice Agent to set a reminder">
        <Icon name="mic" size={12} />
        <span>Ask Agent</span>
      </button>
    {/if}
  </div>

  {#if reminders.length === 0}
    <div class="empty-card">
      <span class="empty-hint">No active reminders — tell Agent when to remind you</span>
      <button type="button" class="primary-cta" onclick={onAskAgent}>
        <Icon name="mic" size={12} />
        <span>Say a Reminder</span>
      </button>
    </div>
  {:else}
    <div class="reminder-list">
      {#each reminders as item (item.id)}
        <div class="reminder-row">
          <div class="row-left">
            <span class="due-badge tnum" class:soon={isSoon(item.due_at)}>{item.formatted_due}</span>
            <span class="row-title">{item.title}</span>
          </div>
          <button
            type="button"
            class="done-btn"
            aria-label="Complete reminder"
            title="Mark done"
            onclick={() => dismiss(item.id)}
          >
            <Icon name="check" size={13} />
          </button>
        </div>
      {/each}
    </div>
  {/if}
</section>

<style>
  .reminders-panel {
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

  .reminder-list {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
    scrollbar-width: none;
  }

  .reminder-list::-webkit-scrollbar {
    display: none;
  }

  .reminder-row {
    min-height: 38px;
    padding: 7px 12px;
    border-radius: 12px;
    background: var(--surface-card);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-shrink: 0;
  }

  .row-left {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .due-badge {
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 600;
    color: rgba(255, 255, 255, 0.72);
    background: rgba(255, 255, 255, 0.1);
    padding: 3px 8px;
    border-radius: 7px;
    flex-shrink: 0;
  }

  .due-badge.soon {
    color: #64b5ff;
    background: rgba(10, 132, 255, 0.16);
  }

  .row-title {
    font-size: 13px;
    color: var(--ink-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .done-btn {
    width: 24px;
    height: 24px;
    border-radius: 12px;
    border: none;
    background: rgba(255, 255, 255, 0.08);
    color: var(--ink-dim);
    display: grid;
    place-items: center;
    cursor: pointer;
    flex-shrink: 0;
    transition: background 120ms ease, color 120ms ease;
  }

  .done-btn:hover {
    background: rgba(48, 209, 88, 0.22);
    color: var(--success);
  }
</style>
