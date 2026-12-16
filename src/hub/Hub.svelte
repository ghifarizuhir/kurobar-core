<script lang="ts">
  import { onMount } from "svelte";
  import { getVersion } from "@tauri-apps/api/app";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { safeListen } from "kurobar-ui";
  import { Button } from "$lib/components/ui/button/index.js";
  import { cn } from "$lib/utils.js";
  import appIcon from "./kurobar-mark.svg";
  import { fetchNotes, fetchReminders } from "./api";
  import type { HubPage } from "./types";
  import ConsolePage from "./ConsolePage.svelte";
  import NotesPage from "./NotesPage.svelte";
  import RemindersPage from "./RemindersPage.svelte";
  import DevicesPage from "./DevicesPage.svelte";
  import SettingsPage from "./SettingsPage.svelte";

  interface NavItem {
    id: HubPage;
    label: string;
  }

  const workspace: NavItem[] = [
    { id: "console", label: "Console" },
    { id: "notes", label: "Notes" },
    { id: "reminders", label: "Reminders" },
  ];

  const system: NavItem[] = [
    { id: "devices", label: "Devices & Sync" },
    { id: "settings", label: "Settings" },
  ];

  let active = $state<HubPage>("console");
  let maximized = $state(false);
  let win: ReturnType<typeof getCurrentWindow> | null = null;
  let appVersion = $state("0.1.3");
  let notesCount = $state(0);
  let remindersCount = $state(0);

  const titles: Record<HubPage, string> = {
    console: "Console",
    notes: "Notes",
    reminders: "Reminders",
    devices: "Devices & Sync",
    settings: "Settings",
  };

  const hubPages: HubPage[] = ["console", "notes", "reminders", "devices", "settings"];

  function isHubPage(value: string | null): value is HubPage {
    return value !== null && hubPages.includes(value as HubPage);
  }

  async function refreshCounts() {
    try {
      const [notes, reminders] = await Promise.all([fetchNotes(), fetchReminders()]);
      notesCount = notes.length;
      remindersCount = reminders.filter((r) => r.status !== "dismissed").length;
    } catch {
      // Outside Tauri desktop shell
    }
  }

  onMount(() => {
    const requested = new URLSearchParams(window.location.search).get("page");
    if (isHubPage(requested)) active = requested;

    void refreshCounts();
    void getVersion()
      .then((v) => {
        if (v) appVersion = v;
      })
      .catch(() => {});

    const onLocalRefresh = () => {
      void refreshCounts();
    };
    window.addEventListener("kurobar:hub-refresh", onLocalRefresh);

    let unlistenResize: (() => void) | undefined;
    let unlistenNavigate: (() => void) | undefined;
    let unlistenSyncUpdated: (() => void) | undefined;

    void (async () => {
      unlistenNavigate = await safeListen<string>("hub-navigate", (page) => {
        if (isHubPage(page)) active = page;
      });
      unlistenSyncUpdated = await safeListen("sync-updated", () => {
        void refreshCounts();
      });
      try {
        const current = getCurrentWindow();
        win = current;
        maximized = await current.isMaximized();
        unlistenResize = await current.onResized(async () => {
          maximized = await current.isMaximized();
        });
      } catch {
        // Not running under Tauri; keep the default controls inert.
      }
    })();

    return () => {
      window.removeEventListener("kurobar:hub-refresh", onLocalRefresh);
      unlistenResize?.();
      unlistenNavigate?.();
      unlistenSyncUpdated?.();
    };
  });

  function startDrag(event: MouseEvent) {
    if ((event.target as HTMLElement).closest("button")) return;
    void win?.startDragging();
  }

  function navItemClass(isActive: boolean): string {
    return cn(
      "h-9 w-full justify-between rounded-[10px] border px-2.5 text-[13px] font-medium transition-colors",
      isActive
        ? "border-[#27272A] bg-[#18181B] text-[#FAFAFA] hover:bg-[#18181B]"
        : "border-transparent text-[#A1A1AA] hover:bg-[#18181B]/60 hover:text-[#FAFAFA]",
    );
  }
</script>

<div class="flex h-screen bg-background text-foreground">
  <aside class="flex w-[212px] shrink-0 flex-col border-r border-[#1F1F23] bg-[#0D0D0F] px-2.5 pt-4 pb-3">
    <div class="flex items-center justify-between px-1.5 pb-4">
      <div class="flex items-center gap-2.5">
        <img
          class="size-7 shrink-0 rounded-[7px] border border-white/15"
          src={appIcon}
          alt=""
          width="28"
          height="28"
        />
        <span class="text-[15px] font-semibold tracking-[-0.01em] text-[#FAFAFA]">kurobar</span>
      </div>
      <span class="font-mono text-[11px] text-[#71717A]">v{appVersion}</span>
    </div>

    <div class="px-2 pt-2 pb-1.5 text-[10px] font-semibold tracking-[0.08em] text-[#71717A] uppercase">
      Workspace
    </div>
    <div class="flex flex-col gap-0.5">
      {#each workspace as item (item.id)}
        <Button
          type="button"
          variant="ghost"
          size="sm"
          class={navItemClass(active === item.id)}
          onclick={() => (active = item.id)}
        >
          <span class="flex items-center gap-2.5">
            {#if item.id === "console"}
              <svg class="size-[15px] shrink-0" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <polyline points="4 5 7 8 4 11" />
                <line x1="8.5" y1="11" x2="12" y2="11" />
              </svg>
            {:else if item.id === "notes"}
              <svg class="size-[15px] shrink-0" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M9.5 2.5H4.5a1.5 1.5 0 0 0-1.5 1.5v8a1.5 1.5 0 0 0 1.5 1.5h7a1.5 1.5 0 0 0 1.5-1.5V6L9.5 2.5Z" />
                <polyline points="9.5 2.5 9.5 6 13 6" />
              </svg>
            {:else}
              <svg class="size-[15px] shrink-0" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d="M12 6.5a4 4 0 1 0-8 0c0 3-1.5 4.2-1.5 4.2h11S12 9.5 12 6.5Z" />
                <path d="M6.8 13a1.3 1.3 0 0 0 2.4 0" />
              </svg>
            {/if}
            <span>{item.label}</span>
          </span>

          {#if item.id === "notes" && notesCount > 0}
            <span class="rounded-full bg-[#18181B] px-2 py-0.5 text-[11px] font-medium text-[#A1A1AA] tabular-nums">
              {notesCount}
            </span>
          {:else if item.id === "reminders" && remindersCount > 0}
            <span class="rounded-full border border-[#F59E0B]/20 bg-[#422006]/70 px-2 py-0.5 text-[11px] font-medium text-[#F59E0B] tabular-nums">
              {remindersCount}
            </span>
          {/if}
        </Button>
      {/each}
    </div>

    <div class="px-2 pt-4 pb-1.5 text-[10px] font-semibold tracking-[0.08em] text-[#71717A] uppercase">
      System
    </div>
    <div class="flex flex-col gap-0.5">
      {#each system as item (item.id)}
        <Button
          type="button"
          variant="ghost"
          size="sm"
          class={navItemClass(active === item.id)}
          onclick={() => (active = item.id)}
        >
          <span class="flex items-center gap-2.5">
            {#if item.id === "devices"}
              <svg class="size-[15px] shrink-0" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <rect x="4.5" y="2" width="7" height="12" rx="1.5" />
                <line x1="7.5" y1="11.5" x2="8.5" y2="11.5" />
              </svg>
            {:else}
              <svg class="size-[15px] shrink-0" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <circle cx="8" cy="8" r="2.2" />
                <path d="M13.2 9.4a1.2 1.2 0 0 0 .2 1.3l.04.05a1.4 1.4 0 1 1-2 2l-.05-.04a1.2 1.2 0 0 0-1.3-.2 1.2 1.2 0 0 0-.7 1.1V13.8a1.4 1.4 0 1 1-2.8 0v-.06a1.2 1.2 0 0 0-.8-1.1 1.2 1.2 0 0 0-1.3.2l-.05.04a1.4 1.4 0 1 1-2-2l.04-.05a1.2 1.2 0 0 0 .2-1.3 1.2 1.2 0 0 0-1.1-.7H2.2a1.4 1.4 0 1 1 0-2.8h.06a1.2 1.2 0 0 0 1.1-.8 1.2 1.2 0 0 0-.2-1.3l-.04-.05a1.4 1.4 0 1 1 2-2l.05.04a1.2 1.2 0 0 0 1.3.2h.05a1.2 1.2 0 0 0 .7-1.1V2.2a1.4 1.4 0 1 1 2.8 0v.06a1.2 1.2 0 0 0 .7 1.1 1.2 1.2 0 0 0 1.3-.2l.05-.04a1.4 1.4 0 1 1 2 2l-.04.05a1.2 1.2 0 0 0-.2 1.3v.05a1.2 1.2 0 0 0 1.1.7h.06a1.4 1.4 0 1 1 0 2.8h-.06a1.2 1.2 0 0 0-1.1.7Z" />
              </svg>
            {/if}
            <span>{item.label}</span>
          </span>
        </Button>
      {/each}
    </div>

    <div class="flex-1"></div>
  </aside>

  <div class="flex min-w-0 flex-1 flex-col bg-[#09090B]">
    <div
      class="flex h-11 shrink-0 items-center justify-between border-b border-[#1F1F23] pr-3 pl-5 select-none"
      onmousedown={startDrag}
      role="presentation"
    >
      <span class="text-[12px] font-medium text-[#A1A1AA]">KuroBar · {titles[active]}</span>

      <div class="flex items-center gap-0.5">
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          class="size-8 rounded-md text-[13px] leading-none text-muted-foreground hover:bg-secondary hover:text-foreground"
          aria-label="Minimize"
          title="Minimize"
          onclick={() => void win?.minimize()}
        >&#x2013;</Button>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          class="size-8 rounded-md text-[13px] leading-none text-muted-foreground hover:bg-secondary hover:text-foreground"
          aria-label={maximized ? "Restore" : "Maximize"}
          title={maximized ? "Restore" : "Maximize"}
          onclick={() => void win?.toggleMaximize()}
        >{maximized ? "❏" : "□"}</Button>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          class="size-8 rounded-md text-[13px] leading-none text-muted-foreground hover:bg-close-hover hover:text-close-hover-foreground"
          aria-label="Close"
          title="Close"
          onclick={() => void win?.close()}
        >&#x00d7;</Button>
      </div>
    </div>

    {#if active === "notes"}
      <div class="min-h-0 flex-1 overflow-hidden">
        <NotesPage />
      </div>
    {:else}
      <div class="flex-1 overflow-x-hidden overflow-y-auto">
        <div class={cn("px-7 pt-6 pb-10", maximized ? "max-w-[1180px]" : "max-w-[740px]")}>
          {#if active === "console"}
            <ConsolePage onNavigate={(page) => (active = page)} />
          {:else if active === "reminders"}
            <RemindersPage />
          {:else if active === "devices"}
            <DevicesPage />
          {:else}
            <SettingsPage />
          {/if}
        </div>
      </div>
    {/if}
  </div>
</div>
