<script lang="ts">
  import Icon from "./Icon.svelte";

  interface Props {
    title: string;
    subtitle: string;
    tone?: "amber" | "blue";
    primaryLabel?: string;
    secondaryLabel?: string;
    onPrimary: () => void;
    onSecondary: () => void;
  }

  let {
    title,
    subtitle,
    tone = "amber",
    primaryLabel = "OK",
    secondaryLabel = "+10 min",
    onPrimary,
    onSecondary,
  }: Props = $props();
</script>

<div class="task-banner">
  <div class="left">
    <div class="badge" class:blue={tone === "blue"}>
      <Icon name="bell-reminder" size={16} />
    </div>
    <div class="texts">
      <div class="title">{title}</div>
      <div class="subtitle tnum">{subtitle}</div>
    </div>
  </div>

  <div class="actions">
    <button type="button" class="pill secondary" onclick={onSecondary}>
      {secondaryLabel}
    </button>
    <button type="button" class="pill primary" onclick={onPrimary}>
      {primaryLabel}
    </button>
  </div>
</div>

<style>
  .task-banner {
    width: 100%;
    height: 100%;
    padding: 0 12px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    animation: banner-drop 180ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }

  @keyframes banner-drop {
    from {
      opacity: 0;
      transform: translate3d(0, -6px, 0);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0);
    }
  }

  .left {
    display: flex;
    align-items: center;
    gap: 11px;
    min-width: 0;
  }

  .badge {
    width: 34px;
    height: 34px;
    border-radius: 17px;
    background: var(--status-amber);
    color: var(--ink-primary);
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .badge.blue {
    background: var(--accent);
  }

  .texts {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .title {
    font-size: 13px;
    font-weight: 600;
    color: var(--ink-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .subtitle {
    font-size: 11px;
    font-weight: 600;
    color: var(--ink-dim);
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .pill {
    height: 26px;
    padding: 0 12px;
    border: 0;
    border-radius: var(--r-pill);
    font-family: var(--font-sans);
    font-size: 12px;
    font-weight: 600;
    color: var(--on-accent);
    cursor: pointer;
  }

  .pill.secondary {
    background: var(--surface-pill);
  }

  .pill.primary {
    background: var(--accent);
  }

  .pill:hover {
    opacity: 0.85;
  }

  .pill:active {
    transform: scale(0.94);
  }
</style>
