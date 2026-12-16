<script lang="ts">
  import { onMount } from "svelte";
  import { Icon, safeListen } from "kurobar-ui";
  import { Button } from "$lib/components/ui/button/index.js";
  import { cn } from "$lib/utils.js";
  import type { HubReminderItem } from "./types";
  import {
    createReminder,
    dismissReminder,
    fetchReminders,
    formatClock,
    formatRelTime,
    snoozeReminder,
  } from "./api";

  type FilterTab = "active" | "completed";

  let reminders = $state<HubReminderItem[]>([]);
  let input = $state("");
  let busy = $state(false);
  let error = $state("");
  let loading = $state(true);
  let tab = $state<FilterTab>("active");

  let activeList = $derived(
    reminders
      .filter((r) => r.status !== "dismissed")
      .sort((a, b) => a.due_at - b.due_at),
  );
  let completedList = $derived(
    reminders
      .filter((r) => r.status === "dismissed")
      .sort((a, b) => b.due_at - a.due_at),
  );

  let dueSoonItems = $derived.by(() => {
    const soonThreshold = Date.now() / 1000 + 2 * 3600;
    return activeList.filter((r) => r.status === "due" || r.due_at <= soonThreshold);
  });

  let scheduledItems = $derived.by(() => {
    const soonThreshold = Date.now() / 1000 + 2 * 3600;
    return activeList.filter((r) => r.status !== "due" && r.due_at > soonThreshold);
  });

  function notifyHubRefresh() {
    window.dispatchEvent(new CustomEvent("kurobar:hub-refresh"));
  }

  function relDue(ts: number): string {
    const now = Date.now() / 1000;
    const diff = Math.floor(ts - now);
    if (diff <= 0) return formatRelTime(ts);
    if (diff < 3600) return `in ${Math.max(1, Math.floor(diff / 60))}m`;
    if (diff < 86400) return `in ${Math.floor(diff / 3600)}h`;
    return `in ${Math.floor(diff / 86400)}d`;
  }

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
      notifyHubRefresh();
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
      notifyHubRefresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function complete(reminder: HubReminderItem) {
    try {
      await dismissReminder(reminder.id);
      await load();
      notifyHubRefresh();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }
</script>

<div class="mb-5 flex flex-wrap items-start justify-between gap-3">
  <div>
    <h1 class="m-0 text-[26px] font-bold tracking-[-0.025em] text-[#FAFAFA]">Reminders</h1>
    <p class="mt-1 text-[13px] text-[#A1A1AA]">
      {activeList.length} active · soonest first
    </p>
  </div>

  <div class="flex items-center gap-1 rounded-full border border-[#27272A] bg-[#111113] p-1">
    <button
      type="button"
      class={cn(
        "h-8 rounded-full px-3.5 text-[12px] font-semibold transition-colors",
        tab === "active"
          ? "bg-[#FAFAFA] text-[#09090B]"
          : "text-[#A1A1AA] hover:text-[#FAFAFA]",
      )}
      onclick={() => (tab = "active")}
    >
      Active ({activeList.length})
    </button>
    <button
      type="button"
      class={cn(
        "h-8 rounded-full px-3.5 text-[12px] font-semibold transition-colors",
        tab === "completed"
          ? "bg-[#FAFAFA] text-[#09090B]"
          : "text-[#A1A1AA] hover:text-[#FAFAFA]",
      )}
      onclick={() => (tab = "completed")}
    >
      Completed ({completedList.length})
    </button>
  </div>
</div>

<form
  class="mb-5 flex items-center gap-2 rounded-full border border-[#27272A] bg-[#111113] p-1.5 pl-4 transition-colors focus-within:border-[#3F3F46]"
  onsubmit={add}
>
  <input
    bind:value={input}
    type="text"
    class="min-w-0 flex-1 bg-transparent text-[13px] text-[#FAFAFA] placeholder:text-[#71717A] focus:outline-none"
    placeholder="e.g. 20m review or Daily sync 17:30..."
    aria-label="New reminder"
    disabled={busy}
  />
  <Button
    type="submit"
    class="h-9 rounded-full bg-[#FAFAFA] px-5 text-[13px] font-semibold text-[#09090B] hover:bg-white disabled:opacity-40"
    disabled={busy || !input.trim()}
  >
    {busy ? "Adding…" : "Add"}
  </Button>
</form>

{#if error}
  <p class="mb-4 text-xs text-destructive">{error}</p>
{/if}

{#if loading}
  <div class="py-8 text-center text-xs text-[#71717A]">Loading reminders…</div>
{:else if tab === "active"}
  {#if activeList.length === 0}
    <div class="rounded-[16px] border border-[#27272A] bg-[#111113] px-4 py-8 text-center text-[13px] text-[#71717A]">
      No active reminders. Add one above, e.g. “20m review”.
    </div>
  {:else}
    {#if dueSoonItems.length > 0}
      <section class="mb-5">
        <div class="mb-2.5 flex items-center gap-2 px-0.5">
          <span class="size-2 rounded-full bg-[#F59E0B]"></span>
          <span class="text-[11px] font-semibold tracking-[0.06em] text-[#F59E0B] uppercase">
            Due Soon · {dueSoonItems.length}
          </span>
        </div>
        <div class="space-y-2.5">
          {#each dueSoonItems as reminder (reminder.id)}
            <div class="flex items-center gap-3 rounded-[14px] border border-[#27272A] bg-[#111113] px-4 py-3">
              <span class="inline-flex size-9 shrink-0 items-center justify-center rounded-[10px] border border-[#F59E0B]/25 bg-[#422006]/50 text-[#F59E0B]">
                <Icon name="bell-reminder" size={16} />
              </span>
              <div class="min-w-0 flex-1">
                <div class="truncate text-[14px] font-semibold text-[#FAFAFA]">{reminder.title}</div>
                <div class="mt-0.5 text-[12px] text-[#A1A1AA]">{relDue(reminder.due_at)}</div>
              </div>
              <span class="shrink-0 rounded-full border border-[#F59E0B]/30 bg-[#422006]/60 px-2.5 py-1 text-[11px] font-medium text-[#F59E0B] tabular-nums">
                Due {formatClock(reminder.due_at)}
              </span>
              <Button
                variant="outline"
                class="h-8 rounded-full border-[#27272A] bg-[#1C1C20] px-3.5 text-[12px] font-medium text-[#FAFAFA] hover:bg-[#27272A]"
                onclick={() => void snooze(reminder)}
              >
                +10m
              </Button>
              <Button
                class="h-8 rounded-full bg-[#FAFAFA] px-4 text-[12px] font-semibold text-[#09090B] hover:bg-white"
                onclick={() => void complete(reminder)}
              >
                Done
              </Button>
            </div>
          {/each}
        </div>
      </section>
    {/if}

    {#if scheduledItems.length > 0}
      <section>
        <div class="mb-2.5 flex items-center gap-2 px-0.5">
          <span class="size-2 rounded-full bg-[#71717A]"></span>
          <span class="text-[11px] font-semibold tracking-[0.06em] text-[#A1A1AA] uppercase">
            Scheduled · {scheduledItems.length}
          </span>
        </div>
        <div class="space-y-2.5">
          {#each scheduledItems as reminder (reminder.id)}
            <div class="flex items-center gap-3 rounded-[14px] border border-[#27272A] bg-[#111113] px-4 py-3">
              <span class="inline-flex size-9 shrink-0 items-center justify-center rounded-[10px] border border-[#27272A] bg-[#18181B] text-[#A1A1AA]">
                <Icon name="bell-reminder" size={16} />
              </span>
              <div class="min-w-0 flex-1">
                <div class="truncate text-[14px] font-semibold text-[#FAFAFA]">{reminder.title}</div>
                <div class="mt-0.5 text-[12px] text-[#A1A1AA]">
                  {reminder.formatted_due || relDue(reminder.due_at)}
                </div>
              </div>
              <span class="shrink-0 rounded-full border border-[#27272A] bg-[#18181B] px-2.5 py-1 text-[11px] font-medium text-[#A1A1AA] tabular-nums">
                {formatClock(reminder.due_at)}
              </span>
              <Button
                variant="outline"
                class="h-8 rounded-full border-[#27272A] bg-[#1C1C20] px-3.5 text-[12px] font-medium text-[#FAFAFA] hover:bg-[#27272A]"
                onclick={() => void snooze(reminder)}
              >
                +10m
              </Button>
              <Button
                class="h-8 rounded-full bg-[#FAFAFA] px-4 text-[12px] font-semibold text-[#09090B] hover:bg-white"
                onclick={() => void complete(reminder)}
              >
                Done
              </Button>
            </div>
          {/each}
        </div>
      </section>
    {/if}
  {/if}
{:else}
  {#if completedList.length === 0}
    <div class="rounded-[16px] border border-[#27272A] bg-[#111113] px-4 py-8 text-center text-[13px] text-[#71717A]">
      No completed reminders yet.
    </div>
  {:else}
    <div class="space-y-2.5">
      {#each completedList as reminder (reminder.id)}
        <div class="flex items-center gap-3 rounded-[14px] border border-[#27272A] bg-[#111113]/70 px-4 py-3 opacity-75">
          <span class="inline-flex size-9 shrink-0 items-center justify-center rounded-[10px] border border-[#27272A] bg-[#18181B] text-[#71717A]">
            <Icon name="check" size={15} />
          </span>
          <div class="min-w-0 flex-1">
            <div class="truncate text-[14px] font-medium text-[#D4D4D8] line-through">{reminder.title}</div>
            <div class="mt-0.5 text-[12px] text-[#71717A]">{reminder.formatted_due || formatClock(reminder.due_at)}</div>
          </div>
          <span class="rounded-full border border-[#27272A] bg-[#18181B] px-2.5 py-1 text-[11px] text-[#71717A]">
            Done
          </span>
        </div>
      {/each}
    </div>
  {/if}
{/if}
