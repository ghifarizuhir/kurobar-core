<script lang="ts">
  interface Props {
    clock: string;
    reminder?: string | null;
    lookX?: number;
    lookY?: number;
  }

  let { clock, reminder = null, lookX = 0, lookY = 0 }: Props = $props();
</script>

<div class="idle-pill">
  <span class="clock tnum">{clock}</span>
  {#if reminder}
    <span class="next-rem tnum">{reminder}</span>
  {:else}
    <svg class="mini-bot" width="26" height="20" viewBox="0 0 26 20" aria-label="AI Ready">
      <rect x="0" y="7" width="3" height="6" rx="1.5" fill="#8b9d9f" />
      <rect x="23" y="7" width="3" height="6" rx="1.5" fill="#8b9d9f" />
      <rect x="5" y="2" width="18" height="16" rx="6" fill="#4b585a" />
      <rect
        x="3"
        y="2.5"
        width="18"
        height="16"
        rx="6"
        fill="#8b9d9f"
        stroke="#a6b8ba"
        stroke-width="0.8"
      />
      <rect x="5" y="4.5" width="14" height="12" rx="4.5" fill="#181a1d" />
      <g
        class="mini-eyes"
        style:transform={`translate(${(lookX * 1.6).toFixed(2)}px, ${(lookY * 1.1).toFixed(2)}px)`}
      >
        <rect class="mini-eye" x="8" y="8" width="2.5" height="5" rx="1.25" fill="#ffffff" />
        <rect class="mini-eye" x="13.5" y="8" width="2.5" height="5" rx="1.25" fill="#ffffff" />
      </g>
    </svg>
  {/if}
</div>

<style>
  .idle-pill {
    width: 100%;
    height: 100%;
    padding: 0 14px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 11px;
    font-weight: 600;
    animation: pill-fade-in 140ms ease-out both;
  }

  .clock {
    color: var(--ink-dim);
  }

  .next-rem {
    color: var(--status-amber);
  }

  .mini-bot {
    display: block;
    flex-shrink: 0;
  }

  .mini-eyes {
    transition: transform 110ms ease-out;
  }

  .mini-eye {
    transform-origin: center 10.5px;
    animation: mini-blink 4.6s ease-in-out infinite;
  }

  @keyframes pill-fade-in {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }

  @keyframes mini-blink {
    0%,
    94%,
    100% {
      transform: scaleY(1);
    }
    97% {
      transform: scaleY(0.15);
    }
  }
</style>
