<script lang="ts">
  import type { IconName } from "./Icon.svelte";
  import UsageRing from "./UsageRing.svelte";

  export interface AiToolQuota {
    id: string;
    name: string;
    short_mark: string;
    used_percent: number;
    reset_label: string;
    working: boolean;
    level: string;
  }

  interface Props {
    tools: AiToolQuota[];
  }

  let { tools }: Props = $props();

  let hasCritical = $derived(tools.some((t) => t.used_percent >= 70));
  let hasWorking = $derived(tools.some((t) => t.working));
  let headerTitle = $derived(
    hasCritical
      ? "AI Usage · Quota Warning"
      : hasWorking
        ? "AI Usage · Active Agent Running"
        : "AI Usage · Quotas & Active Sessions"
  );

  function thresholdColor(pct: number): string {
    if (pct >= 70) return "var(--ring-critical)";
    if (pct >= 50) return "var(--ring-watch)";
    return "var(--ring-ample)";
  }

  function providerIcon(tool: AiToolQuota): IconName {
    const key = `${tool.id} ${tool.name}`.toLowerCase();
    if (key.includes("claude") || key.includes("anthropic")) return "ai-claude";
    if (key.includes("codex") || key.includes("openai") || key.includes("gpt")) return "ai-openai";
    if (key.includes("gemini") || key.includes("agy") || key.includes("google")) return "ai-gemini";
    if (key.includes("openrouter")) return "ai-openrouter";
    if (key.includes("cursor")) return "ai-cursor";
    return "sparkles-ai";
  }
</script>

<section class="ai-usage-panel">
  <div class="panel-head">
    <span class="caption" class:critical={hasCritical}>{headerTitle}</span>
    <span class="sub tnum">{tools.length} active</span>
  </div>

  {#if tools.length === 0}
    <div class="empty-state">
      No active AI quotas or sessions detected
    </div>
  {:else}
    <div class="tools-list">
      {#each tools as tool (tool.id)}
        <div
          class="tool-row"
          class:critical={tool.used_percent >= 70}
          class:working={tool.working && tool.used_percent < 70}
        >
          <div class="row-left">
            <UsageRing
              percent={tool.used_percent}
              size={24}
              mark={tool.short_mark}
              icon={providerIcon(tool)}
              working={tool.working}
            />
            <span class="name">{tool.name}</span>
            {#if tool.working}
              <span class="live-badge">Live</span>
            {/if}
          </div>
          <span class="quota tnum" style:color={thresholdColor(tool.used_percent)}>
            {tool.used_percent}% · {tool.reset_label}
          </span>
        </div>
      {/each}
    </div>
  {/if}
</section>

<style>
  .ai-usage-panel {
    width: 100%;
    height: 140px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .panel-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 11px;
    font-weight: 600;
    line-height: 14px;
  }

  .caption {
    color: var(--ink-dim);
  }

  .caption.critical {
    color: var(--ring-critical);
  }

  .sub {
    color: var(--ink-faint);
  }

  .empty-state {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 12px;
    color: var(--ink-faint);
    background: var(--surface-card);
    border-radius: 12px;
  }

  .tools-list {
    flex: 1;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .tool-row {
    width: 100%;
    min-height: 38px;
    background: var(--surface-card);
    border-radius: 12px;
    padding: 6px 12px 6px 10px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  .tool-row.working {
    border: 1px solid rgba(0, 255, 136, 0.33);
  }

  .tool-row.critical {
    background: rgba(255, 63, 0, 0.12);
    border: 1px solid rgba(255, 63, 0, 0.4);
  }

  .row-left {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .name {
    font-size: 13px;
    font-weight: 600;
    color: var(--ink-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .live-badge {
    font-size: 10px;
    font-weight: 600;
    color: var(--ring-ample);
    background: rgba(0, 255, 136, 0.15);
    padding: 2px 8px;
    border-radius: 999px;
    flex-shrink: 0;
  }

  .quota {
    font-family: var(--font-mono);
    font-size: 12px;
    font-weight: 500;
    white-space: nowrap;
    flex-shrink: 0;
  }
</style>
