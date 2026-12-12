<script lang="ts">
  import BatteryGlyph from "./BatteryGlyph.svelte";
  import Icon from "./Icon.svelte";
  import MiniSlider from "./MiniSlider.svelte";

  export interface BatterySnapshot {
    present: boolean;
    percent: number;
    charging: boolean;
  }

  export interface BluetoothDevice {
    name: string;
    battery_percent: number | null;
    connected: boolean;
  }

  export interface VolumeSnapshot {
    percent: number;
    muted: boolean;
  }

  interface Props {
    battery: BatterySnapshot;
    bluetooth: BluetoothDevice[];
    volume: VolumeSnapshot;
    onVolumeChange: (percent: number) => void;
    onToggleMute: () => void;
    onDraggingChange?: (dragging: boolean) => void;
  }

  let {
    battery,
    bluetooth,
    volume,
    onVolumeChange,
    onToggleMute,
    onDraggingChange,
  }: Props = $props();
</script>

<footer class="status-footer">
  <div class="hairline"></div>
  <div class="status-row">
    <div class="chips">
      {#if battery.present}
        <div class="chip">
          <BatteryGlyph percent={battery.percent} charging={battery.charging} />
          <span class="tnum">{battery.percent}%</span>
        </div>
      {/if}

      {#each bluetooth.slice(0, 2) as dev (dev.name)}
        <div class="chip">
          <Icon name="bluetooth" size={13} />
          <span class="dev-name">{dev.name}</span>
          {#if dev.battery_percent !== null}
            <span class="tnum">· {dev.battery_percent}%</span>
          {/if}
        </div>
      {/each}
    </div>

    <div class="volume-wrap">
      <button
        type="button"
        class="mute-btn"
        aria-label={volume.muted ? "Unmute" : "Mute"}
        onclick={onToggleMute}
      >
        <Icon name={volume.muted ? "volume-mute" : "volume-high"} size={14} />
      </button>
      <div class="vol-slider">
        <MiniSlider
          value={volume.muted ? 0 : volume.percent}
          max={100}
          onChange={onVolumeChange}
          {onDraggingChange}
        />
      </div>
    </div>
  </div>
</footer>

<style>
  .status-footer {
    width: 100%;
    display: flex;
    flex-direction: column;
    gap: 8px;
    flex-shrink: 0;
  }

  .hairline {
    width: 100%;
    height: 1px;
    background: var(--hairline);
  }

  .status-row {
    height: 28px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }

  .chips {
    display: flex;
    align-items: center;
    gap: 14px;
    min-width: 0;
  }

  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 600;
    color: var(--ink-dim);
    white-space: nowrap;
  }

  .dev-name {
    max-width: 110px;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .volume-wrap {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .mute-btn {
    width: 24px;
    height: 24px;
    border: 0;
    border-radius: 12px;
    background: transparent;
    color: var(--ink-dim);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .mute-btn:hover {
    background: var(--surface-card-strong);
    color: var(--ink-primary);
  }

  .vol-slider {
    width: 84px;
  }
</style>
