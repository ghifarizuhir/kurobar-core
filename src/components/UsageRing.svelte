<script lang="ts">
  import Icon, { type IconName } from "./Icon.svelte";

  interface Props {
    percent: number;
    size?: 18 | 24 | 36;
    mark?: string;
    icon?: IconName;
    working?: boolean;
  }

  let { percent, size = 36, mark = "A", icon, working = false }: Props = $props();

  let clamped = $derived(Math.min(100, Math.max(0, percent)));
  let strokeColor = $derived(
    clamped >= 70
      ? "var(--ring-critical)"
      : clamped >= 50
        ? "var(--ring-watch)"
        : "var(--ring-ample)"
  );

  let radius = $derived(size === 18 ? 7 : size === 24 ? 10 : 14);
  let strokeWidth = $derived(size === 18 ? 2.2 : size === 24 ? 2.6 : 3.2);
  let circumference = $derived(2 * Math.PI * radius);
  let dashOffset = $derived(circumference * (1 - clamped / 100));
  let center = $derived(size / 2);
</script>

<div class="usage-ring" style:width={`${size}px`} style:height={`${size}px`}>
  <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`} aria-hidden="true">
    <circle
      cx={center}
      cy={center}
      r={radius}
      fill="none"
      stroke="var(--ring-track)"
      stroke-width={strokeWidth}
    />
    <circle
      cx={center}
      cy={center}
      r={radius}
      fill="none"
      stroke={strokeColor}
      stroke-width={strokeWidth}
      stroke-linecap="round"
      stroke-dasharray={circumference}
      stroke-dashoffset={dashOffset}
      transform={`rotate(-90 ${center} ${center})`}
    />
    {#if working && size >= 24}
      <circle
        class="spinner-arc"
        cx={center}
        cy={center}
        r={size === 24 ? 6 : 9}
        fill="none"
        stroke={strokeColor}
        stroke-opacity="0.7"
        stroke-width="1.6"
        stroke-linecap="round"
        stroke-dasharray={size === 24 ? "10 30" : "14 44"}
      />
    {/if}
  </svg>
  {#if icon}
    <span class="center-icon">
      <Icon name={icon} size={size === 18 ? 8 : size === 24 ? 11 : 16} />
    </span>
  {:else}
    <span class="mark" class:sm={size === 18} class:md={size === 24}>{mark}</span>
  {/if}
</div>

<style>
  .usage-ring {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  svg {
    display: block;
  }

  .mark {
    position: absolute;
    font-size: 11px;
    font-weight: 600;
    color: var(--ink-primary);
    line-height: 1;
  }

  .mark.sm {
    font-size: 8px;
  }

  .mark.md {
    font-size: 9px;
  }

  .center-icon {
    position: absolute;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: var(--ink-primary);
    pointer-events: none;
  }

  .spinner-arc {
    transform-origin: center;
    animation: spin-arc 1.4s linear infinite;
  }

  @keyframes spin-arc {
    to {
      transform: rotate(360deg);
    }
  }
</style>
