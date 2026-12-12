<script lang="ts">
  import EqualizerBars from "./EqualizerBars.svelte";
  import Icon from "./Icon.svelte";

  interface Props {
    playing: boolean;
    artUrl?: string;
  }

  let { playing, artUrl = "" }: Props = $props();
  let imgFailed = $state(false);

  $effect(() => {
    void artUrl;
    imgFailed = false;
  });
</script>

<div class="media-compact">
  <div class="art">
    {#if artUrl && !imgFailed}
      <img
        src={artUrl}
        alt=""
        class="art-img"
        onerror={() => (imgFailed = true)}
      />
    {/if}
  </div>
  {#if playing}
    <EqualizerBars playing={true} />
  {:else}
    <span class="paused-icon">
      <Icon name="pause" size={14} />
    </span>
  {/if}
</div>

<style>
  .media-compact {
    width: 100%;
    height: 100%;
    padding: 0 12px 0 9px;
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .art {
    width: 20px;
    height: 20px;
    border-radius: var(--r-compact-art);
    background: var(--art-fallback);
    overflow: hidden;
    flex-shrink: 0;
  }

  .art-img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .paused-icon {
    color: var(--ink-dim);
    display: inline-flex;
    align-items: center;
  }
</style>
