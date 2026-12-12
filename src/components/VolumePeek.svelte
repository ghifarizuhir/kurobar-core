<script lang="ts">
  import Icon from "./Icon.svelte";
  import MiniSlider from "./MiniSlider.svelte";

  interface Props {
    percent: number;
    muted: boolean;
  }

  let { percent, muted }: Props = $props();
</script>

<div class="volume-peek">
  <Icon name={muted ? "volume-mute" : "volume-high"} size={15} />
  <div class="slider-box">
    <MiniSlider value={muted ? 0 : percent} max={100} readonly={true} />
  </div>
  <span class="readout tnum" class:muted>{muted ? "Muted" : `${percent}%`}</span>
</div>

<style>
  .volume-peek {
    width: 100%;
    height: 100%;
    padding: 0 16px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    animation: peek-drop 180ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }

  @keyframes peek-drop {
    from {
      opacity: 0;
      transform: translate3d(0, -6px, 0);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0);
    }
  }

  .slider-box {
    width: 140px;
  }

  .readout {
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-primary);
  }

  .readout.muted {
    color: var(--ink-dim);
  }
</style>
