<script lang="ts">
  import { onDestroy } from "svelte";
  import { SpringPresets, stepSpring, type SpringState } from "../core/spring";
  import { reportPerf } from "../core/perf";

  export type BotState = "idle" | "listening" | "thinking" | "speaking" | "proactive";

  interface Props {
    botState?: BotState;
    active?: boolean;
    lookX?: number;
    lookY?: number;
  }

  let {
    botState = "idle",
    active = true,
    lookX = 0,
    lookY = 0,
  }: Props = $props();

  const PALETTE: Record<
    BotState,
    { bezelStroke: string; visorStroke: string; ear: string; earShadow: string; eye: string }
  > = {
    idle: {
      bezelStroke: "#a6b8ba",
      visorStroke: "#2d3238",
      ear: "#8b9d9f",
      earShadow: "#4b585a",
      eye: "#ffffff",
    },
    listening: {
      bezelStroke: "#0a84ff",
      visorStroke: "#1b3554",
      ear: "#6ee7ff",
      earShadow: "#2b5b6e",
      eye: "#6ee7ff",
    },
    thinking: {
      bezelStroke: "#bf5af2",
      visorStroke: "#3b2d4a",
      ear: "#c084fc",
      earShadow: "#5b3a70",
      eye: "#e9d5ff",
    },
    speaking: {
      bezelStroke: "#30d158",
      visorStroke: "#1c3d28",
      ear: "#30d158",
      earShadow: "#1b4d2b",
      eye: "#ffffff",
    },
    proactive: {
      bezelStroke: "#ff9f0a",
      visorStroke: "#3d2c12",
      ear: "#ff9f0a",
      earShadow: "#614210",
      eye: "#ffd166",
    },
  };

  let colors = $derived(PALETTE[botState]);

  let headX = $state(0);
  let headY = $state(0);
  let tiltDeg = $state(0);
  let earY = $state(0);
  let blinkScale = $state(1);

  let eyeBaseY = $state(34);
  let eyeHeight = $state(12);
  let eyeShiftX = $state(0);
  let earRot = $state(10);

  let earSpring: SpringState = { value: 0, velocity: 0 };
  let rafId: number | null = null;
  let lastTime = 0;
  let elapsed = 0;
  let blinkTimer: ReturnType<typeof setTimeout> | null = null;
  let blinkInnerTimer: ReturnType<typeof setTimeout> | null = null;

  function clearBlinkTimers() {
    if (blinkTimer) {
      clearTimeout(blinkTimer);
      blinkTimer = null;
    }
    if (blinkInnerTimer) {
      clearTimeout(blinkInnerTimer);
      blinkInnerTimer = null;
    }
  }

  function scheduleBlink() {
    if (!active) return;
    const delay = 2600 + Math.random() * 2200;
    blinkTimer = setTimeout(() => {
      blinkScale = 0.12;
      const doubleBlink = botState === "idle" && Math.random() < 0.28;
      blinkInnerTimer = setTimeout(() => {
        blinkScale = 1;
        if (doubleBlink && active) {
          blinkInnerTimer = setTimeout(() => {
            blinkScale = 0.12;
            blinkInnerTimer = setTimeout(() => {
              blinkScale = 1;
              scheduleBlink();
            }, 110);
          }, 110);
        } else {
          scheduleBlink();
        }
      }, 120);
    }, delay);
  }

  function startLoop() {
    if (rafId !== null || !active) return;
    lastTime = performance.now();
    const tick = (now: number) => {
      if (!active) {
        rafId = null;
        return;
      }
      const dt = Math.min((now - lastTime) / 1000, 0.05);
      lastTime = now;
      elapsed += dt;

      const freq = botState === "speaking" ? 6.5 : 2.1;
      const amp = botState === "speaking" ? 1.8 : 1.5;
      const targetHeadY = Math.sin(elapsed * freq) * amp + lookY * 2.5;
      const targetHeadX = lookX * 3.0;
      const targetTilt = Math.max(-2, Math.min(2, lookX * 2.0));

      const smooth = 1 - Math.exp(-15 * dt);
      headX = headX + (targetHeadX - headX) * smooth;
      headY = targetHeadY;
      tiltDeg = tiltDeg + (targetTilt - tiltDeg) * smooth;

      // Smoothly morph facial geometry & ears between states
      const targetEyeY = botState === "speaking" ? 26 : botState === "thinking" ? 29 : 34;
      const targetEyeH = botState === "listening" ? 13 : botState === "thinking" ? 9 : 12;
      const targetEyeShiftX = botState === "thinking" ? 3 : 0;
      const targetEarRot = botState === "listening" ? 14 : botState === "speaking" ? 15 : 10;

      eyeBaseY = eyeBaseY + (targetEyeY - eyeBaseY) * smooth;
      eyeHeight = eyeHeight + (targetEyeH - eyeHeight) * smooth;
      eyeShiftX = eyeShiftX + (targetEyeShiftX - eyeShiftX) * smooth;
      earRot = earRot + (targetEarRot - earRot) * smooth;

      // Lagged spring for detached floating ears
      const earLift = botState === "listening" ? -2.2 : 0;
      earSpring = stepSpring(earSpring, targetHeadY + earLift, SpringPresets.Bouncy, dt);
      earY = earSpring.value;

      rafId = requestAnimationFrame(tick);
    };
    rafId = requestAnimationFrame(tick);
  }

  $effect(() => {
    if (active) {
      reportPerf("vectorbot", `loop_start state=${botState}`);
      startLoop();
      if (!blinkTimer) scheduleBlink();
    } else {
      if (rafId !== null) {
        reportPerf("vectorbot", "loop_paused_idle_cpu_0");
        cancelAnimationFrame(rafId);
        rafId = null;
      }
      clearBlinkTimers();
    }
  });

  onDestroy(() => {
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      reportPerf("vectorbot", "unmounted_cpu_0");
    }
    clearBlinkTimers();
  });
</script>

<svg
  width="84"
  height="84"
  viewBox="0 0 84 84"
  class="vector-bot"
  aria-label={`VectorBot (${botState})`}
>
  <!-- Floating Detached Ears (Lagged Spring) -->
  <g transform={`translate(${headX * 0.65}, ${earY})`}>
    <rect
      class="bot-color"
      x="3.3"
      y="43.3"
      width="9"
      height="14"
      rx="4.5"
      fill={colors.earShadow}
      transform={`rotate(${-earRot} 7.8 50.3)`}
    />
    <rect
      class="bot-color"
      x="2.2"
      y="41.3"
      width="9"
      height="13"
      rx="4.5"
      fill={colors.ear}
      transform={`rotate(${-earRot} 6.7 47.8)`}
    />
    <rect
      class="bot-color"
      x="72.8"
      y="42.9"
      width="9"
      height="14"
      rx="4.5"
      fill={colors.earShadow}
      transform={`rotate(${earRot} 77.3 49.9)`}
    />
    <rect
      class="bot-color"
      x="71.9"
      y="40.9"
      width="9"
      height="13"
      rx="4.5"
      fill={colors.ear}
      transform={`rotate(${earRot} 76.4 47.4)`}
    />
  </g>

  <!-- 3/4 Depth Extrusion (0.3x Inverse Parallax) -->
  <rect
    x={16 - headX * 0.3}
    y={12 - headY * 0.3}
    width="58"
    height="54"
    rx="18"
    fill="var(--bot-depth)"
  />

  <!-- Front Bezel & Visor (1.0x Parallax + Subtle Micro-Tilt) -->
  <g transform={`translate(${headX}, ${headY}) rotate(${tiltDeg} 39 40)`}>
    <rect
      class="bot-color"
      x="10"
      y="13"
      width="58"
      height="54"
      rx="18"
      fill="var(--bot-bezel)"
      stroke={colors.bezelStroke}
      stroke-width="1.2"
    />
    <rect
      class="bot-color"
      x="16"
      y="19"
      width="46"
      height="42"
      rx="13"
      fill="var(--bot-visor)"
      stroke={colors.visorStroke}
      stroke-width="1"
    />
    <rect x="20" y="21" width="18" height="4" rx="2" fill="#ffffff" fill-opacity="0.15" />
  </g>

  <!-- Eyes (1.35x Parallax for Interior Visor Depth) -->
  <g transform={`translate(${headX * 1.35 + eyeShiftX}, ${headY * 1.35}) rotate(${tiltDeg} 39 40)`}>
    <rect
      class="bot-color"
      x="29"
      y={eyeBaseY + (eyeHeight * (1 - blinkScale)) / 2}
      width="6"
      height={Math.max(2, eyeHeight * blinkScale)}
      rx="3"
      fill={colors.eye}
    />
    <rect
      class="bot-color"
      x="44"
      y={eyeBaseY + (eyeHeight * (1 - blinkScale)) / 2}
      width="6"
      height={Math.max(2, eyeHeight * blinkScale)}
      rx="3"
      fill={colors.eye}
    />

    {#if botState === "thinking"}
      <circle cx="33" cy="47" r="2" fill="#c084fc" class="tdot d1" />
      <circle cx="40" cy="45" r="2" fill="#c084fc" class="tdot d2" />
      <circle cx="47" cy="47" r="2" fill="#e9d5ff" class="tdot d3" />
    {:else if botState === "speaking"}
      <rect x="30" y="44" width="3" height="8" rx="1.5" fill="#ffffff" class="seq s1" />
      <rect x="35" y="40" width="3" height="14" rx="1.5" fill="#ffffff" class="seq s2" />
      <rect x="40" y="42" width="3" height="11" rx="1.5" fill="#ffffff" class="seq s3" />
      <rect x="45" y="41" width="3" height="12" rx="1.5" fill="#ffffff" class="seq s4" />
    {/if}
  </g>
</svg>

<style>
  .vector-bot {
    display: block;
    flex-shrink: 0;
  }

  .bot-color {
    transition:
      stroke 200ms cubic-bezier(0.22, 1, 0.36, 1),
      fill 200ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .tdot {
    animation: dot-wave 0.9s ease-in-out infinite alternate;
  }
  .d1 {
    animation-delay: 0s;
  }
  .d2 {
    animation-delay: 0.2s;
  }
  .d3 {
    animation-delay: 0.4s;
  }

  @keyframes dot-wave {
    0% {
      opacity: 0.35;
      transform: translateY(1px);
    }
    100% {
      opacity: 1;
      transform: translateY(-2px);
    }
  }

  .seq {
    transform-origin: center 53px;
    animation: voice-eq 0.36s ease-in-out infinite alternate;
  }
  .s1 {
    animation-delay: 0s;
  }
  .s2 {
    animation-delay: 0.1s;
  }
  .s3 {
    animation-delay: 0.2s;
  }
  .s4 {
    animation-delay: 0.08s;
  }

  @keyframes voice-eq {
    0% {
      transform: scaleY(0.45);
    }
    100% {
      transform: scaleY(1);
    }
  }
</style>
