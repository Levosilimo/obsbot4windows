<script lang="ts">
  import { onMount } from "svelte";
  import type { UnlistenFn } from "@tauri-apps/api/event";
  import * as api from "./api";
  import ActionCard from "./ActionCard.svelte";
  import PromptModal from "./PromptModal.svelte";
  import SettingRow from "./SettingRow.svelte";
  import { actionLabel, sectionLabel, settingLabel, valueLabel } from "./labels";
  import {
    actionTitle,
    conditionSummary,
    displayValue,
    gateAction,
    gateSetting,
    panelsForDevice,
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

  let selected = $derived(devices.find((device) => device.id === selectedId) ?? devices[0] ?? null);
  let selectedState = $derived<State | null>(selected && states[selected.id] ? states[selected.id].state : null);
  let selectedRev = $derived(selected && states[selected.id] ? states[selected.id].rev : null);
  let panels = $derived(selected ? panelsForDevice(selected) : []);
  let isTools = $derived(view === "devices" || view === "describe" || view === "diagnostics");
  let activePanel = $derived(
    panels.find((panel) => panel.id === view) ?? panels.find((panel) => panel.id === "overview") ?? panels[0] ?? null,
  );
  let gateContext = $derived<GateContext>({ connected, busy: busy !== null });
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
  let usbFacts = $derived(selected?.usb ?? null);
  let limitEntries = $derived(selected ? Object.entries(selected.limits) : []);
  let settingsCount = $derived(selected ? Object.keys(selected.settings).length : 0);
  let actionsCount = $derived(selected ? Object.keys(selected.actions).length : 0);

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
      await loadInitial();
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
        <h1>{#if view === "devices"}Devices{:else if view === "describe"}Device description{:else if view === "diagnostics"}Diagnostics{:else}{activePanel?.label ?? "Camera"}{/if}</h1>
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
