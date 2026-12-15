<script lang="ts">
  import { onMount } from "svelte";
  import { Icon, safeListen } from "kurobar-ui";
  import { Badge } from "$lib/components/ui/badge/index.js";
  import { Button } from "$lib/components/ui/button/index.js";
  import * as Card from "$lib/components/ui/card/index.js";
  import { Input } from "$lib/components/ui/input/index.js";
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

<div class="mb-4">
  <h1 class="m-0 text-2xl font-semibold tracking-[-0.02em]">Reminders</h1>
  <p class="mt-1 text-[11px] text-muted-foreground">{activeCount} active · soonest first</p>
</div>

<form class="mb-4 flex gap-2" onsubmit={add}>
  <Input
    bind:value={input}
    class="flex-1"
    placeholder="e.g. 20 min review"
    aria-label="New reminder"
    disabled={busy}
  />
  <Button type="submit" size="sm" class="text-xs" disabled={busy || !input.trim()}>
    {busy ? "Adding…" : "Add"}
  </Button>
</form>

{#if error}
  <p class="mb-3 text-xs text-destructive">{error}</p>
{/if}

{#if loading}
  <div class="py-6 text-center text-xs text-muted-foreground">Loading reminders…</div>
{:else if groups.length === 0}
  <Card.Root class="gap-0 py-0">
    <Card.Content class="px-3.5 py-6 text-center text-xs text-muted-foreground">
      No reminders yet. Add one above, for example “20 min review”.
    </Card.Content>
  </Card.Root>
{:else}
  {#each groups as group (group.label)}
    <section class="mb-4 last:mb-0">
      <div class="px-0.5 pb-1.5 text-[11px] text-muted-foreground">
        {group.label} · {group.items.length}
      </div>
      {#each group.items as reminder (reminder.id)}
        <div class="mb-1.5 flex items-center gap-2.5 rounded-lg border border-border bg-card px-3 py-2.5 last:mb-0">
          <span class="inline-flex size-7 shrink-0 items-center justify-center rounded-lg border border-warning/35 bg-warning/10 text-warning">
            <Icon name="bell-reminder" size={13} />
          </span>
          <span class="min-w-0 flex-1 truncate text-xs">{reminder.title}</span>
          {#if reminder.status === "due"}
            <Badge
              variant="outline"
              class="border-warning/30 bg-warning/15 px-2 text-[10px] font-semibold tracking-wide text-warning"
            >
              Due
            </Badge>
          {:else}
            <Badge
              variant="outline"
              class="border-border bg-secondary px-2 text-[10px] font-semibold tracking-wide text-muted-foreground"
            >
              Scheduled
            </Badge>
          {/if}
          <span class="shrink-0 text-[11px] text-muted-foreground">{dueLabel(reminder)}</span>
          <Button
            variant="outline"
            size="sm"
            class="h-7 px-2.5 text-xs"
            onclick={() => void snooze(reminder)}
          >
            +10 min
          </Button>
          <Button
            variant="outline"
            size="sm"
            class="h-7 px-2.5 text-xs"
            onclick={() => void complete(reminder)}
          >
            Done
          </Button>
        </div>
      {/each}
    </section>
  {/each}
{/if}
