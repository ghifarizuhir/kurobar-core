<script lang="ts">
  import Icon, { type IconName } from "./Icon.svelte";
  import { openHub } from "../hub/api";

  export type ActiveTool = "home" | "media" | "notes" | "reminders" | "ai" | "settings";

  interface Props {
    clock: string;
    dateLabel: string;
    activeTool: ActiveTool;
    onSelectTool: (tool: ActiveTool) => void;
    onOpenHub?: () => void;
  }

  let { clock, dateLabel, activeTool, onSelectTool, onOpenHub }: Props = $props();

  const tools: { id: Exclude<ActiveTool, "home">; icon: IconName; label: string }[] = [
    { id: "media", icon: "music", label: "Media" },
    { id: "notes", icon: "notes", label: "Notes" },
    { id: "reminders", icon: "bell-reminder", label: "Reminders" },
    { id: "ai", icon: "sparkles-ai", label: "AI Usage" },
    { id: "settings", icon: "settings", label: "Settings" },
  ];

  function toggle(id: Exclude<ActiveTool, "home">) {
    onSelectTool(activeTool === id ? "home" : id);
  }
</script>

<header class="expanded-header">
  <button type="button" class="clock-btn tnum" onclick={() => onSelectTool("home")}>
    {clock} · {dateLabel}
  </button>

  <nav class="tool-bar" aria-label="Notch Tools">
    <button
      type="button"
      class="icon-btn hub-open"
      aria-label="Open Hub"
      title="Open Hub"
      onclick={(event) => {
        event.stopPropagation();
        void openHub();
        onOpenHub?.();
      }}
    >
      Hub
    </button>
    {#each tools as tool (tool.id)}
      <button
        type="button"
        class="icon-btn"
        class:active={activeTool === tool.id}
        aria-label={tool.label}
        title={tool.label}
        onclick={() => toggle(tool.id)}
      >
        <Icon name={tool.icon} size={15} />
      </button>
    {/each}
  </nav>
</header>

<style>
  .expanded-header {
    width: 100%;
    height: 32px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-shrink: 0;
  }

  .clock-btn {
    border: 0;
    background: transparent;
    padding: 0;
    color: var(--ink-dim);
    font-family: var(--font-sans);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
  }

  .clock-btn:hover {
    color: var(--ink-primary);
  }

  .tool-bar {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .icon-btn {
    width: 32px;
    height: 32px;
    border: 0;
    border-radius: var(--r-icon-btn);
    background: transparent;
    color: var(--ink-dim);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background-color 120ms ease, transform 120ms ease, color 120ms ease;
  }

  .icon-btn:hover {
    background: var(--surface-card-strong);
    color: var(--ink-primary);
  }

  .icon-btn.active {
    background: var(--surface-selected);
    color: var(--ink-primary);
  }

  .icon-btn:active {
    transform: scale(0.86);
  }

  .hub-open {
    width: auto;
    padding: 0 8px;
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.02em;
  }
</style>
