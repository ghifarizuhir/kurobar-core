import { safeInvoke } from "./tauri";

export interface TransitionMetrics {
  from: string;
  to: string;
  windowResizeMs: number;
  durationMs: number;
  frameCount: number;
  droppedFrames: number;
  maxFrameMs: number;
  avgFps: number;
}

export function reportPerf(tag: string, detail: string): void {
  const line = `[PERF][UI] ${tag}: ${detail}`;
  console.debug(line);
  void safeInvoke("perf_log", { tag, detail }).catch(() => {});
}

export function reportTransition(m: TransitionMetrics): void {
  const glitchFlag = m.droppedFrames > 0 || m.maxFrameMs > 28 ? "JANK" : "SMOOTH";
  reportPerf(
    `transition(${m.from}->${m.to})`,
    `${glitchFlag} resize=${m.windowResizeMs.toFixed(1)}ms total=${m.durationMs.toFixed(1)}ms frames=${m.frameCount} fps=${m.avgFps.toFixed(0)} maxFrame=${m.maxFrameMs.toFixed(1)}ms dropped=${m.droppedFrames}`
  );
}
