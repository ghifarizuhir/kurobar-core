export type NotchState =
  | "mini"
  | "idle"
  | "media"
  | "volume"
  | "peek"
  | "task"
  | "expanded";

export interface NotchGeometry {
  width: number;
  height: number;
  radius: number;
  earSize: number;
}

export const OVERLAY_WIDTH = 560;
export const HOVER_OPEN_MS = 140;
export const MINI_HOVER_OPEN_MS = 480;
export const EXIT_GRACE_MS = 300;

export const NOTCH_GEOMETRY: Record<NotchState, NotchGeometry> = {
  mini: { width: 96, height: 6, radius: 3, earSize: 0 },
  idle: { width: 150, height: 30, radius: 15, earSize: 10 },
  media: { width: 220, height: 32, radius: 16, earSize: 10 },
  volume: { width: 250, height: 34, radius: 17, earSize: 10 },
  peek: { width: 320, height: 38, radius: 19, earSize: 10 },
  task: { width: 420, height: 60, radius: 26, earSize: 10 },
  expanded: { width: 520, height: 265, radius: 32, earSize: 10 },
};
