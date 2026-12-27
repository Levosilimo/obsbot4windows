<script lang="ts">
  import { onMount } from "svelte";
  import type { UnlistenFn } from "@tauri-apps/api/event";
  import * as api from "./api";
  import ActionCard from "./ActionCard.svelte";
  import GimbalPad from "./GimbalPad.svelte";
  import PromptModal from "./PromptModal.svelte";
  import SettingRow from "./SettingRow.svelte";
  import { actionLabel, sectionLabel, settingLabel, valueLabel } from "./labels";
  import {
    gimbalBounds,
    gimbalNeedsTrackingStep,
    gimbalTrackingMode,
    jogParams,
    moveParams,
    type GimbalPose,
    type JogCommand,
  } from "./gimbal";
  import {
    actionTitle,
    cameraAppNames,
    conditionSummary,
    displayValue,
    gateAction,
    gateSetting,
    idlePreviewStatus,
    panelsForDevice,
    previewAgeText,
    previewFirstFrameText,
    previewFormatText,
    previewFpsText,
    previewSnapshotGate,
    previewStartGate,
    previewStateLabel,
    previewStatusText,
    previewStopGate,
    sleepSummary,
    valueAt,
    warningSummary,
    type ConfirmRequest,
    type Gate,
    type GateContext,
    type PromptRequest,
  } from "./logic";
  import type {
    Action,
    Bound,
    BridgeError,
    BridgeEvent,
    Device,
    DiagnosticsReply,
    HelloOk,
    PreviewFrame,
    PreviewSnapshot,
    PreviewStatus,
    RevState,
    Setting,
    State,
    UnitSpec,
    UpdateInfo,
  } from "./types";

  interface GroupView {
    label: string;
    items: Array<[string, Setting]>;
  }

  interface QuickRow {
    path: string;
    label: string;
    text: string;
  }

  let snapshot = $state<HelloOk | null>(null);
  let devices = $state<Device[]>([]);
  let states = $state<Record<string, RevState>>({});
  let selectedId = $state<string | null>(null);
  let view = $state<string>("overview");
  let connected = $state(false);
  let connecting = $state(true);
  let loadingState = $state(false);
  let error = $state<BridgeError | null>(null);
  let notice = $state<string | null>(null);
  let lastEventAt = $state<string | null>(null);
  let watchMessage = $state<string | null>(null);
  let busy = $state<string | null>(null);
  let jogInFlight = false;
  let promptRequest = $state<PromptRequest | null>(null);
  let promptResolve: ((value: string | null) => void) | null = null;
  let diagnostics = $state<DiagnosticsReply | null>(null);
  let diagnosticsLoading = $state(false);
  let diagnosticsError = $state<BridgeError | null>(null);
  let autostartBusy = $state(false);
  let updateCheck = $state<UpdateInfo | null>(null);
  let updateChecked = $state(false);
  let updateChecking = $state(false);
  let updateInstalling = $state(false);
  let updateError = $state<BridgeError | null>(null);
  let preview = $state<PreviewStatus>(idlePreviewStatus());
  let previewFrame = $state<PreviewFrame | null>(null);
  let previewSnapshotResult = $state<PreviewSnapshot | null>(null);
  let previewBusy = $state(false);
  let previewError = $state<BridgeError | null>(null);

  let selected = $derived(devices.find((device) => device.id === selectedId) ?? devices[0] ?? null);
  let selectedState = $derived<State | null>(selected && states[selected.id] ? states[selected.id].state : null);
  let selectedRev = $derived(selected && states[selected.id] ? states[selected.id].rev : null);
  let panels = $derived(selected ? panelsForDevice(selected) : []);
  let isTools = $derived(view === "devices" || view === "describe" || view === "preview" || view === "diagnostics");
  let activePanel = $derived(
    panels.find((panel) => panel.id === view) ?? panels.find((panel) => panel.id === "overview") ?? panels[0] ?? null,
  );
  let gateContext = $derived<GateContext>({ connected, busy: busy !== null });
  let previewStartGateResult = $derived(previewStartGate(preview, connected));
  let previewStopGateResult = $derived(previewStopGate(preview));
  let previewSnapshotGateResult = $derived(previewSnapshotGate(preview));
  let previewHasFrame = $derived(previewFrame !== null && preview.state === "running" && preview.frames > 0);
  let previewLive = $derived(previewHasFrame && !preview.stalled);
  let settingGates = $derived.by(() => {
    const gates: Record<string, Gate> = {};
    if (selected) {
      for (const [path, setting] of Object.entries(selected.settings)) {
        gates[path] = gateSetting(path, setting, selected, selectedState, gateContext);
      }
    }
    return gates;
  });
  let actionGates = $derived.by(() => {
    const gates: Record<string, Gate> = {};
    if (selected) {
      for (const [name, action] of Object.entries(selected.actions)) {
        gates[name] = gateAction(action, selected, selectedState, gateContext);
      }
    }
    return gates;
  });
  const missingMoveGate: Gate = {
    allowed: false,
    reason: "Gimbal move is not described for this camera",
    requires: [],
  };
  const missingTurnGate: Gate = {
    allowed: false,
    reason: "Gimbal turn is not described for this camera",
    requires: [],
  };
  let gimbalMoveGate = $derived<Gate>(actionGates["gimbal.move"] ?? missingMoveGate);
  let gimbalTurnGate = $derived<Gate>(actionGates["gimbal.turn"] ?? missingTurnGate);
  let gimbalStopGate = $derived<Gate | null>(
    selected && selected.actions["gimbal.stop"]
      ? gateAction(selected.actions["gimbal.stop"], selected, selectedState, { connected, busy: false })
      : null,
  );
  let gimbalStopAllowed = $derived(gimbalStopGate?.allowed === true);
  let gimbalStopReason = $derived(gimbalStopGate?.reason ?? "Gimbal stop is not described for this camera");
  let showGimbalPad = $derived(
    Boolean(selected?.actions["gimbal.move"] && selected?.actions["gimbal.turn"]),
  );
  let activeSettingGroups = $derived.by<GroupView[]>(() => {
    if (!selected || !activePanel) {
      return [];
    }
    const groups: GroupView[] = [];
    for (const path of activePanel.settings) {
      const setting = selected.settings[path];
      if (!setting) {
        continue;
      }
      const label = sectionLabel(path) ?? activePanel.label;
      let group = groups.find((item) => item.label === label);
      if (!group) {
        group = { label, items: [] };
        groups.push(group);
      }
      group.items.push([path, setting]);
    }
    return groups;
  });
  let overviewLiveRows = $derived.by<QuickRow[]>(() => {
    if (!selected || !activePanel || activePanel.id !== "overview") {
      return [];
    }
    const paths = [...new Set([...activePanel.settings, ...activePanel.quickSettings.map((item) => item.path)])];
    const rows: QuickRow[] = [];
    for (const path of paths) {
      const setting = selected.settings[path];
      if (!setting) {
        continue;
      }
      rows.push({
        path,
        label: settingLabel(path, setting.label),
        text: displayValue(setting, valueAt(selectedState, path), path),
      });
    }
    return rows;
  });
  let asleep = $derived(valueAt(selectedState, "asleep") === true);
  let onAir = $derived(valueAt(selectedState, "on_air.active") === true);
  let onAirApps = $derived(valueAt(selectedState, "on_air.apps"));
  let previewOwnApps = $derived(cameraAppNames(onAirApps));
  let previewConflictApps = $derived(
    preview.conflict_apps.length > 0 ? preview.conflict_apps : previewOwnApps,
  );
  let usbFacts = $derived(selected?.usb ?? null);
  let limitEntries = $derived(selected ? Object.entries(selected.limits) : []);
  let settingsCount = $derived(selected ? Object.keys(selected.settings).length : 0);
  let actionsCount = $derived(selected ? Object.keys(selected.actions).length : 0);

  $effect(() => {
    if (
      asleep &&
      (preview.state === "starting" || preview.state === "running" || preview.state === "stopping")
    ) {
      void stopPreviewSilently();
    }
  });

  $effect(() => {
    if (!asleep && preview.state === "asleep") {
      void clearPreviewBlocked();
    }
  });

  $effect(() => {
    if (!onAir && previewOwnApps.length === 0 && preview.state === "conflict") {
      void clearPreviewBlocked();
    }
  });

  function applyHello(next: HelloOk): void {
    snapshot = next;
    devices = next.devices;
    const ids = new Set(next.devices.map((device) => device.id));
    states = Object.fromEntries(Object.entries(next.states).filter(([id]) => ids.has(id)));
    connected = true;
    connecting = false;
    watchMessage = null;
    lastEventAt = new Date().toLocaleTimeString();
    if (!selectedId || !next.devices.some((device) => device.id === selectedId)) {
      selectedId = next.devices[0]?.id ?? null;
    }
  }

  function applyState(id: string, rev: number, state: State): void {
    if (!devices.some((device) => device.id === id)) {
      return;
    }
    states = { ...states, [id]: { rev, state } };
  }

  function handleEvent(event: BridgeEvent): void {
    lastEventAt = new Date().toLocaleTimeString();
    if (event.kind === "connected") {
      applyHello(event.hello);
    } else if (event.kind === "state") {
      if (devices.some((device) => device.id === event.device)) {
        applyState(event.device, event.rev, event.state);
      }
      if (valueAt(event.state, "asleep") === true) {
        void stopPreviewSilently();
      }
    } else if (event.kind === "devices") {
      devices = event.devices;
      const ids = new Set(event.devices.map((device) => device.id));
      states = Object.fromEntries(Object.entries(states).filter(([id]) => ids.has(id)));
      if (!selectedId || !ids.has(selectedId)) {
        selectedId = event.devices[0]?.id ?? null;
      }
      if (selectedId) {
        const available = panelsForDevice(event.devices.find((device) => device.id === selectedId) ?? event.devices[0]);
        if (!isTools && !available.some((panel) => panel.id === view)) {
          view = "overview";
        }
      }
    } else if (event.kind === "disconnected") {
      connected = false;
      connecting = false;
      snapshot = null;
      devices = [];
      states = {};
      selectedId = null;
      busy = null;
      watchMessage = event.message;
    }
  }

  async function loadInitial(): Promise<void> {
    connecting = true;
    error = null;
    try {
      const hello = await api.hello();
      applyHello(hello);
      await refreshState();
    } catch (failure) {
      connecting = false;
      connected = false;
      error = api.toBridgeError(failure);
    }
  }

  async function loadDiagnostics(): Promise<void> {
    diagnosticsLoading = true;
    diagnosticsError = null;
    try {
      diagnostics = await api.diagnosticsInfo();
    } catch (failure) {
      diagnosticsError = api.toBridgeError(failure);
    } finally {
      diagnosticsLoading = false;
    }
  }

  async function checkUpdates(): Promise<void> {
    updateChecking = true;
    updateError = null;
    try {
      updateCheck = await api.checkUpdate();
      updateChecked = true;
    } catch (failure) {
      updateError = api.toBridgeError(failure);
      updateChecked = false;
    } finally {
      updateChecking = false;
    }
  }

  async function installUpdate(): Promise<void> {
    updateInstalling = true;
    updateError = null;
    try {
      await api.installUpdate();
    } catch (failure) {
      updateError = api.toBridgeError(failure);
      updateInstalling = false;
    }
  }

  async function changeAutostart(enabled: boolean): Promise<void> {
    autostartBusy = true;
    error = null;
    try {
      const actual = await api.setAutostart(enabled);
      if (diagnostics) {
        diagnostics = { ...diagnostics, autostart: actual };
      }
      notice = actual ? "Start with Windows enabled" : "Start with Windows disabled";
    } catch (failure) {
      error = api.toBridgeError(failure);
      await loadDiagnostics();
    } finally {
      autostartBusy = false;
    }
  }

  async function copyText(text: string, label: string): Promise<void> {
    try {
      await navigator.clipboard.writeText(text);
      notice = `${label} copied`;
    } catch {
      const area = document.createElement("textarea");
      area.value = text;
      area.style.position = "fixed";
      area.style.opacity = "0";
      document.body.appendChild(area);
      area.select();
      const copied = document.execCommand("copy");
      area.remove();
      notice = copied ? `${label} copied` : "Copy failed";
    }
  }

  async function openLink(url: string): Promise<void> {
    error = null;
    try {
      await api.openExternalLink(url);
    } catch (failure) {
      error = api.toBridgeError(failure);
    }
  }

  async function refreshState(): Promise<void> {
    const id = selectedId;
    if (!id) {
      return;
    }
    loadingState = true;
    try {
      const reply = await api.getState(id);
      applyState(id, reply.rev, reply.state);
      error = null;
    } catch (failure) {
      error = api.toBridgeError(failure);
    } finally {
      loadingState = false;
    }
  }

  async function reconcileState(id: string): Promise<void> {
    try {
      const reply = await api.getState(id);
      applyState(id, reply.rev, reply.state);
    } catch {
      return;
    }
  }

  function selectDevice(id: string): void {
    if (preview.state === "starting" || preview.state === "running" || preview.state === "stopping") {
      void stopPreviewSilently();
    }
    selectedId = id;
    error = null;
    notice = null;
    const device = devices.find((item) => item.id === id);
    if (device && !isTools) {
      const available = panelsForDevice(device);
      if (!available.some((panel) => panel.id === view)) {
        view = "overview";
      }
    }
    void refreshState();
  }

  function pendingFor(path: string): unknown {
    const pending = selectedState?.pending;
    if (!pending || !(path in pending)) {
      return undefined;
    }
    return pending[path];
  }

  function unreadFor(path: string): boolean {
    return selectedState?.unread?.includes(path) ?? false;
  }

  function openPrompt(request: PromptRequest): Promise<string | null> {
    if (promptRequest) {
      return Promise.resolve(null);
    }
    return new Promise((resolve) => {
      promptResolve = resolve;
      promptRequest = request;
    });
  }

  function choosePrompt(value: string | null): void {
    const resolve = promptResolve;
    promptResolve = null;
    promptRequest = null;
    resolve?.(value);
  }

  async function askConfirm(request: ConfirmRequest): Promise<boolean> {
    const choice = await openPrompt({
      title: request.title,
      message: request.message,
      details: request.details,
      options: [
        { label: "Cancel", value: null },
        {
          label: request.confirmLabel,
          value: "confirm",
          primary: !request.danger,
          danger: request.danger,
        },
      ],
    });
    return choice === "confirm";
  }

  async function askTrackingStep(actionName: string, mode: string): Promise<boolean> {
    const action = selected?.actions[actionName];
    const title = action ? actionTitle(actionName, action) : actionName;
    const choice = await openPrompt({
      title: "Gimbal movement while tracking",
      message: `Tracking is currently ${valueLabel(mode)}. Moves and turns do not stop tracking on their own.`,
      details: [`${title} leaves tracking as it is unless tracking is stopped first.`],
      options: [
        { label: "Cancel", value: null },
        { label: "Move without stopping tracking", value: "continue", primary: true },
        { label: "Stop tracking first, then move", value: "stop" },
      ],
    });
    if (choice === "stop") {
      return applyLeaf("tracking.mode", "static");
    }
    return choice === "continue";
  }

  async function applyLeaf(path: string, value: unknown): Promise<boolean> {
    const device = selected;
    if (!device) {
      return false;
    }
    busy = `set ${path}`;
    error = null;
    notice = null;
    try {
      const reply = await api.setLeaf(device.id, path, value);
      if (reply.state) {
        applyState(device.id, reply.rev, reply.state);
      } else {
        void reconcileState(device.id);
      }
      const setting = device.settings[path];
      notice = `${setting ? settingLabel(path, setting.label) : path} saved (rev ${reply.rev})`;
      return true;
    } catch (failure) {
      const failureError = api.toBridgeError(failure);
      error = failureError;
      if (failureError.rev !== undefined) {
        void reconcileState(device.id);
      }
      return false;
    } finally {
      busy = null;
    }
  }

  async function runAction(
    name: string,
    params: Record<string, unknown>,
  ): Promise<{ ok: boolean; result?: Record<string, unknown> | null }> {
    const device = selected;
    if (!device) {
      return { ok: false };
    }
    busy = `do ${name}`;
    error = null;
    notice = null;
    try {
      const reply = await api.act(device.id, name, params);
      if (reply.state) {
        applyState(device.id, reply.rev, reply.state);
      } else {
        void reconcileState(device.id);
      }
      const action = device.actions[name];
      notice = `${action ? actionLabel(name, action.label) : name} sent (rev ${reply.rev})`;
      return { ok: true, result: reply.result ?? null };
    } catch (failure) {
      const failureError = api.toBridgeError(failure);
      error = failureError;
      if (failureError.rev !== undefined) {
        void reconcileState(device.id);
      }
      return { ok: false };
    } finally {
      busy = null;
    }
  }

  async function padMove(pose: GimbalPose, time?: number): Promise<boolean> {
    if (!selected) {
      return false;
    }
    if (gimbalNeedsTrackingStep(selectedState)) {
      const mode = gimbalTrackingMode(selectedState) ?? "unknown";
      if (!(await askTrackingStep("gimbal.move", mode))) {
        return false;
      }
    }
    const device = selected;
    const action = device.actions["gimbal.move"];
    if (!action) {
      return false;
    }
    const gate = gateAction(action, device, selectedState, { connected, busy: busy !== null });
    if (!gate.allowed) {
      error = { code: "gate", message: gate.reason ?? "Gimbal move is unavailable" };
      return false;
    }
    const params = moveParams(pose, gimbalBounds(device.actions), time);
    const reply = await runAction("gimbal.move", params);
    return reply.ok;
  }

  async function padJogStart(): Promise<boolean> {
    if (!selected) {
      return false;
    }
    if (!gimbalNeedsTrackingStep(selectedState)) {
      return true;
    }
    return askTrackingStep("gimbal.turn", gimbalTrackingMode(selectedState) ?? "unknown");
  }

  function padJog(command: JogCommand): void {
    if (jogInFlight) {
      return;
    }
    const device = selected;
    if (!device || !connected) {
      return;
    }
    jogInFlight = true;
    void runAction("gimbal.turn", jogParams(command)).finally(() => {
      jogInFlight = false;
    });
  }

  async function padStop(): Promise<void> {
    const device = selected;
    if (!device || !connected) {
      return;
    }
    try {
      const reply = await api.act(device.id, "gimbal.stop", {});
      if (reply.state && selected?.id === device.id) {
        applyState(device.id, reply.rev, reply.state);
      } else {
        void reconcileState(device.id);
      }
      if (!busy) {
        notice = `Gimbal stop sent (rev ${reply.rev})`;
      }
    } catch (failure) {
      if (!busy) {
        error = api.toBridgeError(failure);
      }
    }
  }

  function applyPreviewStatus(status: PreviewStatus): void {
    if (
      status.state === "starting" ||
      status.state === "idle" ||
      status.state === "asleep" ||
      status.state === "conflict" ||
      status.state === "unavailable" ||
      status.state === "error"
    ) {
      previewFrame = null;
    }
    if (status.state === "running" && status.frames === 0) {
      previewFrame = null;
    }
    preview = status;
  }

  async function loadPreviewStatus(): Promise<void> {
    try {
      applyPreviewStatus(await api.previewStatus());
    } catch (failure) {
      previewError = api.toBridgeError(failure);
    }
  }

  async function startPreview(confirmed = false): Promise<void> {
    if (previewBusy) {
      return;
    }
    previewError = null;
    if (!confirmed && !asleep && previewOwnApps.length > 0) {
      const choice = await askConfirm({
        title: "Camera is already in use",
        message: `Another application is using the camera: ${previewOwnApps.join(", ")}. Starting the preview may interrupt it.`,
        details: ["Preview remains under your control and can be stopped at any time."],
        confirmLabel: "Start preview anyway",
        danger: true,
      });
      if (!choice) {
        return;
      }
      confirmed = true;
    }
    previewBusy = true;
    try {
      applyPreviewStatus(await api.previewStart(selected?.id ?? null, confirmed));
    } catch (failure) {
      previewError = api.toBridgeError(failure);
    } finally {
      previewBusy = false;
    }
  }

  async function startPreviewConfirmed(): Promise<void> {
    const apps = previewConflictApps;
    const choice = await askConfirm({
      title: "Camera is in use",
      message:
        apps.length > 0
          ? `Another application is using the camera: ${apps.join(", ")}.`
          : "Another application is using the camera.",
      details: ["Starting the preview may interrupt the other application."],
      confirmLabel: "Start preview anyway",
      danger: true,
    });
    if (choice) {
      await startPreview(true);
    }
  }

  async function stopPreview(): Promise<void> {
    if (previewBusy) {
      return;
    }
    previewBusy = true;
    previewError = null;
    try {
      applyPreviewStatus(await api.previewStop());
      previewFrame = null;
    } catch (failure) {
      previewError = api.toBridgeError(failure);
    } finally {
      previewBusy = false;
    }
  }

  async function stopPreviewSilently(): Promise<void> {
    if (!(preview.state === "starting" || preview.state === "running" || preview.state === "stopping")) {
      return;
    }
    try {
      applyPreviewStatus(await api.previewStop());
    } catch {
      return;
    } finally {
      previewFrame = null;
    }
  }

  async function takeSnapshot(): Promise<void> {
    if (previewBusy) {
      return;
    }
    previewBusy = true;
    previewError = null;
    try {
      const snapshot = await api.previewSnapshot();
      previewSnapshotResult = snapshot;
      notice = `Snapshot saved to ${snapshot.path}`;
    } catch (failure) {
      previewError = api.toBridgeError(failure);
    } finally {
      previewBusy = false;
    }
  }

  async function clearPreviewBlocked(): Promise<void> {
    try {
      applyPreviewStatus(await api.previewClearBlocked());
    } catch (failure) {
      previewError = api.toBridgeError(failure);
    }
  }

  async function wakeCamera(): Promise<void> {
    if (!selected?.actions.wake) {
      return;
    }
    await runAction("wake", {});
  }

  function boundText(bound: Bound | undefined): string {
    if (bound === undefined) {
      return "−∞/+∞";
    }
    if (typeof bound === "number") {
      return String(bound);
    }
    return Object.entries(bound)
      .map(([component, value]) => `${component} ${value}`)
      .join(", ");
  }

  function unitText(unit: UnitSpec | undefined): string {
    if (unit === undefined) {
      return "";
    }
    if (typeof unit === "string") {
      return unit;
    }
    return Object.entries(unit)
      .map(([component, value]) => `${component} ${value}`)
      .join(", ");
  }

  function describeFacts(setting: Setting): string {
    const facts: string[] = [setting.type];
    if (setting.readonly) {
      facts.push("read-only");
    }
    if (setting.writable_null) {
      facts.push("null writable");
    }
    if (setting.optional) {
      facts.push("optional");
    }
    if (setting.values?.length) {
      facts.push(`values ${setting.values.join(" | ")}`);
    }
    if (setting.writable?.length) {
      facts.push(`writable ${setting.writable.join(" | ")}`);
    }
    if (setting.min !== undefined || setting.max !== undefined) {
      facts.push(`range ${boundText(setting.min)} .. ${boundText(setting.max)}`);
    }
    if (setting.step !== undefined) {
      facts.push(`step ${boundText(setting.step)}`);
    }
    if (setting.unit !== undefined) {
      facts.push(`unit ${unitText(setting.unit)}`);
    }
    if (setting.max_len !== undefined) {
      facts.push(`max ${setting.max_len} chars`);
    }
    if (setting.asleep) {
      facts.push(`asleep ${sleepSummary(setting.asleep)}`);
    }
    if (setting.requires?.length) {
      facts.push(`requires ${conditionSummary(setting.requires).join("; ")}`);
    }
    if (setting.warning?.length) {
      facts.push(`warning ${warningSummary(setting.warning).join("; ")}`);
    }
    if (setting.default !== undefined) {
      facts.push(`default ${JSON.stringify(setting.default)}`);
    }
    if (setting.live) {
      facts.push(`live ${setting.live}`);
    }
    if (setting.settle_ms !== undefined) {
      facts.push(`settles ${setting.settle_ms} ms`);
    }
    if (setting.readback === false) {
      facts.push("no readback");
    }
    if (setting.no_effect) {
      facts.push("no effect");
    }
    if (setting.item) {
      facts.push(`item fields ${Object.keys(setting.item).join(", ")}`);
    }
    return facts.join(" · ");
  }

  function actionFacts(name: string, action: Action): string {
    const facts: string[] = [action.label];
    if (action.asleep) {
      facts.push(sleepSummary(action.asleep));
    }
    if (action.requires?.length) {
      facts.push(`requires ${conditionSummary(action.requires).join("; ")}`);
    }
    if (action.warning?.length) {
      facts.push(`warning ${warningSummary(action.warning).join("; ")}`);
    }
    if (Object.keys(action.params).length > 0) {
      facts.push(`params ${Object.keys(action.params).join(", ")}`);
    }
    if (action.result && Object.keys(action.result).length > 0) {
      facts.push(`result ${Object.keys(action.result).join(", ")}`);
    }
    return `${name} · ${facts.join(" · ")}`;
  }

  function appListText(value: unknown): string {
    if (!Array.isArray(value)) {
      return "";
    }
    return value
      .map((item) => {
        if (item && typeof item === "object" && "name" in item) {
          return String((item as { name: unknown }).name);
        }
        return JSON.stringify(item);
      })
      .join(", ");
  }

  onMount(() => {
    const disposers: UnlistenFn[] = [];
    let stopped = false;
    async function register(listener: () => Promise<UnlistenFn>): Promise<void> {
      try {
        const unlisten = await listener();
        if (stopped) {
          unlisten();
        } else {
          disposers.push(unlisten);
        }
      } catch (failure) {
        error = api.toBridgeError(failure);
      }
    }
    void (async () => {
      await register(() => api.onBridgeEvent(handleEvent));
      await register(() => api.onTrayNotice((message) => (notice = message)));
      await register(() =>
        api.onAutostartChanged((actual) => {
          if (diagnostics) {
            diagnostics = { ...diagnostics, autostart: actual };
          }
        }),
      );
      await register(() =>
        api.onPreviewStatus((status) => applyPreviewStatus(status)),
      );
      await register(() =>
        api.onPreviewFrame((frame) => {
          if (preview.state === "running" || preview.state === "starting") {
            previewFrame = frame;
          }
        }),
      );
      const onVisibility = () => {
        if (document.visibilityState === "hidden" || document.hidden) {
          void stopPreviewSilently();
        }
      };
      document.addEventListener("visibilitychange", onVisibility);
      disposers.push(() => document.removeEventListener("visibilitychange", onVisibility));
      await loadInitial();
      await loadPreviewStatus();
    })();
    return () => {
      stopped = true;
      for (const dispose of disposers) {
        dispose();
      }
    };
  });
</script>

<div class="app-shell">
  <aside class="sidebar">
    <div class="brand">
      <div class="brand-mark" aria-hidden="true"></div>
      <div>
        <div class="brand-title">OBSBot4Windows</div>
        <div class="brand-subtitle">Desktop control</div>
      </div>
    </div>

    <label class="device-picker">
      <span>Camera</span>
      <select
        value={selected?.id ?? selectedId ?? ""}
        disabled={devices.length === 0}
        onchange={(event) => selectDevice(event.currentTarget.value)}
      >
        {#if devices.length === 0}
          <option value="">No cameras</option>
        {/if}
        {#each devices as device (device.id)}
          <option value={device.id}>{device.name} · {device.model}</option>
        {/each}
      </select>
    </label>

    <nav class="nav" aria-label="Workspace">
      {#if panels.length > 0}
        <div class="nav-section">Camera</div>
        {#each panels as panel (panel.id)}
          <button
            type="button"
            class="nav-item"
            class:active={!isTools && activePanel?.id === panel.id}
            data-panel={panel.id}
            onclick={() => {
              view = panel.id;
              error = null;
              notice = null;
            }}
          >
            <span>{panel.label}</span>
            <span class="nav-count">{panel.settings.length + panel.actions.length}</span>
          </button>
        {/each}
      {/if}
      <div class="nav-section">Tools</div>
      <button
        type="button"
        class="nav-item"
        class:active={view === "devices"}
        data-panel="devices"
        onclick={() => {
          view = "devices";
          error = null;
          notice = null;
        }}
      >
        <span>Devices</span>
        <span class="nav-count">{devices.length}</span>
      </button>
      <button
        type="button"
        class="nav-item"
        class:active={view === "describe"}
        data-panel="describe"
        disabled={!selected}
        onclick={() => {
          view = "describe";
          error = null;
          notice = null;
        }}
      >
        <span>Description</span>
      </button>
      <button
        type="button"
        class={view === "preview" ? "nav-item active" : "nav-item"}
        data-panel="preview"
        onclick={() => {
          view = "preview";
          error = null;
          notice = null;
        }}
      >
        <span>Preview</span>
        {#if preview.frames > 0}
          <span class="nav-count">{preview.frames}</span>
        {/if}
      </button>
      <button
        type="button"
        class="nav-item"
        class:active={view === "diagnostics"}
        data-panel="diagnostics"
        onclick={() => {
          view = "diagnostics";
          error = null;
          notice = null;
          void loadDiagnostics();
        }}
      >
        <span>Diagnostics</span>
      </button>
    </nav>

    <div class="sidebar-footer">
      <div class="status-line">
        <span class="status-dot" class:online={connected} class:offline={!connected}></span>
        {#if connected}
          Online{#if selectedRev !== null} · rev {selectedRev}{/if}
        {:else}
          Offline
        {/if}
      </div>
      {#if lastEventAt}
        <div class="event-time">Last event {lastEventAt}</div>
      {/if}
      {#if busy}
        <div class="busy-line">{busy}…</div>
      {/if}
    </div>
  </aside>

  <main class="main">
    <header class="topbar">
      <div>
        <h1>{#if view === "devices"}Devices{:else if view === "describe"}Device description{:else if view === "preview"}Preview{:else if view === "diagnostics"}Diagnostics{:else}{activePanel?.label ?? "Camera"}{/if}</h1>
        <p class="subtitle">
          {#if selected}
            {selected.name} · {selected.model}
            {#if selectedRev !== null} · rev {selectedRev}{/if}
          {:else}
            OBSBOT4Windows desktop
          {/if}
        </p>
      </div>
      <div class="topbar-actions">
        <span class="status-pill" class:online={connected} class:offline={!connected}>
          <span class="status-dot" class:online={connected} class:offline={!connected}></span>
          {connected ? "Connected" : "Disconnected"}
        </span>
        <button
          type="button"
          class="btn ghost"
          disabled={!selected || loadingState || !connected}
          onclick={() => void refreshState()}
        >
          {loadingState ? "Refreshing…" : "Refresh state"}
        </button>
      </div>
    </header>

    {#if error}
      <div class="banner error-banner" role="alert" data-testid="error-banner">
        <div>
          <strong>{error.code}</strong>
          <span>{error.message}</span>
          {#if error.failed}
            <span class="error-detail">failed: {error.failed}</span>
          {/if}
          {#if error.applied && error.applied.length > 0}
            <span class="error-detail">applied before failure: {error.applied.join(", ")}</span>
          {/if}
        </div>
        <button type="button" class="btn ghost small" onclick={() => (error = null)}>Dismiss</button>
      </div>
    {/if}
    {#if notice}
      <div class="banner notice-banner" role="status" data-testid="notice-banner">
        <span>{notice}</span>
        <button type="button" class="btn ghost small" onclick={() => (notice = null)}>Dismiss</button>
      </div>
    {/if}
    {#if watchMessage}
      <div class="banner warning-banner" role="status">
        <span>{connected ? watchMessage : `Daemon disconnected: ${watchMessage}. Waiting for it to return.`}</span>
      </div>
    {/if}
    {#if connecting && !connected}
      <div class="banner info-banner">Connecting to the camera daemon…</div>
    {/if}

    {#if view === "devices"}
      <section class="view-section" data-view="devices">
        <p class="panel-help">
          Cameras reported by the daemon over the named pipe. Selecting a camera changes the workspace panel without
          disconnecting it.
        </p>
        {#if devices.length === 0}
          <div class="empty-state">
            <h2>No cameras reported</h2>
            <p>Start the daemon and connect an OBSBOT camera, then refresh.</p>
          </div>
        {:else}
          <div class="device-grid">
            {#each devices as device (device.id)}
              <button
                type="button"
                class="device-card"
                class:selected={selected?.id === device.id}
                data-device={device.id}
                onclick={() => selectDevice(device.id)}
              >
                <div class="device-card-head">
                  <div>
                    <div class="device-name">{device.name}</div>
                    <div class="device-model">{device.model}</div>
                  </div>
                  {#if selected?.id === device.id}
                    <span class="tag selected-tag">Selected</span>
                  {/if}
                </div>
                <div class="tags">
                  <span class="tag">{device.support}</span>
                  <span class="tag">{device.available ? "available" : "unavailable"}</span>
                  {#if device.leased_by}
                    <span class="tag warn-tag">leased by {device.leased_by}</span>
                  {/if}
                  {#if device.replaced_by}
                    <span class="tag warn-tag">replaced by {device.replaced_by}</span>
                  {/if}
                  <span class="tag">USB {device.usb.vendor}:{device.usb.product}</span>
                </div>
                <dl class="device-facts">
                  <div><dt>ID</dt><dd>{device.id}</dd></div>
                  <div><dt>Serial</dt><dd>{device.serial ?? "not reported"}</dd></div>
                  <div><dt>Firmware</dt><dd>{device.firmware ?? "not reported"}</dd></div>
                  <div><dt>Video node</dt><dd>{device.video_node ?? "not reported"}</dd></div>
                </dl>
              </button>
            {/each}
          </div>
        {/if}
      </section>
    {:else if view === "describe"}
      <section class="view-section" data-view="describe">
        {#if selected}
          <div class="card description-intro">
            <h2>{selected.name} description</h2>
            <p class="panel-help">
              The complete schema the daemon served for this camera: every setting and action, its bounds, conditions
              and warnings. Controls in the camera panels are generated from this schema.
            </p>
            <div class="stats-grid">
              <div><span>Model</span><strong>{selected.model}</strong></div>
              <div><span>Support</span><strong>{selected.support}</strong></div>
              <div><span>Device id</span><strong>{selected.id}</strong></div>
              <div><span>Serial</span><strong>{selected.serial ?? "—"}</strong></div>
              <div><span>Firmware</span><strong>{selected.firmware ?? "—"}</strong></div>
              <div><span>Video node</span><strong>{selected.video_node ?? "—"}</strong></div>
              <div><span>Settings</span><strong>{settingsCount}</strong></div>
              <div><span>Actions</span><strong>{actionsCount}</strong></div>
            </div>
          </div>
          {#each panels as panel (panel.id)}
            <div class="card describe-panel" data-describe-panel={panel.id}>
              <div class="card-head">
                <h3>{panel.label}</h3>
                <span class="tag">{panel.settings.length} settings · {panel.actions.length} actions</span>
              </div>
              {#if panel.settings.length > 0}
                <div class="describe-list">
                  {#each panel.settings as path (path)}
                    {@const setting = selected.settings[path]}
                    {#if setting}
                      <div class="describe-row" data-describe-setting={path}>
                        <div class="describe-name">
                          <strong>{settingLabel(path, setting.label)}</strong>
                          <code>{path}</code>
                        </div>
                        <div class="describe-facts">{describeFacts(setting)}</div>
                        <div class="describe-value">
                          {displayValue(setting, valueAt(selectedState, path), path)}
                        </div>
                      </div>
                    {/if}
                  {/each}
                </div>
              {/if}
              {#if panel.actions.length > 0}
                <div class="describe-list">
                  {#each panel.actions as name (name)}
                    {@const action = selected.actions[name]}
                    {#if action}
                      <div class="describe-row" data-describe-action={name}>
                        <div class="describe-name">
                          <strong>{actionLabel(name, action.label)}</strong>
                          <code>{name}</code>
                        </div>
                        <div class="describe-facts">{actionFacts(name, action)}</div>
                      </div>
                    {/if}
                  {/each}
                </div>
              {/if}
            </div>
          {/each}
        {:else}
          <div class="empty-state">
            <h2>No camera selected</h2>
            <p>Connect a camera to inspect its description.</p>
          </div>
        {/if}
      </section>
    {:else if view === "preview"}
      <section class="view-section preview-view" data-view="preview">
        <div class="card preview-card">
          <div class="card-head">
            <div>
              <h2>Camera preview</h2>
              <p class="panel-help">
                Live frames come from Media Foundation, not the browser camera API. The camera opens only when you press Start.
              </p>
            </div>
            <div class="preview-actions">
              <button
                type="button"
                class="btn"
                data-testid="preview-start"
                disabled={!previewStartGateResult.allowed || previewBusy}
                title={previewStartGateResult.reason ?? ""}
                onclick={() => void startPreview()}
              >{preview.state === "starting" ? "Starting…" : previewBusy ? "Working…" : "Start preview"}</button>
              <button
                type="button"
                class="btn ghost"
                data-testid="preview-stop"
                disabled={!previewStopGateResult.allowed || previewBusy}
                title={previewStopGateResult.reason ?? ""}
                onclick={() => void stopPreview()}
              >Stop preview</button>
              <button
                type="button"
                class="btn ghost"
                data-testid="preview-snapshot"
                disabled={!previewSnapshotGateResult.allowed || previewBusy}
                title={previewSnapshotGateResult.reason ?? ""}
                onclick={() => void takeSnapshot()}
              >Snapshot</button>
            </div>
          </div>
          {#if previewError}
            <div class="banner error-banner" role="alert" data-testid="preview-error">
              <div>
                <strong>{previewError.code}</strong>
                <span>{previewError.message}</span>
              </div>
              <button type="button" class="btn ghost small" onclick={() => (previewError = null)}>Dismiss</button>
            </div>
          {/if}
          <div class="preview-grid">
            <div class="preview-stage" data-preview-state={preview.state} data-testid="preview-stage">
              {#if previewHasFrame}
                <img
                  class="preview-image"
                  src={previewFrame!.image}
                  alt="Live camera preview"
                  data-testid="preview-frame"
                />
                {#if preview.stalled}
                  <div class="preview-stall-overlay" role="status">Stalled — no recent frame</div>
                {/if}
              {:else}
                <div class="preview-placeholder" data-testid="preview-placeholder">
                  <strong>{previewStatusText(preview)}</strong>
                  <span>{preview.message ?? (preview.state === "idle" ? "Start preview to open the camera stream. Preview never starts automatically." : "Waiting for the first frame…")}</span>
                </div>
              {/if}
              <div class="preview-badges">
                <span class="tag" data-testid="preview-state">{previewStatusText(preview)}</span>
                {#if previewLive}
                  <span class="tag live-tag">Live</span>
                {:else if preview.stalled}
                  <span class="tag warn-tag">Stalled</span>
                {/if}
              </div>
            </div>
            <div class="preview-health">
              <h3>Stream health</h3>
              <dl class="preview-facts">
                <div><dt>Status detail</dt><dd data-testid="preview-message">{preview.message ?? previewStateLabel(preview.state)}</dd></div>
                <div><dt>Device present</dt><dd data-testid="preview-device">{preview.device_present ? "yes" : "no"}</dd></div>
                <div><dt>Source opened</dt><dd data-testid="preview-source">{preview.source_opened ? "yes" : "no"}</dd></div>
                <div><dt>Negotiated format</dt><dd data-testid="preview-format">{previewFormatText(preview.format)}</dd></div>
                <div><dt>Measured FPS</dt><dd data-testid="preview-fps">{previewFpsText(preview)}</dd></div>
                <div><dt>Frames</dt><dd data-testid="preview-frames">{preview.frames}</dd></div>
                <div><dt>Last frame age</dt><dd data-testid="preview-age">{previewAgeText(preview.last_frame_age_ms)}</dd></div>
                <div><dt>First frame</dt><dd data-testid="preview-first-frame">{previewFirstFrameText(preview)}</dd></div>
                <div><dt>Dropped for UI rate</dt><dd data-testid="preview-dropped">{preview.dropped_frames}</dd></div>
                <div><dt>Errors</dt><dd data-testid="preview-errors">{preview.errors}</dd></div>
              </dl>
            </div>
          </div>
          {#if preview.state === "asleep" || asleep}
            <div class="preview-reason" role="status" data-testid="preview-asleep-reason">
              <div>
                <strong>Camera asleep</strong>
                <p>{preview.state === "asleep" && preview.message ? preview.message : "The camera is asleep. Wake it before starting preview; preview will not wake it automatically."}</p>
              </div>
              {#if selected?.actions.wake}
                <button
                  type="button"
                  class="btn"
                  data-testid="preview-wake"
                  disabled={busy !== null}
                  onclick={() => void wakeCamera()}
                >Wake camera</button>
              {/if}
            </div>
          {/if}
          {#if preview.state === "conflict"}
            <div class="preview-reason" role="status" data-testid="preview-conflict-reason">
              <div>
                <strong>Camera already in use</strong>
                <p>{preview.message ?? "Another application is streaming from the camera."}</p>
                {#if previewConflictApps.length > 0}
                  <ul class="preview-apps">
                    {#each previewConflictApps as app (app)}
                      <li>{app}</li>
                    {/each}
                  </ul>
                {/if}
              </div>
              <button
                type="button"
                class="btn ghost"
                data-testid="preview-start-confirmed"
                disabled={previewBusy || !connected}
                onclick={() => void startPreviewConfirmed()}
              >Start after confirmation</button>
            </div>
          {/if}
          <div class="preview-snapshot">
            <div class="card-head">
              <div>
                <h3>Snapshot</h3>
                <p class="panel-help">
                  The Snapshot button writes the current decoded frame as a PNG in the app data snapshots folder.
                </p>
              </div>
            </div>
            {#if !previewSnapshotGateResult.allowed}
              <p class="preview-disabled-reason" data-testid="preview-snapshot-reason">{previewSnapshotGateResult.reason}</p>
            {/if}
            {#if previewSnapshotResult}
              <dl class="preview-facts">
                <div><dt>File</dt><dd><code data-testid="preview-snapshot-path">{previewSnapshotResult.path}</code></dd></div>
                <div><dt>Frame size</dt><dd data-testid="preview-snapshot-size">{previewSnapshotResult.width}×{previewSnapshotResult.height}</dd></div>
              </dl>
              <div class="preview-actions">
                <button
                  type="button"
                  class="btn ghost small"
                  data-testid="preview-snapshot-copy"
                  onclick={() => void copyText(previewSnapshotResult!.path, "Snapshot path")}
                >Copy path</button>
              </div>
            {/if}
          </div>
        </div>
      </section>
    {:else if view === "diagnostics"}
      <section class="view-section diagnostics-view" data-view="diagnostics">
        {#if diagnosticsError}
          <div class="banner error-banner" role="alert">
            <div>
              <strong>{diagnosticsError.code}</strong>
              <span>{diagnosticsError.message}</span>
            </div>
            <button type="button" class="btn ghost small" onclick={() => (diagnosticsError = null)}>Dismiss</button>
          </div>
        {/if}
        <div class="card diagnostics-card">
          <div class="card-head">
            <div>
              <h2>Settings and diagnostics</h2>
              <p class="panel-help">
                Application version, log file, sanitized device report for issue reports, and project links.
              </p>
            </div>
            <button
              type="button"
              class="btn"
              disabled={diagnosticsLoading}
              data-testid="diagnostics-refresh"
              onclick={() => void loadDiagnostics()}
            >
              {diagnosticsLoading ? "Loading…" : "Refresh diagnostics"}
            </button>
          </div>
          {#if diagnostics}
            <div class="stats-grid">
              <div><span>Version</span><strong>{diagnostics.version}</strong></div>
              <div><span>Daemon report</span><strong>{diagnostics.report_error ?? "ok"}</strong></div>
              <div><span>Log file</span><strong>{diagnostics.log_path}</strong></div>
            </div>
            <div class="update-section" data-testid="update-section">
              <div class="card-head">
                <div>
                  <h3>Application updates</h3>
                  <p class="panel-help">
                    Checks the signed release manifest and installs with the Windows installer. Updates close the app and stop any embedded daemon.
                  </p>
                </div>
                <button
                  type="button"
                  class="btn"
                  disabled={updateChecking || updateInstalling}
                  data-testid="check-updates"
                  onclick={() => void checkUpdates()}
                >
                  {updateChecking ? "Checking…" : "Check for updates"}
                </button>
              </div>
              {#if updateError}
                <div class="banner error-banner" role="alert">
                  <div>
                    <strong>{updateError.code}</strong>
                    <span>{updateError.message}</span>
                  </div>
                </div>
              {/if}
              {#if updateChecked}
                {#if updateCheck}
                  <p data-testid="update-status">
                    <strong>Update {updateCheck.version} available</strong>
                    (installed {updateCheck.current_version}).
                  </p>
                  {#if updateCheck.notes}
                    <pre class="diagnostics-pre">{updateCheck.notes}</pre>
                  {/if}
                  <div class="diagnostics-actions">
                    <button
                      type="button"
                      class="btn"
                      disabled={updateInstalling}
                      data-testid="install-update"
                      onclick={() => void installUpdate()}
                    >
                      {updateInstalling ? "Installing…" : `Install update ${updateCheck.version}`}
                    </button>
                  </div>
                {:else}
                  <p class="panel-help" data-testid="update-status">
                    OBSBot4Windows {diagnostics.version} is up to date.
                  </p>
                {/if}
              {/if}
            </div>
            <label class="diagnostics-toggle">
              <input
                type="checkbox"
                checked={diagnostics.autostart}
                disabled={autostartBusy}
                data-testid="autostart-toggle"
                onchange={(event) => void changeAutostart(event.currentTarget.checked)}
              />
              <span>Start with Windows {diagnostics.autostart ? "(enabled)" : "(disabled)"}</span>
            </label>
            <div class="diagnostics-actions">
              <button
                type="button"
                class="btn"
                onclick={() => void copyText(diagnostics!.report, "Device report")}
              >
                Copy device report
              </button>
              <button
                type="button"
                class="btn"
                onclick={() => void copyText(diagnostics!.logs, "Logs")}
              >
                Copy logs
              </button>
              <button type="button" class="btn ghost" onclick={() => void openLink(diagnostics!.readme_url)}>
                Open README
              </button>
              <button type="button" class="btn ghost" onclick={() => void openLink(diagnostics!.limitations_url)}>
                Open known limitations
              </button>
              <button type="button" class="btn ghost" onclick={() => void openLink(diagnostics!.releases_url)}>
                Open releases
              </button>
            </div>
            <div>
              <h3>Sanitized device report</h3>
              <p class="panel-help">
                USB facts only; device IDs, names and serial numbers are omitted.
              </p>
              <pre class="diagnostics-pre" data-testid="diagnostics-report">{diagnostics.report}</pre>
            </div>
            <div>
              <h3>Application log</h3>
              <pre class="diagnostics-pre" data-testid="diagnostics-logs">{diagnostics.logs || "No log entries yet."}</pre>
            </div>
          {:else if diagnosticsLoading}
            <p class="panel-help">Loading diagnostics…</p>
          {:else}
            <p class="panel-help">Open diagnostics to load the version, report and logs.</p>
          {/if}
        </div>
      </section>
    {:else if !selected}
      <div class="empty-state">
        <h2>No cameras available</h2>
        <p>Connect the camera and start the daemon on the named pipe, then refresh.</p>
      </div>
    {:else if activePanel}
      <section class="panel" data-panel-view={activePanel.id}>
        <div class="panel-head">
          <h2>{activePanel.label}</h2>
          <p class="panel-help">{activePanel.help}</p>
        </div>

        {#if activePanel.id === "overview"}
          <div class="card hero-card">
            <div class="hero-main">
              <div class="eyebrow">{selected.model} · {selected.id}</div>
              <h3>{selected.name}</h3>
              <div class="tags hero-tags">
                <span class="tag">{selected.support}</span>
                <span class="tag" class:warn-tag={!selected.available}>
                  {selected.available ? "available" : "unavailable"}
                </span>
                {#if selected.leased_by}
                  <span class="tag warn-tag">leased by {selected.leased_by}</span>
                {/if}
                {#if selectedState}
                  <span class="tag" class:warn-tag={asleep}>{asleep ? "Asleep" : "Awake"}</span>
                  <span class="tag" class:warn-tag={onAir}>{onAir ? "On air" : "Not streaming"}</span>
                {:else}
                  <span class="tag">State not read yet</span>
                {/if}
              </div>
              {#if asleep}
                <p class="sleep-note">
                  The camera is asleep. Settings marked ignored while asleep are disabled until wake; use Wake below or
                  the Sleep panel.
                </p>
              {/if}
            </div>
            <div class="hero-facts">
              <div><span>Firmware</span><strong>{selected.firmware ?? "—"}</strong></div>
              <div><span>Serial</span><strong>{selected.serial ?? "—"}</strong></div>
              <div><span>USB</span><strong>{selected.usb.vendor}:{selected.usb.product}</strong></div>
              <div><span>Product name</span><strong>{selected.usb.product_name ?? "—"}</strong></div>
              <div><span>Video node</span><strong>{selected.video_node ?? "—"}</strong></div>
              <div>
                <span>Apps using camera</span>
                <strong>{onAirApps ? appListText(onAirApps) || "reported" : "none"}</strong>
              </div>
            </div>
          </div>

          <div class="card preview-compact" data-testid="overview-preview">
            <div class="card-head">
              <div>
                <h3>Live preview</h3>
                <p class="panel-help">{previewStatusText(preview)} · {previewFormatText(preview.format)}</p>
              </div>
              <div class="preview-actions">
                {#if previewStartGateResult.allowed}
                  <button
                    type="button"
                    class="btn"
                    data-testid="overview-preview-start"
                    disabled={previewBusy || !connected}
                    onclick={() => void startPreview()}
                  >Start preview</button>
                {:else if previewStopGateResult.allowed}
                  <button
                    type="button"
                    class="btn ghost"
                    data-testid="overview-preview-stop"
                    disabled={previewBusy}
                    onclick={() => void stopPreview()}
                  >Stop preview</button>
                {/if}
                <button
                  type="button"
                  class="btn ghost"
                  data-testid="overview-preview-open"
                  onclick={() => {
                    view = "preview";
                    error = null;
                    notice = null;
                  }}
                >Open preview</button>
              </div>
            </div>
            <div class="preview-compact-body">
              {#if previewHasFrame}
                <img
                  class="preview-compact-image"
                  src={previewFrame!.image}
                  alt="Live camera preview"
                  data-testid="overview-preview-frame"
                />
              {:else}
                <div class="preview-compact-placeholder" data-testid="overview-preview-status">
                  <strong>{previewStatusText(preview)}</strong>
                  {#if preview.message}
                    <span>{preview.message}</span>
                  {:else if preview.state === "idle"}
                    <span>Preview never starts automatically. Use Start preview when you are ready.</span>
                  {/if}
                </div>
              {/if}
              <div class="preview-compact-stats">
                <div><span>Negotiated format</span><strong>{previewFormatText(preview.format)}</strong></div>
                <div><span>Measured FPS</span><strong>{previewFpsText(preview)}</strong></div>
                <div><span>Frames</span><strong>{preview.frames}</strong></div>
                <div><span>Last frame</span><strong>{previewAgeText(preview.last_frame_age_ms)}</strong></div>
              </div>
            </div>
            {#if asleep || preview.state === "asleep"}
              <p class="sleep-note">Camera is asleep. Open Preview to wake it before starting the preview.</p>
            {/if}
            {#if preview.state === "conflict"}
              <p class="sleep-note">Camera is in use{previewConflictApps.length > 0 ? ` by ${previewConflictApps.join(", ")}` : ""}. Open Preview to review the conflict before starting.</p>
            {/if}
          </div>

          {#if showGimbalPad}
            <GimbalPad
              actions={selected.actions}
              cameraState={selectedState}
              moveGate={gimbalMoveGate}
              turnGate={gimbalTurnGate}
              stopAllowed={gimbalStopAllowed}
              stopReason={gimbalStopReason}
              busy={busy !== null}
              compact={true}
              onMove={padMove}
              onJogStart={padJogStart}
              onJog={padJog}
              onStop={padStop}
            />
          {/if}

          <div class="card">
            <div class="card-head">
              <h3>Live state</h3>
              <span class="tag">{selectedRev !== null ? `rev ${selectedRev}` : "not read"}</span>
            </div>
            {#if overviewLiveRows.length === 0}
              <p class="muted">No live settings described for this camera.</p>
            {:else}
              <div class="state-grid">
                {#each overviewLiveRows as row (row.path)}
                  <div class="state-card" data-quick={row.path}>
                    <span>{row.label}</span>
                    <strong>{row.text}</strong>
                    <code>{row.path}</code>
                  </div>
                {/each}
              </div>
            {/if}
          </div>

          {#if activePanel.quickActions.length > 0}
            <div class="card">
              <div class="card-head">
                <h3>Quick actions</h3>
                <span class="tag">Explicit confirmations and readback</span>
              </div>
              <div class="action-grid">
                {#each activePanel.quickActions as name (name)}
                  {@const action = selected.actions[name]}
                  {#if action}
                    <ActionCard
                      {name}
                      {action}
                      cameraState={selectedState}
                      gate={actionGates[name]}
                      busy={busy !== null}
                      onAct={runAction}
                      confirm={askConfirm}
                      onTrackingStep={askTrackingStep}
                    />
                  {/if}
                {/each}
              </div>
            </div>
          {/if}

          {#if usbFacts}
            <div class="card">
              <div class="card-head">
                <h3>USB and hardware</h3>
                <span class="tag">From the Windows bus</span>
              </div>
              <div class="stats-grid">
                <div><span>Vendor</span><strong>{usbFacts.vendor}</strong></div>
                <div><span>Product</span><strong>{usbFacts.product}</strong></div>
                <div><span>Product name</span><strong>{usbFacts.product_name ?? "—"}</strong></div>
                <div><span>bcdDevice</span><strong>{usbFacts.bcd_device}</strong></div>
                <div><span>USB path</span><strong>{usbFacts.path}</strong></div>
                <div><span>Serial present</span><strong>{usbFacts.serial_present ? "yes" : "no"}</strong></div>
              </div>
              {#if usbFacts.interfaces.length > 0}
                <div class="tags">
                  <span class="tag-label">Interfaces</span>
                  {#each usbFacts.interfaces as iface, index (`${iface}-${index}`)}
                    <span class="tag">{iface}</span>
                  {/each}
                </div>
              {/if}
              {#if usbFacts.extension_units.length > 0}
                <div class="tags">
                  <span class="tag-label">Extension units</span>
                  {#each usbFacts.extension_units as unit (unit.unit)}
                    <span class="tag">unit {unit.unit} · {unit.guid} · {unit.controls} controls</span>
                  {/each}
                </div>
              {/if}
            </div>
          {/if}

          <div class="card">
            <div class="card-head">
              <h3>Model capabilities</h3>
              <span class="tag">{settingsCount} settings · {actionsCount} actions</span>
            </div>
            <div class="stats-grid">
              <div><span>Settings</span><strong>{settingsCount}</strong></div>
              <div><span>Actions</span><strong>{actionsCount}</strong></div>
              {#each limitEntries as [name, limit] (name)}
                <div><span>{name}</span><strong>{limit}</strong></div>
              {/each}
            </div>
          </div>
        {:else}
          {#if activePanel.id === "gimbal" && showGimbalPad}
            <div class="gimbal-panel-block">
              <GimbalPad
                actions={selected.actions}
                cameraState={selectedState}
                moveGate={gimbalMoveGate}
                turnGate={gimbalTurnGate}
                stopAllowed={gimbalStopAllowed}
                stopReason={gimbalStopReason}
                busy={busy !== null}
                onMove={padMove}
                onJogStart={padJogStart}
                onJog={padJog}
                onStop={padStop}
              />
            </div>
          {/if}

          {#if activeSettingGroups.length > 0}
            {#each activeSettingGroups as group (group.label)}
              <div class="card settings-group" data-group={group.label}>
                <div class="card-head">
                  <h3>{group.label}</h3>
                  <span class="tag">{group.items.length} settings</span>
                </div>
                {#each group.items as [path, setting] (path)}
                  <SettingRow
                    {path}
                    {setting}
                    value={valueAt(selectedState, path)}
                    pendingValue={pendingFor(path)}
                    unread={unreadFor(path)}
                    gate={settingGates[path]}
                    busy={busy !== null}
                    onApply={applyLeaf}
                    confirm={askConfirm}
                  />
                {/each}
              </div>
            {/each}
          {/if}

          {#if activePanel.actions.length > 0}
            {#if activePanel.id === "gimbal"}
              <details class="card advanced-actions" data-testid="gimbal-advanced">
                <summary>
                  <strong>Advanced parameter forms</strong>
                  <span class="tag">raw gimbal.move / gimbal.turn / gimbal.stop</span>
                </summary>
                <div class="action-grid">
                  {#each activePanel.actions as name (name)}
                    {@const action = selected.actions[name]}
                    {#if action}
                      <ActionCard
                        {name}
                        {action}
                        cameraState={selectedState}
                        gate={actionGates[name]}
                        busy={busy !== null}
                        onAct={runAction}
                        confirm={askConfirm}
                        onTrackingStep={askTrackingStep}
                      />
                    {/if}
                  {/each}
                </div>
              </details>
            {:else}
              <div class="card actions-card">
                <div class="card-head">
                  <h3>Actions</h3>
                  <span class="tag">
                    {activePanel.actions.length} actions · parameters sent as described by the daemon
                  </span>
                </div>
                <div class="action-grid">
                  {#each activePanel.actions as name (name)}
                    {@const action = selected.actions[name]}
                    {#if action}
                      <ActionCard
                        {name}
                        {action}
                        cameraState={selectedState}
                        gate={actionGates[name]}
                        busy={busy !== null}
                        onAct={runAction}
                        confirm={askConfirm}
                        onTrackingStep={askTrackingStep}
                      />
                    {/if}
                  {/each}
                </div>
              </div>
            {/if}
          {/if}

          {#if activeSettingGroups.length === 0 && activePanel.actions.length === 0}
            <div class="empty-state">
              <h2>Nothing described for {activePanel.label}</h2>
              <p>This camera's description has no settings or actions in this panel.</p>
            </div>
          {/if}
        {/if}
      </section>
    {:else}
      <div class="empty-state">
        <h2>Nothing to show</h2>
        <p>Select a camera or a tool from the sidebar.</p>
      </div>
    {/if}
  </main>

  <PromptModal request={promptRequest} onchoose={choosePrompt} />
</div>

<style>
  :global(:root) {
    color-scheme: dark;
  }
</style>
