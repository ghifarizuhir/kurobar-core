<script lang="ts">
  interface Props {
    percent: number;
    charging?: boolean;
  }

  let { percent, charging = false }: Props = $props();

  let clamped = $derived(Math.min(100, Math.max(0, percent)));
  let fillColor = $derived(
    charging
      ? "var(--status-green)"
      : clamped <= 20
        ? "var(--status-red)"
        : "var(--ink-primary)"
  );
  let innerWidth = $derived((clamped / 100) * 17);
</script>

<svg width="25" height="12" viewBox="0 0 25 12" class="battery-glyph" aria-hidden="true">
  <rect
    x="0.5"
    y="0.5"
    width="20"
    height="10"
    rx="3.2"
    fill="none"
    stroke="rgba(255,255,255,0.45)"
    stroke-width="1"
  />
  <rect x="22" y="3.5" width="1.8" height="4" rx="0.9" fill="rgba(255,255,255,0.45)" />
  {#if innerWidth > 0.5}
    <rect x="2" y="2" width={innerWidth} height="7" rx="1.6" fill={fillColor} />
  {/if}
  {#if charging}
    <path
      d="M11.6 1.8 L8.8 6.0 H10.8 L10.0 9.4 L13.0 5.0 H11.0 Z"
      fill="#ffffff"
    />
  {/if}
</svg>

<style>
  .battery-glyph {
    display: block;
    flex-shrink: 0;
  }
</style>
