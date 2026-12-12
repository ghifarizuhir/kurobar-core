export interface SpringConfig {
  /** Angular frequency omega (rad/s). Higher = faster snap. */
  omega: number;
  /** Damping ratio zeta. < 1 = bouncy overshoot, 1 = critically damped (smooth). */
  zeta: number;
}

export const SpringPresets = {
  /** Opening / expansion (~7% overshoot) */
  Bouncy: { omega: 16.5, zeta: 0.64 },
  /** Micro-interactions (~11% overshoot) */
  Snappy: { omega: 20.0, zeta: 0.58 },
  /** Closing / collapse (zero overshoot) */
  Smooth: { omega: 18.0, zeta: 1.0 },
} as const satisfies Record<string, SpringConfig>;

export interface SpringState {
  value: number;
  velocity: number;
}

/**
 * Semi-implicit Euler damped harmonic oscillator step.
 * Clamps dt to avoid instability after frame drops.
 */
export function stepSpring(
  state: SpringState,
  target: number,
  config: SpringConfig,
  dtSeconds: number
): SpringState {
  const dt = Math.min(Math.max(dtSeconds, 0), 0.05);
  const { omega, zeta } = config;
  const displacement = state.value - target;
  const accel = -omega * omega * displacement - 2 * zeta * omega * state.velocity;
  const velocity = state.velocity + accel * dt;
  const value = state.value + velocity * dt;
  return { value, velocity };
}

export function isSpringSettled(
  state: SpringState,
  target: number,
  epsilon = 0.25,
  velEpsilon = 0.5
): boolean {
  return (
    Math.abs(state.value - target) <= epsilon &&
    Math.abs(state.velocity) <= velEpsilon
  );
}
