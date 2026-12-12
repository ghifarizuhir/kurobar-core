<script lang="ts">
  import Icon from "./Icon.svelte";
  import MiniSlider from "./MiniSlider.svelte";

  export interface MediaSnapshot {
    has_media: boolean;
    playing: boolean;
    title: string;
    artist: string;
    source_app: string;
    art_url?: string;
    position_secs: number;
    duration_secs: number;
    shuffle: boolean;
    repeat: boolean;
  }

  interface Props {
    media: MediaSnapshot;
    onAction: (action: string, positionSecs?: number) => void;
    onDraggingChange?: (dragging: boolean) => void;
  }

  let { media, onAction, onDraggingChange }: Props = $props();
  let imgFailed = $state(false);

  $effect(() => {
    void media.art_url;
    imgFailed = false;
  });

  function fmtTime(secs: number): string {
    const m = Math.floor(secs / 60);
    const s = secs % 60;
    return `${m}:${s.toString().padStart(2, "0")}`;
  }
</script>

<section class="media-card">
  {#if !media.has_media}
    <div class="empty-media">
      <div class="art-box empty">
        <Icon name="play" size={18} />
      </div>
      <div class="empty-copy">
        <div class="title">No media playing</div>
        <div class="artist">Play Spotify, YouTube, or any MPRIS player</div>
      </div>
    </div>
  {:else}
    <div class="top-row">
      <div class="art-box">
        {#if media.art_url && !imgFailed}
          <img
            src={media.art_url}
            alt={media.title}
            class="art-img"
            onerror={() => (imgFailed = true)}
          />
        {:else}
          <Icon name={media.playing ? "play" : "pause"} size={20} />
        {/if}
      </div>
      <div class="meta">
        <div class="title">{media.title}</div>
        <div class="artist">{media.artist || "Unknown Artist"}</div>
        <div class="app">{media.source_app || "Media"}</div>
      </div>
    </div>

    <div class="timeline-row">
      <span class="ts tnum">{fmtTime(media.position_secs)}</span>
      <MiniSlider
        value={media.position_secs}
        max={Math.max(1, media.duration_secs)}
        onChange={(pos) => onAction("seek", pos)}
        {onDraggingChange}
      />
      <span class="ts right tnum">{fmtTime(media.duration_secs)}</span>
    </div>

    <div class="transport">
      <button
        type="button"
        class="tbtn sm"
        class:lit={media.shuffle}
        aria-label="Shuffle"
        onclick={() => onAction("shuffle")}
      >
        <Icon name="shuffle" size={15} />
      </button>
      <button
        type="button"
        class="tbtn md"
        aria-label="Previous"
        onclick={() => onAction("prev")}
      >
        <Icon name="prev" size={17} />
      </button>
      <button
        type="button"
        class="tbtn lg"
        aria-label={media.playing ? "Pause" : "Play"}
        onclick={() => onAction("play_pause")}
      >
        <Icon name={media.playing ? "pause" : "play"} size={20} />
      </button>
      <button
        type="button"
        class="tbtn md"
        aria-label="Next"
        onclick={() => onAction("next")}
      >
        <Icon name="next" size={17} />
      </button>
      <button
        type="button"
        class="tbtn sm"
        class:lit={media.repeat}
        aria-label="Repeat"
        onclick={() => onAction("repeat")}
      >
        <Icon name="repeat" size={15} />
      </button>
    </div>
  {/if}
</section>

<style>
  .media-card {
    width: 100%;
    height: 140px;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 8px;
  }

  .empty-media {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .top-row {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .art-box {
    width: 58px;
    height: 58px;
    border-radius: var(--r-big-art);
    background: var(--art-fallback);
    color: var(--ink-dim);
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
    flex-shrink: 0;
  }

  .art-img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .art-box.empty {
    opacity: 0.7;
  }

  .meta {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .title {
    font-size: 15px;
    font-weight: 600;
    line-height: 1.25;
    color: var(--ink-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .artist {
    font-size: 13px;
    color: var(--ink-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .app {
    font-size: 11px;
    font-weight: 600;
    color: var(--ink-faint);
    text-transform: capitalize;
  }

  .timeline-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .ts {
    width: 42px;
    font-size: 11px;
    font-weight: 600;
    color: var(--ink-dim);
    flex-shrink: 0;
  }

  .ts.right {
    text-align: right;
  }

  .transport {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
  }

  .tbtn {
    border: 0;
    border-radius: var(--r-icon-btn);
    background: transparent;
    color: var(--ink-primary);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: background-color 120ms ease, transform 100ms ease, color 120ms ease;
  }

  .tbtn.sm {
    width: 34px;
    height: 34px;
    color: var(--ink-dim);
  }

  .tbtn.sm.lit {
    color: var(--accent);
  }

  .tbtn.md {
    width: 42px;
    height: 42px;
  }

  .tbtn.lg {
    width: 46px;
    height: 46px;
    background: var(--surface-card);
  }

  .tbtn:hover {
    background: var(--surface-card-strong);
  }

  .tbtn:active {
    transform: scale(0.86);
  }
</style>
