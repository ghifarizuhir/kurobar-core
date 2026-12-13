<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import type { Snippet } from "svelte";
  import {
    EXIT_GRACE_MS,
    HOVER_OPEN_MS,
    MINI_HOVER_OPEN_MS,
    NOTCH_GEOMETRY,
    type NotchState,
  } from "../core/types";
  import { reportPerf } from "../core/perf";

  interface Props {
    notchState: NotchState;
    pauseCollapse?: boolean;
    backgroundStyle?: string;
    onStateChange: (next: NotchState) => void;
    children?: Snippet;
  }

  let {
    notchState,
    pauseCollapse = false,
    backgroundStyle = "",
    onStateChange,
    children,
  }: Props = $props();

  let targetGeo = $derived(NOTCH_GEOMETRY[notchState]);

  let hoverTimer: ReturnType<typeof setTimeout> | null = null;
  let exitTimer: ReturnType<typeof setTimeout> | null = null;
  let shrinkTimer: ReturnType<typeof setTimeout> | null = null;
  let lastWindowSize = { width: 0, height: 0 };
  let prevNotchState: NotchState = "idle";
  let transitionStart = 0;
  let resizeMs = 0;

  const TRANSITION_MS = 240;
  const hasTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

  async function syncWindowSize(width: number, height: number): Promise<number> {
    if (!hasTauri) return 0;
    if (lastWindowSize.width === width && lastWindowSize.height === height) return 0;
    lastWindowSize = { width, height };
    const t0 = performance.now();
    try {
      const { invoke } = await import("@tauri-apps/api/core");
      await invoke("set_notch_bounds", { width, height });
    } catch {
      // Ignore in non-tauri browser preview
    }
    return performance.now() - t0;
  }

  async function handleStateTransition(next: NotchState) {
    const geo = NOTCH_GEOMETRY[next];
    const from = prevNotchState;
    prevNotchState = next;
    transitionStart = performance.now();
    resizeMs = 0;

    if (shrinkTimer) {
      clearTimeout(shrinkTimer);
      shrinkTimer = null;
    }

    if (geo.width > lastWindowSize.width || geo.height > lastWindowSize.height) {
      resizeMs = await syncWindowSize(geo.width, geo.height);
    } else if (geo.width < lastWindowSize.width || geo.height < lastWindowSize.height) {
      shrinkTimer = setTimeout(async () => {
        const shrinkTook = await syncWindowSize(geo.width, geo.height);
        const total = performance.now() - transitionStart;
        reportPerf(
          `transition(${from}->${next})`,
          `CSS_GPU resize=${(resizeMs + shrinkTook).toFixed(1)}ms total=${total.toFixed(1)}ms`
        );
      }, TRANSITION_MS + 20);
      return;
    }

    setTimeout(() => {
      const total = performance.now() - transitionStart;
      reportPerf(
        `transition(${from}->${next})`,
        `CSS_GPU resize=${resizeMs.toFixed(1)}ms total=${total.toFixed(1)}ms`
      );
    }, TRANSITION_MS + 20);
  }

  $effect(() => {
    void handleStateTransition(notchState);
  });

  function clearTimers() {
    if (hoverTimer) {
      clearTimeout(hoverTimer);
      hoverTimer = null;
    }
    if (exitTimer) {
      clearTimeout(exitTimer);
      exitTimer = null;
    }
  }

  function handleMouseEnter() {
    clearTimers();
    if (notchState !== "expanded") {
      const delay = notchState === "mini" ? MINI_HOVER_OPEN_MS : HOVER_OPEN_MS;
      hoverTimer = setTimeout(() => {
        onStateChange("expanded");
      }, delay);
    } else {
      onStateChange("expanded");
    }
  }

  function handleMouseLeave() {
    clearTimers();
    if (notchState === "expanded" && !pauseCollapse) {
      exitTimer = setTimeout(() => {
        onStateChange("idle");
      }, EXIT_GRACE_MS);
    }
  }

  function handleClick() {
    if (notchState !== "expanded") {
      clearTimers();
      onStateChange("expanded");
    }
  }

  function handleDocMouseLeave() {
    handleMouseLeave();
  }

  onMount(() => {
    document.addEventListener("mouseleave", handleDocMouseLeave);
  });

  onDestroy(() => {
    clearTimers();
    if (shrinkTimer) clearTimeout(shrinkTimer);
    if (typeof document !== "undefined") {
      document.removeEventListener("mouseleave", handleDocMouseLeave);
    }
  });
</script>

<div class="overlay-stage" class:flush-top={notchState === "mini"}>
  <div
    class="notch-anchor"
    role="presentation"
    onmouseenter={handleMouseEnter}
    onmouseleave={handleMouseLeave}
    onclick={handleClick}
  >
    <div
      class="notch-body"
      class:mini-flush={notchState === "mini"}
      style:width={`${targetGeo.width}px`}
      style:height={`${targetGeo.height}px`}
      style:border-radius={notchState === "mini" ? "0 0 4px 4px" : `${targetGeo.radius}px`}
      style:background={backgroundStyle || undefined}
    >
      {@render children?.()}
    </div>
  </div>
</div>

<style>
  .overlay-stage {
    width: 100%;
    padding-top: 0;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    pointer-events: none;
  }

  .notch-anchor {
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding: 6px 4px 6px;
    pointer-events: auto;
    cursor: pointer;
    transition: padding-top 200ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .overlay-stage.flush-top .notch-anchor {
    padding-top: 0;
  }

  .notch-body {
    background: var(--notch-fill);
    color: var(--ink-primary);
    overflow: hidden;
    position: relative;
    display: flex;
    flex-direction: column;
    border: 1px solid rgba(255, 255, 255, 0.12);
    contain: layout paint;
    transform: translateZ(0);
    transition:
      width 240ms cubic-bezier(0.22, 1, 0.36, 1),
      height 240ms cubic-bezier(0.22, 1, 0.36, 1),
      border-radius 240ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .notch-body.mini-flush {
    border-top: 0;
  }
</style>
