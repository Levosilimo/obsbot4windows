import { describe, expect, it, vi } from "vitest";
import {
  FALLBACK_GIMBAL_BOUNDS,
  GIMBAL_NUDGE_STEP,
  GimbalJogSession,
  anglesFromPoint,
  clampPose,
  formatAngle,
  gimbalBounds,
  gimbalNeedsTrackingStep,
  gimbalTrackingMode,
  jogCommand,
  jogParams,
  liveGimbalPose,
  moveParams,
  nudgePose,
  offsetFromCenter,
  pointFromAngles,
  pointFromClient,
  type JogEndReason,
} from "./gimbal";
import type { Action, Setting, State } from "./types";

function numberSetting(overrides: Partial<Setting>): Setting {
  return { type: "number", label: "", readonly: false, ...overrides };
}

const actions: Record<string, Action> = {
  "gimbal.move": {
    label: "Move",
    params: {
      pan: numberSetting({ min: -150, max: 150, precision: 0.1 }),
      tilt: numberSetting({ min: -70, max: 90, precision: 0.1 }),
      speed: numberSetting({ min: 1, max: 100 }),
      time: numberSetting({ min: 0.5, max: 10, step: 0.1 }),
    },
  },
  "gimbal.turn": {
    label: "Turn",
    params: {
      pan_speed: numberSetting({ min: -178, max: 178, precision: 0.1 }),
      tilt_speed: numberSetting({ min: -178, max: 178, precision: 0.1 }),
      keep: { type: "bool", label: "", readonly: false },
    },
  },
  "gimbal.stop": { label: "Stop", params: {} },
};

const bounds = gimbalBounds(actions);

function stateWithTracking(mode: string): State {
  return { available: true, pending: {}, unread: [], tracking: { mode }, gimbal: { pan: 12, tilt: -8 } };
}

describe("gimbal bounds", () => {
  it("takes pan, tilt, speed, time and turn bounds from the description", () => {
    expect(bounds.pan).toEqual({ min: -150, max: 150, precision: 0.1 });
    expect(bounds.tilt).toEqual({ min: -70, max: 90, precision: 0.1 });
    expect(bounds.moveSpeed).toEqual({ min: 1, max: 100, precision: 0.1 });
    expect(bounds.moveTime).toEqual({ min: 0.5, max: 10, precision: 0.1 });
    expect(bounds.panTurn).toEqual({ min: -178, max: 178, precision: 0.1 });
    expect(bounds.tiltTurn).toEqual({ min: -178, max: 178, precision: 0.1 });
  });

  it("falls back only when the described action is missing", () => {
    expect(gimbalBounds({})).toEqual(FALLBACK_GIMBAL_BOUNDS);
  });
});

describe("gimbal pad geometry", () => {
  it("maps the pad edges to the described bounds and the center to the midpoint", () => {
    expect(anglesFromPoint({ x: 0, y: 0 }, bounds)).toEqual({ pan: -150, tilt: 90 });
    expect(anglesFromPoint({ x: 1, y: 1 }, bounds)).toEqual({ pan: 150, tilt: -70 });
    expect(anglesFromPoint({ x: 0.5, y: 0.5 }, bounds)).toEqual({ pan: 0, tilt: 10 });
  });

  it("clamps out-of-range clicks and rounds to the described precision", () => {
    expect(anglesFromPoint({ x: -2, y: 4 }, bounds)).toEqual({ pan: -150, tilt: -70 });
    const pose = anglesFromPoint({ x: 0.12345, y: 0.54321 }, bounds);
    expect(pose).toEqual({ pan: -113, tilt: 3.1 });
  });

  it("round-trips a live pose through the pad and back", () => {
    const pose = { pan: 25, tilt: -15 };
    const point = pointFromAngles(pose, bounds);
    expect(anglesFromPoint(point, bounds)).toEqual(pose);
    expect(pointFromAngles({ pan: 999, tilt: -999 }, bounds)).toEqual({ x: 1, y: 1 });
  });

  it("maps client coordinates through the pad rectangle and clamps outside it", () => {
    const rect = { left: 100, top: 50, width: 200, height: 100 };
    expect(pointFromClient(200, 100, rect)).toEqual({ x: 0.5, y: 0.5 });
    expect(pointFromClient(50, 250, rect)).toEqual({ x: 0, y: 1 });
    expect(pointFromClient(400, -10, rect)).toEqual({ x: 1, y: 0 });
  });

  it("clamps poses and offsets", () => {
    expect(clampPose({ pan: 500, tilt: -500 }, bounds)).toEqual({ pan: 150, tilt: -70 });
    expect(offsetFromCenter({ x: 0, y: 1 })).toEqual({ x: -1, y: 1 });
    expect(offsetFromCenter({ x: 0.5, y: 0.5 })).toEqual({ x: 0, y: 0 });
  });

  it("reads the live pose safely", () => {
    expect(liveGimbalPose(stateWithTracking("static"))).toEqual({ pan: 12, tilt: -8 });
    expect(liveGimbalPose(null)).toEqual({ pan: 0, tilt: 0 });
  });

  it("formats angles using the described precision", () => {
    expect(formatAngle(-12.34, bounds.pan)).toBe("-12.3°");
    expect(formatAngle(90, bounds.tilt)).toBe("90.0°");
  });
});

describe("gimbal keyboard nudges", () => {
  it("nudges pan and tilt by 5 degrees in the arrow direction", () => {
    const start = { pan: 10, tilt: 20 };
    expect(nudgePose(start, "left", GIMBAL_NUDGE_STEP, bounds)).toEqual({ pan: 5, tilt: 20 });
    expect(nudgePose(start, "right", GIMBAL_NUDGE_STEP, bounds)).toEqual({ pan: 15, tilt: 20 });
    expect(nudgePose(start, "up", GIMBAL_NUDGE_STEP, bounds)).toEqual({ pan: 10, tilt: 25 });
    expect(nudgePose(start, "down", GIMBAL_NUDGE_STEP, bounds)).toEqual({ pan: 10, tilt: 15 });
  });

  it("clamps nudges at the described edges", () => {
    expect(nudgePose({ pan: 148, tilt: 88 }, "right", GIMBAL_NUDGE_STEP, bounds)).toEqual({ pan: 150, tilt: 88 });
    expect(nudgePose({ pan: 0, tilt: 89 }, "up", GIMBAL_NUDGE_STEP, bounds)).toEqual({ pan: 0, tilt: 90 });
    expect(nudgePose({ pan: -148, tilt: 0 }, "left", GIMBAL_NUDGE_STEP, bounds)).toEqual({ pan: -150, tilt: 0 });
    expect(nudgePose({ pan: 0, tilt: -68 }, "down", GIMBAL_NUDGE_STEP, bounds)).toEqual({ pan: 0, tilt: -70 });
  });
});

describe("gimbal command construction", () => {
  it("builds gimbal.move with pan and tilt only, never mixing speed with time", () => {
    const withoutTime = moveParams({ pan: 10, tilt: -5 }, bounds);
    expect(withoutTime).toEqual({ pan: 10, tilt: -5 });
    expect("speed" in withoutTime).toBe(false);

    const withTime = moveParams({ pan: 10.04, tilt: -5.06 }, bounds, 2);
    expect(withTime).toEqual({ pan: 10, tilt: -5.1, time: 2 });
    expect("speed" in withTime).toBe(false);
  });

  it("clamps the move duration and pose", () => {
    expect(moveParams({ pan: 500, tilt: -500 }, bounds, 0.1)).toEqual({ pan: 150, tilt: -70, time: 0.5 });
    expect(moveParams({ pan: 0, tilt: 0 }, bounds, 99)).toEqual({ pan: 0, tilt: 0, time: 10 });
  });

  it("maps pad offset and speed percent to gimbal.turn pan_speed and tilt_speed", () => {
    expect(jogCommand({ x: 1, y: 0 }, 100, bounds)).toEqual({ pan_speed: 178, tilt_speed: 0 });
    expect(jogCommand({ x: 0, y: -1 }, 100, bounds)).toEqual({ pan_speed: 0, tilt_speed: 178 });
    expect(jogCommand({ x: -0.5, y: 0.5 }, 50, bounds)).toEqual({ pan_speed: -44.5, tilt_speed: -44.5 });
    expect(jogCommand({ x: 0, y: 0 }, 100, bounds)).toBeNull();
    expect(jogCommand({ x: 1, y: 0 }, 0, bounds)).toEqual({ pan_speed: 1.8, tilt_speed: 0 });
  });

  it("clamps jog speeds to the described bounds", () => {
    const small = gimbalBounds({
      ...actions,
      "gimbal.turn": {
        label: "Turn",
        params: {
          pan_speed: numberSetting({ min: -50, max: 50, precision: 0.1 }),
          tilt_speed: numberSetting({ min: 0, max: 20, precision: 0.1 }),
        },
      },
    });
    expect(jogCommand({ x: 1, y: -1 }, 100, small)).toEqual({ pan_speed: 50, tilt_speed: 20 });
    expect(jogCommand({ x: -1, y: 1 }, 100, small)).toEqual({ pan_speed: -50, tilt_speed: 0 });
  });

  it("builds gimbal.turn params with only the two speeds", () => {
    expect(jogParams({ pan_speed: 30, tilt_speed: -12.5 })).toEqual({ pan_speed: 30, tilt_speed: -12.5 });
  });
});

describe("gimbal tracking branch", () => {
  it("needs the tracking prompt only when the camera is tracking and state is known", () => {
    expect(gimbalTrackingMode(stateWithTracking("normal"))).toBe("normal");
    expect(gimbalNeedsTrackingStep(stateWithTracking("normal"))).toBe(true);
    expect(gimbalNeedsTrackingStep(stateWithTracking("static"))).toBe(false);
    expect(gimbalNeedsTrackingStep(null)).toBe(false);
    expect(gimbalTrackingMode({ available: true, pending: {}, unread: [] })).toBeNull();
  });
});

describe("gimbal jog session safety", () => {
  it("starts turning only after the hold delay and throttles commands", () => {
    vi.useFakeTimers();
    const onTurn = vi.fn();
    const onStop = vi.fn();
    const session = new GimbalJogSession({ onTurn, onStop }, { holdDelayMs: 200, throttleMs: 150 });
    const command = { pan_speed: 30, tilt_speed: 0 };
    session.start(() => command);

    vi.advanceTimersByTime(199);
    expect(onTurn).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(onTurn).toHaveBeenCalledTimes(1);
    expect(onTurn).toHaveBeenLastCalledWith(command);

    vi.advanceTimersByTime(149);
    expect(onTurn).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(1);
    expect(onTurn).toHaveBeenCalledTimes(2);

    vi.advanceTimersByTime(900);
    expect(onTurn.mock.calls.length).toBeGreaterThanOrEqual(6);
    expect(onTurn.mock.calls.length).toBeLessThanOrEqual(8);

    expect(session.finish("pointerup")).toBe(true);
    expect(onStop).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(1000);
    expect(onTurn.mock.calls.length).toBeLessThanOrEqual(8);
    expect(session.finish("pointerup")).toBe(false);
    expect(onStop).toHaveBeenCalledTimes(1);
    vi.useRealTimers();
  });

  it.each<JogEndReason>(["pointerup", "pointercancel", "lostcapture", "blur", "hidden", "escape", "stop", "unmount"])(
    "emits one best-effort stop on %s and cancels pending turns",
    (reason) => {
      vi.useFakeTimers();
      const onTurn = vi.fn();
      const onStop = vi.fn();
      const session = new GimbalJogSession({ onTurn, onStop }, { holdDelayMs: 200, throttleMs: 150 });
      session.start(() => ({ pan_speed: 10, tilt_speed: 0 }));
      vi.advanceTimersByTime(250);
      expect(onTurn).toHaveBeenCalledTimes(1);
      expect(session.finish(reason)).toBe(true);
      expect(onStop).toHaveBeenCalledTimes(1);
      vi.advanceTimersByTime(1000);
      expect(onTurn).toHaveBeenCalledTimes(1);
      vi.useRealTimers();
    },
  );

  it("cancels the hold delay on finish and sends no turn", () => {
    vi.useFakeTimers();
    const onTurn = vi.fn();
    const onStop = vi.fn();
    const session = new GimbalJogSession({ onTurn, onStop }, { holdDelayMs: 200, throttleMs: 150 });
    session.start(() => ({ pan_speed: 10, tilt_speed: 0 }));
    vi.advanceTimersByTime(100);
    expect(session.finish("escape")).toBe(true);
    vi.advanceTimersByTime(1000);
    expect(onTurn).not.toHaveBeenCalled();
    expect(onStop).toHaveBeenCalledTimes(1);
    vi.useRealTimers();
  });

  it("does not emit a turn for a zero command while still honoring the hold lifecycle", () => {
    vi.useFakeTimers();
    const onTurn = vi.fn();
    const onStop = vi.fn();
    const session = new GimbalJogSession({ onTurn, onStop }, { holdDelayMs: 200, throttleMs: 150 });
    session.start(() => null);
    vi.advanceTimersByTime(500);
    expect(onTurn).not.toHaveBeenCalled();
    session.finish("unmount");
    expect(onStop).toHaveBeenCalledTimes(1);
    vi.useRealTimers();
  });

  it("ignores repeated starts and stops when idle", () => {
    vi.useFakeTimers();
    const onTurn = vi.fn();
    const onStop = vi.fn();
    const session = new GimbalJogSession({ onTurn, onStop }, { holdDelayMs: 200, throttleMs: 150 });
    expect(session.finish("blur")).toBe(false);
    expect(onStop).not.toHaveBeenCalled();
    session.start(() => ({ pan_speed: 10, tilt_speed: 0 }));
    session.start(() => ({ pan_speed: 20, tilt_speed: 0 }));
    vi.advanceTimersByTime(200);
    expect(onTurn).toHaveBeenCalledTimes(1);
    expect(onTurn).toHaveBeenCalledWith({ pan_speed: 10, tilt_speed: 0 });
    session.finish("unmount");
    vi.useRealTimers();
  });
});
