<script lang="ts">
  import type { Snippet } from "svelte";
  import ExpandedHeader, { type ActiveTool } from "./ExpandedHeader.svelte";
  import StatusFooter, {
    type BatterySnapshot,
    type BluetoothDevice,
    type VolumeSnapshot,
  } from "./StatusFooter.svelte";

  interface Props {
    clock: string;
    dateLabel: string;
    activeTool: ActiveTool;
    onSelectTool: (tool: ActiveTool) => void;
    onOpenHub?: () => void;
    battery: BatterySnapshot;
    bluetooth: BluetoothDevice[];
    volume: VolumeSnapshot;
    onVolumeChange: (percent: number) => void;
    onToggleMute: () => void;
    onDraggingChange?: (dragging: boolean) => void;
    collapsing?: boolean;
    children?: Snippet;
  }

  let {
    clock,
    dateLabel,
    activeTool,
    onSelectTool,
    onOpenHub,
    battery,
    bluetooth,
    volume,
    onVolumeChange,
    onToggleMute,
    onDraggingChange,
    collapsing = false,
    children,
  }: Props = $props();
</script>

<div class="expanded-shell" class:collapsing>
  <div class="shell-chrome">
    <ExpandedHeader {clock} {dateLabel} {activeTool} {onSelectTool} {onOpenHub} />
  </div>

  <div class="main-stage">
    <div class="stage-panel">
      {@render children?.()}
    </div>
  </div>

  <div class="shell-chrome">
    <StatusFooter
      {battery}
      {bluetooth}
      {volume}
      {onVolumeChange}
      {onToggleMute}
      {onDraggingChange}
    />
  </div>
</div>

<style>
  .expanded-shell {
    width: 100%;
    height: 100%;
    padding: 14px 20px 18px;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    transition:
      opacity 90ms ease-out,
      transform 90ms ease-out;
  }

  .expanded-shell.collapsing {
    opacity: 0;
    transform: translate3d(0, 4px, 0);
  }

  .shell-chrome {
    animation: content-rise 160ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }

  .main-stage {
    height: 140px;
    display: flex;
    align-items: center;
    animation: content-rise 160ms cubic-bezier(0.22, 1, 0.36, 1) 50ms both;
  }

  .stage-panel {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    animation: stage-crossfade 130ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }

  @keyframes content-rise {
    from {
      opacity: 0;
      transform: translate3d(0, 6px, 0);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }

  @keyframes stage-crossfade {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }
</style>
