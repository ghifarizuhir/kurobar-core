<script lang="ts">
  interface Props {
    value: number;
    max?: number;
    readonly?: boolean;
    onChange?: (val: number) => void;
    onDraggingChange?: (dragging: boolean) => void;
  }

  let {
    value,
    max = 100,
    readonly = false,
    onChange,
    onDraggingChange,
  }: Props = $props();

  let trackEl = $state<HTMLDivElement | null>(null);
  let dragging = $state(false);
  let hovered = $state(false);

  let pct = $derived(
    max > 0 ? Math.min(100, Math.max(0, (value / max) * 100)) : 0
  );

  function updateFromClientX(clientX: number) {
    if (readonly || !trackEl || !onChange) return;
    const rect = trackEl.getBoundingClientRect();
    if (rect.width <= 0) return;
    const ratio = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
    onChange(Math.round(ratio * max));
  }

  function handlePointerDown(e: PointerEvent) {
    if (readonly || !trackEl) return;
    dragging = true;
    onDraggingChange?.(true);
    trackEl.setPointerCapture(e.pointerId);
    updateFromClientX(e.clientX);
  }

  function handlePointerMove(e: PointerEvent) {
    if (!dragging) return;
    updateFromClientX(e.clientX);
  }

  function handlePointerUp(e: PointerEvent) {
    if (!dragging || !trackEl) return;
    dragging = false;
    onDraggingChange?.(false);
    if (trackEl.hasPointerCapture(e.pointerId)) {
      trackEl.releasePointerCapture(e.pointerId);
    }
  }
</script>

<div
  bind:this={trackEl}
  class="mini-slider"
  class:readonly
  class:active={!readonly && (hovered || dragging)}
  role={readonly ? undefined : "slider"}
  aria-valuenow={readonly ? undefined : value}
  aria-valuemin={readonly ? undefined : 0}
  aria-valuemax={readonly ? undefined : max}
  onmouseenter={() => (hovered = true)}
  onmouseleave={() => (hovered = false)}
  onpointerdown={handlePointerDown}
  onpointermove={handlePointerMove}
  onpointerup={handlePointerUp}
  onpointercancel={handlePointerUp}
>
  <div class="track">
    <div class="fill" style:width={`${pct}%`}></div>
  </div>
</div>

<style>
  .mini-slider {
    width: 100%;
    height: 16px;
    display: flex;
    align-items: center;
    cursor: pointer;
    touch-action: none;
  }

  .mini-slider.readonly {
    cursor: default;
  }

  .track {
    width: 100%;
    height: 4px;
    border-radius: 2px;
    background: var(--slider-track);
    overflow: hidden;
    transition: height 120ms ease, border-radius 120ms ease;
  }

  .mini-slider.active .track {
    height: 7px;
    border-radius: 3.5px;
  }

  .fill {
    height: 100%;
    background: var(--ink-primary);
    border-radius: inherit;
    transition: width 80ms linear;
  }
</style>
