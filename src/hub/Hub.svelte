<script lang="ts">
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { Icon, safeListen, type IconName } from "kurobar-ui";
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
</script>

<div class="hub-shell" class:maximized>
  <aside class="hub-sidebar">
    <div class="hub-brand">
      <img class="hub-brand-icon" src={appIcon} alt="" width="28" height="28" />
      <div class="hub-brand-name">kurobar</div>
    </div>

    <div class="hub-nav-caption">Workspace</div>
    {#each workspace as item (item.id)}
      <button
        type="button"
        class="hub-nav-item"
        class:active={active === item.id}
        onclick={() => (active = item.id)}
      >
        <span class="hub-nav-icon"><Icon name={item.icon} size={14} /></span>
        {item.label}
      </button>
    {/each}

    <div class="hub-nav-caption">System</div>
    {#each system as item (item.id)}
      <button
        type="button"
        class="hub-nav-item"
        class:active={active === item.id}
        onclick={() => (active = item.id)}
      >
        <span class="hub-nav-icon"><Icon name={item.icon} size={14} /></span>
        {item.label}
      </button>
    {/each}

    <div class="hub-sidebar-spacer"></div>
    <div class="hub-sidebar-footer">v0.1</div>
  </aside>

  <div class="hub-main">
    <div class="hub-titlebar" onmousedown={startDrag} role="presentation">
      <span class="hub-titlebar-title">KuroBar · {titles[active]}</span>
      <div class="hub-window-controls">
        <button
          type="button"
          class="hub-window-btn"
          aria-label="Minimize"
          title="Minimize"
          onclick={() => void win?.minimize()}
        >&#x2013;</button>
        <button
          type="button"
          class="hub-window-btn"
          aria-label={maximized ? "Restore" : "Maximize"}
          title={maximized ? "Restore" : "Maximize"}
          onclick={() => void win?.toggleMaximize()}
        >{maximized ? "❏" : "□"}</button>
        <button
          type="button"
          class="hub-window-btn close"
          aria-label="Close"
          title="Close"
          onclick={() => void win?.close()}
        >&#x00d7;</button>
      </div>
    </div>

    <div class="hub-scroll">
      <div class="hub-content">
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
