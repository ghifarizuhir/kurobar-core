<script lang="ts">
  interface Props {
    playing?: boolean;
    color?: string;
  }

  let { playing = true, color = "var(--ink-primary)" }: Props = $props();
</script>

<div class="eq" class:playing aria-hidden="true">
  <span class="bar b1" style:background={color}></span>
  <span class="bar b2" style:background={color}></span>
  <span class="bar b3" style:background={color}></span>
  <span class="bar b4" style:background={color}></span>
</div>

<style>
  .eq {
    width: 18px;
    height: 14px;
    display: inline-flex;
    align-items: flex-end;
    justify-content: center;
    gap: 2px;
    flex-shrink: 0;
  }

  .bar {
    width: 3px;
    height: 4px;
    border-radius: 1.5px;
    transition: height 160ms ease;
  }

  .eq.playing .b1 {
    animation: eq-bounce 0.72s ease-in-out infinite alternate;
  }
  .eq.playing .b2 {
    animation: eq-bounce 0.56s ease-in-out 0.12s infinite alternate;
  }
  .eq.playing .b3 {
    animation: eq-bounce 0.64s ease-in-out 0.24s infinite alternate;
  }
  .eq.playing .b4 {
    animation: eq-bounce 0.52s ease-in-out 0.08s infinite alternate;
  }

  @keyframes eq-bounce {
    0% {
      height: 4px;
    }
    100% {
      height: 13px;
    }
  }
</style>
