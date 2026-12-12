<script lang="ts">
  import Icon, { type IconName } from "./Icon.svelte";

  interface Props {
    icon: IconName;
    label: string;
    value: string;
    accentColor?: string;
  }

  let { icon, label, value, accentColor = "var(--status-amber)" }: Props = $props();
</script>

<div class="quick-peek">
  <div class="left">
    <Icon name={icon} size={16} />
    <span class="label">{label}</span>
  </div>
  <span class="value tnum" style:color={accentColor}>{value}</span>
</div>

<style>
  .quick-peek {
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

  .left {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    color: var(--ink-primary);
  }

  .label {
    font-size: 13px;
    font-weight: 600;
    max-width: 170px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .value {
    font-size: 13px;
    font-weight: 600;
    flex-shrink: 0;
  }
</style>
