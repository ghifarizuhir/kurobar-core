<script lang="ts">
  import { onMount } from "svelte";
  import { Icon, safeListen } from "kurobar-ui";
  import type { HubReminderItem } from "./types";
  import {
    createReminder,
    dismissReminder,
    fetchReminders,
    formatClock,
    snoozeReminder,
  } from "./api";

  let reminders = $state<HubReminderItem[]>([]);
  let input = $state("");
  let busy = $state(false);
  let error = $state("");
  let loading = $state(true);

  interface Group {
    label: string;
    items: HubReminderItem[];
  }

  let groups = $derived.by(() => {
    const now = new Date();
    const startToday =
      new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime() / 1000;
    const startTomorrow = startToday + 86400;
    const startLater = startTomorrow + 86400;
    const buckets: Group[] = [
      { label: "Overdue", items: [] },
      { label: "Today", items: [] },
      { label: "Tomorrow", items: [] },
      { label: "Later", items: [] },
    ];
    for (const reminder of reminders) {
      if (reminder.status === "dismissed") continue;
      if (reminder.due_at < startToday + (now.getHours() * 3600 + now.getMinutes() * 60)) {
        buckets[0].items.push(reminder);
      } else if (reminder.due_at < startTomorrow) {
        buckets[1].items.push(reminder);
      } else if (reminder.due_at < startLater) {
        buckets[2].items.push(reminder);
      } else {
        buckets[3].items.push(reminder);
      }
    }
    for (const bucket of buckets) {
      bucket.items.sort((a, b) => a.due_at - b.due_at);
    }
    return buckets.filter((bucket) => bucket.items.length > 0);
  });

  let activeCount = $derived(
    reminders.filter((reminder) => reminder.status !== "dismissed").length
  );

  async function load() {
    try {
      reminders = await fetchReminders();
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
        void load();
      });
    })();
    return () => unlisten?.();
  });

  async function add(event: SubmitEvent) {
    event.preventDefault();
    const value = input.trim();
    if (!value || busy) return;
    busy = true;
    error = "";
    try {
      await createReminder(value);
      input = "";
      await load();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  async function snooze(reminder: HubReminderItem) {
    try {
      await snoozeReminder(reminder.id);
      await load();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function complete(reminder: HubReminderItem) {
    try {
      await dismissReminder(reminder.id);
      await load();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  function dueLabel(reminder: HubReminderItem): string {
    return reminder.formatted_due || formatClock(reminder.due_at);
  }
</script>

<div class="hub-page-head">
  <h1 class="hub-page-title">Reminders</h1>
  <p class="hub-page-meta">{activeCount} active · soonest first</p>
</div>

<form class="hub-add-row" onsubmit={add}>
  <input
    bind:value={input}
    class="hub-input"
    placeholder="e.g. 20 min review"
    aria-label="New reminder"
    disabled={busy}
  />
  <button type="submit" class="hub-btn-primary" disabled={busy || !input.trim()}>
    {busy ? "Adding…" : "Add"}
  </button>
</form>

{#if error}
  <p class="hub-error">{error}</p>
{/if}

{#if loading}
  <div class="hub-empty">Loading reminders…</div>
{:else if groups.length === 0}
  <div class="hub-card">
    <div class="hub-empty">
      No reminders yet. Add one above, for example “20 min review”.
    </div>
  </div>
{:else}
  {#each groups as group (group.label)}
    <section class="hub-group">
      <div class="hub-group-title">{group.label} · {group.items.length}</div>
      {#each group.items as reminder (reminder.id)}
        <div class="hub-reminder-row">
          <span class="hub-icon-tile" style="width:28px;height:28px;border-radius:7px">
            <Icon name="bell-reminder" size={13} />
          </span>
          <span class="hub-reminder-title">{reminder.title}</span>
          {#if reminder.status === "due"}
            <span class="hub-badge amber">Due</span>
          {:else}
            <span class="hub-badge muted">Scheduled</span>
          {/if}
          <span class="hub-reminder-due">{dueLabel(reminder)}</span>
          <button type="button" class="hub-btn hub-btn-sm" onclick={() => void snooze(reminder)}>
            +10 min
          </button>
          <button type="button" class="hub-btn hub-btn-sm" onclick={() => void complete(reminder)}>
            Done
          </button>
        </div>
      {/each}
    </section>
  {/each}
{/if}
