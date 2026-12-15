<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { Icon, safeListen, type IconName } from "kurobar-ui";
  import { Button } from "$lib/components/ui/button/index.js";
  import { cn } from "$lib/utils.js";
  import appIcon from "./kurobar-mark.svg";
  import type { HubPage } from "./types";
  import ConsolePage from "./ConsolePage.svelte";
  import NotesPage from "./NotesPage.svelte";
  import RemindersPage from "./RemindersPage.svelte";
  import DevicesPage from "./DevicesPage.svelte";
  import SettingsPage from "./SettingsPage.svelte";

  interface NavItem {
    id: HubPage;
    label: string;
    icon: IconName;
  }

  const workspace: NavItem[] = [
    { id: "console", label: "Console", icon: "sparkles-ai" },
    { id: "notes", label: "Notes", icon: "notes" },
    { id: "reminders", label: "Reminders", icon: "bell-reminder" },
  ];

  const system: NavItem[] = [
    { id: "devices", label: "Devices", icon: "sparkles-ai" },
    { id: "settings", label: "Settings", icon: "settings" },
  ];

  let active = $state<HubPage>("console");
  let maximized = $state(false);
  let win: ReturnType<typeof getCurrentWindow> | null = null;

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

  onMount(() => {
    const requested = new URLSearchParams(window.location.search).get("page");
    if (isHubPage(requested)) active = requested;

    let unlisten: (() => void) | undefined;
    let unlistenNavigate: (() => void) | undefined;
    void (async () => {
      unlistenNavigate = await safeListen<string>("hub-navigate", (page) => {
        if (isHubPage(page)) active = page;
      });
      try {
        const current = getCurrentWindow();
        win = current;
        maximized = await current.isMaximized();
        unlisten = await current.onResized(async () => {
          maximized = await current.isMaximized();
        });
      } catch {
        // Not running under Tauri; keep the default controls inert.
      }
    })();
    return () => {
      unlisten?.();
      unlistenNavigate?.();
    };
  });

  function startDrag(event: MouseEvent) {
    if ((event.target as HTMLElement).closest("button")) return;
    void win?.startDragging();
  }

  function navItemClass(isActive: boolean): string {
    return cn(
      "h-8 w-full justify-start gap-2 rounded-md px-2 text-[13px] font-normal text-muted-foreground hover:bg-card hover:text-foreground",
      isActive && "bg-accent text-foreground hover:bg-accent",
    );
  }
</script>

<div class="flex h-screen bg-background">
  <aside class="flex w-52 shrink-0 flex-col border-t border-r border-border px-2 pt-[18px] pb-3">
    <div class="flex items-center gap-2 px-2 pb-4">
      <img
        class="size-7 shrink-0 rounded-[6.5px] border border-white/15"
        src={appIcon}
        alt=""
        width="28"
        height="28"
      />
      <div class="text-[15px] font-semibold tracking-[-0.01em]">kurobar</div>
    </div>

    <div class="px-2 pt-3 pb-1.5 text-[11px] text-muted-foreground">Workspace</div>
    {#each workspace as item (item.id)}
      <Button
        type="button"
        variant="ghost"
        size="sm"
        class={navItemClass(active === item.id)}
        onclick={() => (active = item.id)}
      >
        <span
          class={cn(
            "inline-flex",
            active === item.id ? "text-foreground" : "text-muted-foreground group-hover/button:text-foreground",
          )}
        >
          <Icon name={item.icon} size={14} />
        </span>
        {item.label}
      </Button>
    {/each}

    <div class="px-2 pt-3 pb-1.5 text-[11px] text-muted-foreground">System</div>
    {#each system as item (item.id)}
      <Button
        type="button"
        variant="ghost"
        size="sm"
        class={navItemClass(active === item.id)}
        onclick={() => (active = item.id)}
      >
        <span
          class={cn(
            "inline-flex",
            active === item.id ? "text-foreground" : "text-muted-foreground group-hover/button:text-foreground",
          )}
        >
          <Icon name={item.icon} size={14} />
        </span>
        {item.label}
      </Button>
    {/each}

    <div class="flex-1"></div>
    <div class="px-2 text-[11px] text-muted-foreground">v0.1</div>
  </aside>

  <div class="flex min-w-0 flex-1 flex-col">
    <div
      class="flex h-10 shrink-0 items-center justify-between border-b border-border pr-3 pl-4 select-none"
      onmousedown={startDrag}
      role="presentation"
    >
      <span class="text-[11px] text-muted-foreground">KuroBar · {titles[active]}</span>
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

    <div class="flex-1 overflow-x-hidden overflow-y-auto">
      <div class={cn("px-6 pt-6 pb-10", maximized ? "max-w-[1180px]" : "max-w-[708px]")}>
        {#if active === "console"}
          <ConsolePage onNavigate={(page) => (active = page)} />
        {:else if active === "notes"}
          <NotesPage />
        {:else if active === "reminders"}
          <RemindersPage />
        {:else if active === "devices"}
          <DevicesPage />
        {:else}
          <SettingsPage />
        {/if}
      </div>
    </div>
  </div>
</div>
