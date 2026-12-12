<script module lang="ts">
  import playSvg from "../assets/icons/play.svg?raw";
  import pauseSvg from "../assets/icons/pause.svg?raw";
  import nextSvg from "../assets/icons/next.svg?raw";
  import prevSvg from "../assets/icons/prev.svg?raw";
  import shuffleSvg from "../assets/icons/shuffle.svg?raw";
  import repeatSvg from "../assets/icons/repeat.svg?raw";
  import volumeHighSvg from "../assets/icons/volume-high.svg?raw";
  import volumeMuteSvg from "../assets/icons/volume-mute.svg?raw";
  import bluetoothSvg from "../assets/icons/bluetooth.svg?raw";
  import capslockSvg from "../assets/icons/capslock.svg?raw";
  import batteryBoltSvg from "../assets/icons/battery-bolt.svg?raw";
  import notesSvg from "../assets/icons/notes.svg?raw";
  import bellReminderSvg from "../assets/icons/bell-reminder.svg?raw";
  import sparklesAiSvg from "../assets/icons/sparkles-ai.svg?raw";
  import settingsSvg from "../assets/icons/settings.svg?raw";
  import checkSvg from "../assets/icons/check.svg?raw";
  import closeSvg from "../assets/icons/close.svg?raw";
  import aiClaudeSvg from "../assets/icons/ai-claude.svg?raw";
  import aiOpenaiSvg from "../assets/icons/ai-openai.svg?raw";
  import aiGeminiSvg from "../assets/icons/ai-gemini.svg?raw";
  import aiOpenrouterSvg from "../assets/icons/ai-openrouter.svg?raw";
  import aiCursorSvg from "../assets/icons/ai-cursor.svg?raw";
  import musicSvg from "../assets/icons/music.svg?raw";
  import micSvg from "../assets/icons/mic.svg?raw";
  import plusSvg from "../assets/icons/plus.svg?raw";
  import copySvg from "../assets/icons/copy.svg?raw";

  const ICONS = {
    play: playSvg,
    pause: pauseSvg,
    next: nextSvg,
    prev: prevSvg,
    shuffle: shuffleSvg,
    repeat: repeatSvg,
    "volume-high": volumeHighSvg,
    "volume-mute": volumeMuteSvg,
    bluetooth: bluetoothSvg,
    capslock: capslockSvg,
    "battery-bolt": batteryBoltSvg,
    notes: notesSvg,
    "bell-reminder": bellReminderSvg,
    "sparkles-ai": sparklesAiSvg,
    settings: settingsSvg,
    check: checkSvg,
    close: closeSvg,
    "ai-claude": aiClaudeSvg,
    "ai-openai": aiOpenaiSvg,
    "ai-gemini": aiGeminiSvg,
    "ai-openrouter": aiOpenrouterSvg,
    "ai-cursor": aiCursorSvg,
    music: musicSvg,
    mic: micSvg,
    plus: plusSvg,
    copy: copySvg,
  } as const;

  export type IconName = keyof typeof ICONS;
</script>

<script lang="ts">

  interface Props {
    name: IconName;
    size?: number;
  }

  let { name, size = 15 }: Props = $props();
  let rawSvg = $derived(ICONS[name]);
</script>

<span
  class="icon-wrap"
  style:width={`${size}px`}
  style:height={`${size}px`}
  aria-hidden="true"
>
  {@html rawSvg}
</span>

<style>
  .icon-wrap {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .icon-wrap :global(svg) {
    width: 100%;
    height: 100%;
    display: block;
  }
</style>
