import { boundFor, valueAt } from "./logic";
import type { Action, Setting, State } from "./types";

export interface AxisBounds {
  min: number;
  max: number;
  precision: number;
}

export interface GimbalBounds {
  pan: AxisBounds;
  tilt: AxisBounds;
  moveSpeed: AxisBounds;
  moveTime: AxisBounds;
  panTurn: AxisBounds;
  tiltTurn: AxisBounds;
}

export interface GimbalPose {
  pan: number;
  tilt: number;
}

export interface PadPoint {
  x: number;
  y: number;
}

export interface PadOffset {
  x: number;
  y: number;
}

export interface JogCommand {
  pan_speed: number;
  tilt_speed: number;
}

export type GimbalPadMode = "move" | "jog";

export type GimbalNudge = "left" | "right" | "up" | "down";

export type JogEndReason = "pointerup" | "pointercancel" | "lostcapture" | "blur" | "hidden" | "escape" | "stop" | "unmount";

export const GIMBAL_NUDGE_STEP = 5;

const FALLBACK_PAN: AxisBounds = { min: -150, max: 150, precision: 0.1 };
const FALLBACK_TILT: AxisBounds = { min: -70, max: 90, precision: 0.1 };
const FALLBACK_SPEED: AxisBounds = { min: 1, max: 100, precision: 0.1 };
const FALLBACK_TIME: AxisBounds = { min: 0.5, max: 10, precision: 0.1 };
const FALLBACK_TURN: AxisBounds = { min: -178, max: 178, precision: 0.1 };

export const FALLBACK_GIMBAL_BOUNDS: GimbalBounds = {
  pan: FALLBACK_PAN,
  tilt: FALLBACK_TILT,
  moveSpeed: FALLBACK_SPEED,
  moveTime: FALLBACK_TIME,
  panTurn: FALLBACK_TURN,
  tiltTurn: FALLBACK_TURN,
};

export function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

function precisionDigits(precision: number): number {
  const text = String(precision);
  const exponent = text.match(/e-(\d+)/);
  if (exponent) {
    return clamp(Number(exponent[1]), 0, 6);
  }
  const dot = text.indexOf(".");
  if (dot >= 0) {
    return clamp(text.length - dot - 1, 0, 6);
  }
  return 0;
}

export function roundTo(value: number, precision: number): number {
  const digits = precisionDigits(precision);
  return Number(value.toFixed(digits));
}

function boundAxis(setting: Setting | undefined, fallback: AxisBounds): AxisBounds {
  const minimum = setting ? boundFor(setting, "min") : undefined;
  const maximum = setting ? boundFor(setting, "max") : undefined;
  const precision = setting ? boundFor(setting, "precision") : undefined;
  return {
    min: minimum ?? fallback.min,
    max: maximum ?? fallback.max,
    precision: precision && precision > 0 ? precision : fallback.precision,
  };
}

export function gimbalBounds(actions: Record<string, Action>): GimbalBounds {
  const move = actions["gimbal.move"];
  const turn = actions["gimbal.turn"];
  return {
    pan: boundAxis(move?.params.pan, FALLBACK_PAN),
    tilt: boundAxis(move?.params.tilt, FALLBACK_TILT),
    moveSpeed: boundAxis(move?.params.speed, FALLBACK_SPEED),
    moveTime: boundAxis(move?.params.time, FALLBACK_TIME),
    panTurn: boundAxis(turn?.params.pan_speed, FALLBACK_TURN),
    tiltTurn: boundAxis(turn?.params.tilt_speed, FALLBACK_TURN),
  };
}

export function clampPose(pose: GimbalPose, bounds: GimbalBounds): GimbalPose {
  return {
    pan: roundTo(clamp(pose.pan, bounds.pan.min, bounds.pan.max), bounds.pan.precision),
    tilt: roundTo(clamp(pose.tilt, bounds.tilt.min, bounds.tilt.max), bounds.tilt.precision),
  };
}

export function liveGimbalPose(state: State | null | undefined): GimbalPose {
  const pan = valueAt(state, "gimbal.pan");
  const tilt = valueAt(state, "gimbal.tilt");
  return {
    pan: typeof pan === "number" && Number.isFinite(pan) ? pan : 0,
    tilt: typeof tilt === "number" && Number.isFinite(tilt) ? tilt : 0,
  };
}

export function pointFromAngles(pose: GimbalPose, bounds: GimbalBounds): PadPoint {
  const panSpan = bounds.pan.max - bounds.pan.min;
  const tiltSpan = bounds.tilt.max - bounds.tilt.min;
  return {
    x: clamp(panSpan > 0 ? (pose.pan - bounds.pan.min) / panSpan : 0.5, 0, 1),
    y: clamp(tiltSpan > 0 ? (bounds.tilt.max - pose.tilt) / tiltSpan : 0.5, 0, 1),
  };
}

export function anglesFromPoint(point: PadPoint, bounds: GimbalBounds): GimbalPose {
  const panSpan = bounds.pan.max - bounds.pan.min;
  const tiltSpan = bounds.tilt.max - bounds.tilt.min;
  const x = clamp(point.x, 0, 1);
  const y = clamp(point.y, 0, 1);
  return clampPose(
    {
      pan: bounds.pan.min + x * panSpan,
      tilt: bounds.tilt.max - y * tiltSpan,
    },
    bounds,
  );
}

export function pointFromClient(
  clientX: number,
  clientY: number,
  rect: { left: number; top: number; width: number; height: number },
): PadPoint {
  return {
    x: clamp(rect.width > 0 ? (clientX - rect.left) / rect.width : 0.5, 0, 1),
    y: clamp(rect.height > 0 ? (clientY - rect.top) / rect.height : 0.5, 0, 1),
  };
}

export function offsetFromCenter(point: PadPoint): PadOffset {
  return {
    x: clamp(point.x * 2 - 1, -1, 1),
    y: clamp(point.y * 2 - 1, -1, 1),
  };
}

export function nudgePose(pose: GimbalPose, key: GimbalNudge, step: number, bounds: GimbalBounds): GimbalPose {
  const delta = Math.abs(step);
  if (key === "left") {
    return clampPose({ pan: pose.pan - delta, tilt: pose.tilt }, bounds);
  }
  if (key === "right") {
    return clampPose({ pan: pose.pan + delta, tilt: pose.tilt }, bounds);
  }
  if (key === "up") {
    return clampPose({ pan: pose.pan, tilt: pose.tilt + delta }, bounds);
  }
  return clampPose({ pan: pose.pan, tilt: pose.tilt - delta }, bounds);
}

export function moveParams(pose: GimbalPose, bounds: GimbalBounds, time?: number): Record<string, unknown> {
  const clamped = clampPose(pose, bounds);
  const params: Record<string, unknown> = { pan: clamped.pan, tilt: clamped.tilt };
  if (time !== undefined && Number.isFinite(time)) {
    params.time = roundTo(clamp(time, bounds.moveTime.min, bounds.moveTime.max), bounds.moveTime.precision);
  }
  return params;
}

function turnMagnitude(axis: AxisBounds): number {
  return Math.max(Math.abs(axis.min), Math.abs(axis.max));
}

export function jogCommand(offset: PadOffset, speedPercent: number, bounds: GimbalBounds): JogCommand | null {
  const percent = clamp(speedPercent, bounds.moveSpeed.min, bounds.moveSpeed.max) / bounds.moveSpeed.max;
  const x = clamp(offset.x, -1, 1);
  const y = clamp(offset.y, -1, 1);
  const pan = roundTo(
    clamp(x * turnMagnitude(bounds.panTurn) * percent, bounds.panTurn.min, bounds.panTurn.max),
    bounds.panTurn.precision,
  );
  const tilt = roundTo(
    clamp(-y * turnMagnitude(bounds.tiltTurn) * percent, bounds.tiltTurn.min, bounds.tiltTurn.max),
    bounds.tiltTurn.precision,
  );
  if (Math.abs(pan) < 0.05 && Math.abs(tilt) < 0.05) {
    return null;
  }
  return { pan_speed: pan, tilt_speed: tilt };
}

export function jogParams(command: JogCommand): Record<string, unknown> {
  return { pan_speed: command.pan_speed, tilt_speed: command.tilt_speed };
}

export function gimbalTrackingMode(state: State | null | undefined): string | null {
  const mode = valueAt(state, "tracking.mode");
  return typeof mode === "string" ? mode : null;
}

export function gimbalNeedsTrackingStep(state: State | null | undefined): boolean {
  if (!state) {
    return false;
  }
  return gimbalTrackingMode(state) !== "static";
}

export interface JogCallbacks {
  onTurn: (command: JogCommand) => void;
  onStop: () => void;
}

export class GimbalJogSession {
  private active = false;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private readonly holdDelayMs: number;
  private readonly throttleMs: number;

  constructor(
    private readonly callbacks: JogCallbacks,
    options: { holdDelayMs?: number; throttleMs?: number } = {},
  ) {
    this.holdDelayMs = options.holdDelayMs ?? 200;
    this.throttleMs = options.throttleMs ?? 150;
  }

  get isActive(): boolean {
    return this.active;
  }

  start(provider: () => JogCommand | null): void {
    if (this.active) {
      return;
    }
    this.active = true;
    this.timer = setTimeout(() => this.tick(provider), this.holdDelayMs);
  }

  private tick(provider: () => JogCommand | null): void {
    this.timer = null;
    if (!this.active) {
      return;
    }
    const command = provider();
    if (command) {
      this.callbacks.onTurn(command);
    }
    if (!this.active) {
      return;
    }
    this.timer = setTimeout(() => this.tick(provider), this.throttleMs);
  }

  finish(_reason: JogEndReason): boolean {
    if (!this.active) {
      return false;
    }
    this.active = false;
    if (this.timer !== null) {
      clearTimeout(this.timer);
      this.timer = null;
    }
    this.callbacks.onStop();
    return true;
  }
}

export function formatAngle(value: number, bounds: AxisBounds): string {
  return `${roundTo(value, bounds.precision).toFixed(precisionDigits(bounds.precision))}°`;
}
