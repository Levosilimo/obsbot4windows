<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import {
    GIMBAL_NUDGE_STEP,
    GimbalJogSession,
    anglesFromPoint,
    clampPose,
    formatAngle,
    gimbalBounds,
    gimbalNeedsTrackingStep,
    gimbalTrackingMode,
    jogCommand,
    liveGimbalPose,
    moveParams,
    nudgePose,
    offsetFromCenter,
    pointFromAngles,
    pointFromClient,
    roundTo,
    type GimbalNudge,
    type GimbalPadMode,
    type GimbalPose,
    type JogCommand,
    type JogEndReason,
    type PadOffset,
    type PadPoint,
  } from "./gimbal";
  import type { Gate } from "./logic";
  import type { Action, State } from "./types";

  let {
    actions,
    cameraState,
    moveGate,
    turnGate,
    stopAllowed,
    stopReason = null,
    busy = false,
    compact = false,
    onMove,
    onJogStart,
    onJog,
    onStop,
  }: {
    actions: Record<string, Action>;
    cameraState: State | null;
    moveGate: Gate;
    turnGate: Gate;
    stopAllowed: boolean;
    stopReason?: string | null;
    busy?: boolean;
    compact?: boolean;
    onMove: (pose: GimbalPose, time?: number) => Promise<boolean>;
    onJogStart: () => Promise<boolean>;
    onJog: (command: JogCommand) => void | Promise<void>;
    onStop: () => void | Promise<void>;
  } = $props();

  let mode = $state<GimbalPadMode>("move");
  let speedPercent = $state(50);
  let durationText = $state("");
  let nudgeStep = $state(GIMBAL_NUDGE_STEP);
  let target = $state<GimbalPose | null>(null);
  let pointerDown = $state(false);
  let activePointer = $state<number | null>(null);
  let jogOffset = $state<PadOffset>({ x: 0, y: 0 });
  let jogging = $state(false);
  let sending = $state(false);
  let localError = $state<string | null>(null);
  let padEl = $state<HTMLDivElement | null>(null);

  const bounds = $derived(gimbalBounds(actions));
  const livePose = $derived(liveGimbalPose(cameraState));
  const livePoint = $derived(pointFromAngles(livePose, bounds));
  const targetPoint = $derived(target ? pointFromAngles(target, bounds) : null);
  const trackingMode = $derived(gimbalTrackingMode(cameraState));
  const trackingWarning = $derived(gimbalNeedsTrackingStep(cameraState));
  const moveAllowed = $derived(moveGate.allowed && !jogging);
  const turnAllowed = $derived(turnGate.allowed && !jogging);
  const interactAllowed = $derived(mode === "move" ? moveAllowed : turnAllowed);
  const gateReason = $derived(
    jogging || pointerDown ? null : mode === "move" ? moveGate.reason ?? null : turnGate.reason ?? null,
  );
  const jogMarkerPoint = $derived({
    x: 50 + jogOffset.x * 50,
    y: 50 + jogOffset.y * 50,
  });
  const speedBounds = $derived(bounds.moveSpeed);
  const durationBounds = $derived(bounds.moveTime);
  const nudgeSteps = [1, 5, 10];

  const session = new GimbalJogSession(
    {
      onTurn: (command) => {
        void Promise.resolve(onJog(command)).catch(() => {});
      },
      onStop: () => {
        jogging = false;
        void Promise.resolve(onStop()).catch(() => {});
      },
    },
    { holdDelayMs: 200, throttleMs: 150 },
  );

  function parseDuration(): { ok: true; value: number | undefined } | { ok: false; error: string } {
    const trimmed = durationText.trim();
    if (trimmed === "") {
      return { ok: true, value: undefined };
    }
    const value = Number(trimmed);
    if (!Number.isFinite(value)) {
      return { ok: false, error: "Enter a valid duration in seconds" };
    }
    if (value < durationBounds.min - 1e-9 || value > durationBounds.max + 1e-9) {
      return {
        ok: false,
        error: `Duration must be between ${durationBounds.min} and ${durationBounds.max} s`,
      };
    }
    return { ok: true, value: roundTo(value, durationBounds.precision) };
  }

  async function sendMove(pose: GimbalPose): Promise<boolean> {
    if (!moveAllowed || sending) {
      localError = moveGate.reason ?? "Another command is running";
      return false;
    }
    const parsed = parseDuration();
    if (!parsed.ok) {
      localError = parsed.error;
      return false;
    }
    localError = null;
    sending = true;
    try {
      const ok = await onMove(pose, parsed.value);
      if (ok) {
        target = null;
      }
      return ok;
    } finally {
      sending = false;
    }
  }

  function moveFromTarget(): void {
    if (!target) {
      return;
    }
    const pose = target;
    void sendMove(pose);
  }

  function centerGimbal(): void {
    if (!moveAllowed || sending) {
      return;
    }
    const center = clampPose({ pan: 0, tilt: 0 }, bounds);
    target = center;
    void sendMove(center);
  }

  function stopGimbal(): void {
    target = null;
    localError = null;
    if (session.finish("stop")) {
      return;
    }
    if (!stopAllowed) {
      localError = stopReason ?? "Stop is unavailable";
      return;
    }
    void Promise.resolve(onStop()).catch(() => {});
  }

  function pointOf(event: PointerEvent, element: HTMLDivElement): PadPoint {
    const rect = element.getBoundingClientRect();
    return pointFromClient(event.clientX, event.clientY, rect);
  }

  function releasePointer(): void {
    const pointer = activePointer;
    activePointer = null;
    pointerDown = false;
    if (pointer !== null && padEl?.hasPointerCapture(pointer)) {
      padEl.releasePointerCapture(pointer);
    }
  }

  function jogProvider(): JogCommand | null {
    if (!pointerDown || activePointer === null) {
      return null;
    }
    return jogCommand(jogOffset, speedPercent, bounds);
  }

  async function beginJog(): Promise<void> {
    let allowed = false;
    try {
      allowed = await onJogStart();
    } catch {
      allowed = false;
    }
    if (!pointerDown || activePointer === null || mode !== "jog") {
      jogging = false;
      return;
    }
    if (!allowed) {
      jogging = false;
      releasePointer();
      return;
    }
    session.start(jogProvider);
  }

  function cancelActive(reason: JogEndReason): void {
    if (mode === "jog") {
      session.finish(reason);
      jogging = false;
    }
    if (pointerDown || activePointer !== null) {
      releasePointer();
    }
    if (mode === "move") {
      target = null;
    }
  }

  function onPointerDown(event: PointerEvent): void {
    if (event.button !== 0 || pointerDown) {
      return;
    }
    if (mode === "move" && !moveAllowed) {
      localError = moveGate.reason ?? "Move is unavailable";
      return;
    }
    if (mode === "jog" && !turnAllowed) {
      localError = turnGate.reason ?? "Jog is unavailable";
      return;
    }
    const element = padEl;
    if (!element) {
      return;
    }
    event.preventDefault();
    element.focus();
    element.setPointerCapture(event.pointerId);
    activePointer = event.pointerId;
    pointerDown = true;
    localError = null;
    const point = pointOf(event, element);
    if (mode === "move") {
      target = anglesFromPoint(point, bounds);
    } else {
      jogOffset = offsetFromCenter(point);
      jogging = true;
      void beginJog();
    }
  }

  function onPointerMove(event: PointerEvent): void {
    if (!pointerDown || event.pointerId !== activePointer) {
      return;
    }
    const element = padEl;
    if (!element) {
      return;
    }
    const point = pointOf(event, element);
    if (mode === "move") {
      target = anglesFromPoint(point, bounds);
    } else if (mode === "jog") {
      jogOffset = offsetFromCenter(point);
    }
  }

  function onPointerUp(event: PointerEvent): void {
    if (event.pointerId !== activePointer) {
      return;
    }
    const element = padEl;
    const point = element ? pointOf(event, element) : null;
    if (mode === "move") {
      const pose = point ? anglesFromPoint(point, bounds) : target;
      releasePointer();
      if (pose) {
        target = pose;
        void sendMove(pose);
      }
      return;
    }
    session.finish("pointerup");
    jogging = false;
    releasePointer();
  }

  function onPointerCancel(event: PointerEvent): void {
    if (event.pointerId !== activePointer) {
      return;
    }
    cancelActive("pointercancel");
  }

  function onLostCapture(event: PointerEvent): void {
    if (event.pointerId !== activePointer) {
      return;
    }
    cancelActive("lostcapture");
  }

  function onPadKeydown(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.preventDefault();
      if (session.isActive) {
        cancelActive("escape");
      } else {
        target = null;
        localError = null;
      }
      return;
    }
    const nudgeKeys: Record<string, GimbalNudge> = {
      ArrowLeft: "left",
      ArrowRight: "right",
      ArrowUp: "up",
      ArrowDown: "down",
    };
    const nudge = nudgeKeys[event.key];
    if (nudge) {
      event.preventDefault();
      if (session.isActive || sending || !moveGate.allowed) {
        return;
      }
      const base = target ?? livePose;
      target = nudgePose(base, nudge, nudgeStep, bounds);
      localError = null;
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      moveFromTarget();
    }
  }

  function chooseMode(next: GimbalPadMode): void {
    if (pointerDown || jogging) {
      return;
    }
    mode = next;
    target = null;
    localError = null;
  }

  function updateDuration(event: Event & { currentTarget: HTMLInputElement }): void {
    durationText = event.currentTarget.value;
  }

  function updateSpeed(event: Event & { currentTarget: HTMLInputElement }): void {
    speedPercent = Number(event.currentTarget.value);
  }

  function updateStep(event: Event & { currentTarget: HTMLSelectElement }): void {
    nudgeStep = Number(event.currentTarget.value);
  }

  function onWindowBlur(): void {
    if (session.isActive || pointerDown) {
      cancelActive("blur");
    }
  }

  function onVisibilityChange(): void {
    if (document.hidden && (session.isActive || pointerDown)) {
      cancelActive("hidden");
    }
  }

  function onWindowKeydown(event: KeyboardEvent): void {
    if (event.key === "Escape" && session.isActive) {
      cancelActive("escape");
    }
  }

  onMount(() => {
    window.addEventListener("blur", onWindowBlur);
    window.addEventListener("keydown", onWindowKeydown);
    document.addEventListener("visibilitychange", onVisibilityChange);
  });

  onDestroy(() => {
    window.removeEventListener("blur", onWindowBlur);
    window.removeEventListener("keydown", onWindowKeydown);
    document.removeEventListener("visibilitychange", onVisibilityChange);
    if (session.isActive) {
      session.finish("unmount");
    } else if (pointerDown) {
      releasePointer();
    }
  });

  const moveParamsPreview = $derived(moveParams(target ?? livePose, bounds, undefined));
</script>

<div
  class="card gimbal-pad-card"
  class:compact
  data-testid="gimbal-pad-card"
  data-mode={mode}
  data-params={JSON.stringify(moveParamsPreview)}
>
  <div class="card-head">
    <div>
      <h3>Gimbal pad</h3>
      <p class="panel-help">
        Click or drag and release to send one move. Switch to hold-to-jog and press in a direction to turn at
        the speed setting until you release, press Escape, blur the window or leave the panel.
      </p>
    </div>
    <span class="tag" data-testid="gimbal-live-pose">
      pan {formatAngle(livePose.pan, bounds.pan)} · tilt {formatAngle(livePose.tilt, bounds.tilt)}
    </span>
  </div>

  {#if trackingWarning}
    <p class="sleep-note" data-testid="gimbal-tracking-warning">
      Tracking is active ({trackingMode ?? "unknown"}). Moving or turning will ask whether to move without stopping
      tracking or stop tracking first.
    </p>
  {/if}

  <div class="gimbal-pad-layout">
    <div class="gimbal-pad-wrap">
      <span class="gimbal-axis-label gimbal-tilt-label">Tilt</span>
      <span class="gimbal-axis-label gimbal-pan-label">Pan</span>
      <div
        class="gimbal-pad"
        class:disabled={!interactAllowed && !jogging}
        class:jog={mode === "jog"}
        bind:this={padEl}
        role="application"
        tabindex="0"
        aria-label={`Gimbal pad. Live pan ${formatAngle(livePose.pan, bounds.pan)}, tilt ${formatAngle(livePose.tilt, bounds.tilt)}.`}
        aria-disabled={!interactAllowed && !jogging}
        data-testid="gimbal-pad"
        onpointerdown={onPointerDown}
        onpointermove={onPointerMove}
        onpointerup={onPointerUp}
        onpointercancel={onPointerCancel}
        onlostpointercapture={onLostCapture}
        onkeydown={onPadKeydown}
      >
        <span class="gimbal-grid gimbal-grid-v first" aria-hidden="true"></span>
        <span class="gimbal-grid gimbal-grid-v second" aria-hidden="true"></span>
        <span class="gimbal-grid gimbal-grid-v third" aria-hidden="true"></span>
        <span class="gimbal-grid gimbal-grid-h first" aria-hidden="true"></span>
        <span class="gimbal-grid gimbal-grid-h second" aria-hidden="true"></span>
        <span class="gimbal-grid gimbal-grid-h third" aria-hidden="true"></span>
        {#if jogging}
          <span
            class="gimbal-jog-marker"
            style={`left: ${jogMarkerPoint.x}%; top: ${jogMarkerPoint.y}%;`}
            data-testid="gimbal-jog-marker"
            aria-hidden="true"
          ></span>
        {/if}
        <span
          class="gimbal-marker live"
          style={`left: ${livePoint.x * 100}%; top: ${livePoint.y * 100}%;`}
          data-testid="gimbal-live-marker"
          aria-hidden="true"
        ></span>
        {#if targetPoint && target}
          <span
            class="gimbal-marker target"
            style={`left: ${targetPoint.x * 100}%; top: ${targetPoint.y * 100}%;`}
            data-testid="gimbal-target-marker"
            aria-hidden="true"
          ></span>
        {/if}
        <span class="gimbal-edge gimbal-edge-pan-min" aria-hidden="true">{formatAngle(bounds.pan.min, bounds.pan)}</span>
        <span class="gimbal-edge gimbal-edge-pan-max" aria-hidden="true">{formatAngle(bounds.pan.max, bounds.pan)}</span>
        <span class="gimbal-edge gimbal-edge-tilt-max" aria-hidden="true">{formatAngle(bounds.tilt.max, bounds.tilt)}</span>
        <span class="gimbal-edge gimbal-edge-tilt-min" aria-hidden="true">{formatAngle(bounds.tilt.min, bounds.tilt)}</span>
      </div>
      <div class="gimbal-readout">
        <span>
          Live: pan {formatAngle(livePose.pan, bounds.pan)} · tilt {formatAngle(livePose.tilt, bounds.tilt)}
        </span>
        {#if target}
          <span data-testid="gimbal-target-pose">
            Target: pan {formatAngle(target.pan, bounds.pan)} · tilt {formatAngle(target.tilt, bounds.tilt)}
          </span>
        {/if}
      </div>
    </div>

    <div class="gimbal-controls">
      <div class="gimbal-mode" role="group" aria-label="Pad interaction mode">
        <button
          type="button"
          class="btn small"
          class:primary={mode === "move"}
          data-testid="gimbal-mode-move"
          aria-pressed={mode === "move"}
          disabled={pointerDown || jogging}
          onclick={() => chooseMode("move")}
        >Move</button>
        <button
          type="button"
          class="btn small"
          class:primary={mode === "jog"}
          data-testid="gimbal-mode-jog"
          aria-pressed={mode === "jog"}
          disabled={pointerDown || jogging}
          onclick={() => chooseMode("jog")}
        >Hold to jog</button>
      </div>

      <label class="gimbal-control">
        <span>Move duration (s, optional)</span>
        <input
          type="number"
          step={durationBounds.precision}
          min={durationBounds.min}
          max={durationBounds.max}
          placeholder="Immediate"
          value={durationText}
          data-testid="gimbal-duration"
          disabled={sending}
          oninput={updateDuration}
        />
      </label>

      <label class="gimbal-control">
        <span>Jog speed: {speedPercent}%</span>
        <input
          type="range"
          min={speedBounds.min}
          max={speedBounds.max}
          step="1"
          value={speedPercent}
          data-testid="gimbal-speed"
          disabled={jogging}
          oninput={updateSpeed}
        />
      </label>

      <label class="gimbal-control">
        <span>Arrow nudge step</span>
        <select value={nudgeStep} data-testid="gimbal-step" onchange={updateStep}>
          {#each nudgeSteps as step (step)}
            <option value={step}>{step}°</option>
          {/each}
        </select>
      </label>

      <div class="gimbal-buttons">
        <button
          type="button"
          class="btn ghost small"
          data-testid="gimbal-center"
          disabled={!moveAllowed || sending}
          onclick={centerGimbal}
        >Center (0°, 0°)</button>
        <button
          type="button"
          class="btn danger small"
          data-testid="gimbal-stop"
          disabled={!stopAllowed}
          onclick={stopGimbal}
        >Stop</button>
      </div>
      {#if !stopAllowed && stopReason}
        <span class="gate-reason" data-testid="gimbal-stop-reason">{stopReason}</span>
      {/if}
      <span class="input-hint">Arrow keys nudge the target, Enter sends it. Center moves to pan 0°, tilt 0°.</span>
      {#if gateReason}
        <span class="gate-reason" data-testid="gimbal-gate-reason">{gateReason}</span>
      {/if}
      {#if busy && !jogging}
        <span class="input-hint">Waiting for the current command to finish.</span>
      {/if}
      {#if localError}
        <p class="field-error" role="alert" data-testid="gimbal-pad-error">{localError}</p>
      {/if}
    </div>
  </div>
</div>
