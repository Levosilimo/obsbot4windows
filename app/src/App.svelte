<script lang="ts">
  import { onMount } from "svelte";
  import type { UnlistenFn } from "@tauri-apps/api/event";
  import * as api from "./api";
  import type { Action, Bound, BridgeError, BridgeEvent, Device, HelloOk, RevState, Setting, State, UnitSpec } from "./types";

  type View = "overview" | "devices" | "describe";

  const groupLabels: Record<string, string> = {
    image: "Image",
    exposure: "Exposure",
    focus: "Focus",
    framing: "Framing",
    zoom: "Zoom",
    tracking: "Tracking",
    gimbal: "Gimbal",
    gestures: "Gestures",
    zone: "Zones",
    hand: "Hand",
    audio: "Audio",
    led: "LED",
    usb: "USB",
    sleep: "Sleep",
    power_on: "Power on",
    on_air: "On air",
    presets: "Presets",
    views: "Views",
  };

  const overviewPaths: Array<[string, string]> = [
    ["asleep", "Camera state"],
    ["on_air.active", "On air"],
    ["on_air.apps", "Using the camera"],
    ["tracking.mode", "Tracking mode"],
    ["gimbal.pan", "Pan"],
    ["gimbal.tilt", "Tilt"],
    ["zoom.factor", "Zoom"],
    ["exposure.mode", "Exposure mode"],
    ["image.brightness", "Brightness"],
    ["image.white_balance.auto", "Auto white balance"],
    ["image.frame_rate", "Frame rate"],
    ["audio.enabled", "Audio"],
  ];

  let snapshot = $state<HelloOk | null>(null);
  let devices = $state<Device[]>([]);
  let states = $state<Record<string, RevState>>({});
  let selectedId = $state<string | null>(null);
  let view = $state<View>("overview");
  let connected = $state(false);
  let connecting = $state(true);
  let loadingState = $state(false);
  let error = $state<BridgeError | null>(null);
  let lastEventAt = $state<string | null>(null);
  let watchMessage = $state<string | null>(null);

  let selected = $derived(devices.find((device) => device.id === selectedId) ?? devices[0] ?? null);
  let selectedState = $derived<State | null>(selected && states[selected.id] ? states[selected.id].state : null);
  let selectedRev = $derived(selected && states[selected.id] ? states[selected.id].rev : null);
  let overviewRows = $derived(
    overviewPaths
      .map(([path, label]) => ({ path, label, value: valueAt(selectedState, path) }))
      .filter((row) => row.value !== undefined),
  );
  let settingEntries = $derived(
    selected ? Object.entries(selected.settings).sort(([left], [right]) => left.localeCompare(right)) : [],
  );
  let settingGroups = $derived(groupSettings(settingEntries));
  let actionEntries = $derived(
    selected ? Object.entries(selected.actions).sort(([left], [right]) => left.localeCompare(right)) : [],
  );
  let limitEntries = $derived(selected ? Object.entries(selected.limits) : []);

  function applyHello(next: HelloOk): void {
    snapshot = next;
    devices = next.devices;
    states = next.states;
    connected = true;
    connecting = false;
    watchMessage = null;
    if (!selectedId || !next.devices.some((device) => device.id === selectedId)) {
      selectedId = next.devices[0]?.id ?? null;
    }
  }

  function handleEvent(event: BridgeEvent): void {
    lastEventAt = new Date().toLocaleTimeString();
    if (event.kind === "connected") {
      applyHello(event.hello);
    } else if (event.kind === "state") {
      states = { ...states, [event.device]: { rev: event.rev, state: event.state } };
    } else if (event.kind === "devices") {
      devices = event.devices;
      if (selectedId && !event.devices.some((device) => device.id === selectedId)) {
        selectedId = event.devices[0]?.id ?? null;
      }
    } else if (event.kind === "disconnected") {
      connected = false;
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

  async function refreshState(id: string | null = selectedId): Promise<void> {
    if (!id) {
      return;
    }
    loadingState = true;
    try {
      const reply = await api.getState(id);
      states = { ...states, [id]: { rev: reply.rev, state: reply.state } };
      connected = true;
      error = null;
    } catch (failure) {
      error = api.toBridgeError(failure);
    } finally {
      loadingState = false;
    }
  }

  function selectDevice(id: string): void {
    selectedId = id;
    error = null;
    view = "overview";
    void refreshState(id);
  }

  function valueAt(state: State | null, path: string): unknown {
    if (!state) {
      return undefined;
    }
    let node: unknown = state;
    for (const part of path.split(".")) {
      if (node && typeof node === "object" && part in node) {
        node = (node as Record<string, unknown>)[part];
      } else {
        return undefined;
      }
    }
    return node;
  }

  function displayValue(value: unknown): string {
    if (value === undefined) {
      return "—";
    }
    if (value === null) {
      return "not set";
    }
    if (typeof value === "boolean") {
      return value ? "on" : "off";
    }
    if (typeof value === "number") {
      return Number.isInteger(value) ? String(value) : String(Math.round(value * 1000) / 1000);
    }
    if (typeof value === "string") {
      return value;
    }
    if (Array.isArray(value)) {
      return value.length === 0
        ? "none"
        : value
            .map((item) => {
              if (item && typeof item === "object" && "name" in item) {
                return String((item as { name: unknown }).name);
              }
              return JSON.stringify(item);
            })
            .join(", ");
    }
    return JSON.stringify(value);
  }

  function groupSettings(entries: Array<[string, Setting]>): Array<{ name: string; label: string; items: Array<[string, Setting]> }> {
    const groups = new Map<string, Array<[string, Setting]>>();
    for (const entry of entries) {
      const name = entry[0].split(".")[0];
      const group = groups.get(name) ?? [];
      group.push(entry);
      groups.set(name, group);
    }
    return Array.from(groups.entries()).map(([name, items]) => ({
      name,
      label: groupLabels[name] ?? name,
      items,
    }));
  }

  function boundText(bound: Bound): string {
    if (typeof bound === "number") {
      return String(bound);
    }
    return Object.entries(bound)
      .map(([component, value]) => `${component} ${value}`)
      .join(", ");
  }

  function unitText(unit: UnitSpec): string {
    if (typeof unit === "string") {
      return unit;
    }
    return Object.entries(unit)
      .map(([component, value]) => `${component} ${value}`)
      .join(", ");
  }

  function settingFacts(setting: Setting): string[] {
    const facts: string[] = [];
    if (setting.values?.length) {
      facts.push(`values: ${setting.values.join(" | ")}`);
    }
    if (setting.writable?.length) {
      facts.push(`writable: ${setting.writable.join(" | ")}`);
    }
    const min = setting.min;
    const max = setting.max;
    if (min !== undefined || max !== undefined) {
      const low = min !== undefined ? boundText(min) : "−∞";
      const high = max !== undefined ? boundText(max) : "+∞";
      facts.push(`range ${low} .. ${high}`);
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
    if (setting.readonly) {
      facts.push("read-only");
    }
    if (setting.writable_null) {
      facts.push("null writable");
    }
    if (setting.nullable) {
      facts.push("nullable");
    }
    if (setting.asleep) {
      facts.push(`asleep: ${setting.asleep}`);
    }
    if (setting.warning?.length) {
      facts.push(`warning: ${setting.warning.join(", ")}`);
    }
    if (setting.settle_ms !== undefined) {
      facts.push(`settles in ${setting.settle_ms} ms`);
    }
    for (const requirement of setting.requires ?? []) {
      facts.push(`requires ${requirement.path} = ${displayValue(requirement.equals)}`);
    }
    if (setting.live) {
      facts.push(`live ${setting.live}`);
    }
    if (setting.optional) {
      facts.push("optional");
    }
    return facts;
  }

  function actionFacts(action: Action): string[] {
    const facts: string[] = [];
    if (action.asleep) {
      facts.push(`asleep: ${action.asleep}`);
    }
    if (action.warning?.length) {
      facts.push(`warning: ${action.warning.join(", ")}`);
    }
    for (const requirement of action.requires ?? []) {
      facts.push(`requires ${requirement.path} = ${displayValue(requirement.equals)}`);
    }
    return facts;
  }

  function actionParams(action: Action): Array<[string, Setting]> {
    return Object.entries(action.params).sort(([left], [right]) => left.localeCompare(right));
  }

  function actionResults(action: Action): Array<[string, Setting]> {
    return Object.entries(action.result ?? {});
  }

  function statusLabel(device: Device): string {
    const state = states[device.id]?.state;
    if (!device.available) {
      return "unavailable";
    }
    if (valueAt(state ?? null, "asleep") === true) {
      return "asleep";
    }
    if (valueAt(state ?? null, "on_air.active") === true) {
      return "on air";
    }
    return "ready";
  }

  function supportClass(support: string): string {
    return support === "tested" ? "tested" : support === "untested" ? "untested" : "unsupported";
  }

  onMount(() => {
    let active = true;
    let unlisten: UnlistenFn | null = null;
    void api.onBridgeEvent((event) => {
      if (active) {
        handleEvent(event);
      }
    }).then((stop) => {
      if (active) {
        unlisten = stop;
      } else {
        stop();
      }
    });
    void loadInitial();
    return () => {
      active = false;
      unlisten?.();
    };
  });
</script>

<main class="shell">
  <aside class="sidebar">
    <div class="brand">
      <div class="brand-mark" aria-hidden="true">
        <svg viewBox="0 0 32 32" width="28" height="28">
          <rect x="4" y="8" width="20" height="16" rx="4" fill="currentColor" opacity="0.2" />
          <circle cx="14" cy="16" r="5" fill="currentColor" />
          <path d="M23 13l5-3v12l-5-3z" fill="currentColor" />
        </svg>
      </div>
      <div>
        <div class="brand-name">OBSBot4Windows</div>
        <div class="brand-tag">Tiny 2 Lite desktop control</div>
      </div>
    </div>

    <nav class="nav" aria-label="Sections">
      <button class={view === "overview" ? "active" : ""} onclick={() => (view = "overview")}>
        <span class="nav-dot"></span>
        Overview
      </button>
      <button class={view === "devices" ? "active" : ""} onclick={() => (view = "devices")}>
        <span class="nav-dot"></span>
        Devices
        <span class="count">{devices.length}</span>
      </button>
      <button class={view === "describe" ? "active" : ""} onclick={() => (view = "describe")}>
        <span class="nav-dot"></span>
        Describe
      </button>
    </nav>

    <div class="sidebar-section">
      <label class="field-label" for="device-select">Camera</label>
      {#if devices.length > 0}
        <select
          id="device-select"
          class="device-select"
          value={selected?.id ?? ""}
          onchange={(event) => selectDevice((event.currentTarget as HTMLSelectElement).value)}
        >
          {#each devices as device (device.id)}
            <option value={device.id}>{device.name} · {device.model}</option>
          {/each}
        </select>
      {:else}
        <div class="empty-small">No cameras discovered</div>
      {/if}
    </div>

    <div class="sidebar-footer">
      <div class={`connection-card${connected ? " online" : ""}`}>
        <span class="status-dot"></span>
        <div>
          <div class="connection-title">{connected ? "Daemon connected" : connecting ? "Connecting" : "Daemon offline"}</div>
          <div class="connection-detail">
            {#if snapshot}
              protocol {snapshot.protocol} · daemon {snapshot.daemon}
            {:else}
              {watchMessage ?? "Waiting for protocol 2"}
            {/if}
          </div>
        </div>
      </div>
      <div class="footnote">Read-only shell · protocol 2 over local IPC</div>
    </div>
  </aside>

  <section class="content">
    <header class="topbar">
      <div>
        <div class="eyebrow">Windows desktop app</div>
        <h1>{view === "overview" ? "Overview" : view === "devices" ? "Devices" : "Describe"}</h1>
      </div>
      <div class="topbar-actions">
        <span class={`pill ${connected ? "pill-online" : "pill-offline"}`}>
          <span class="pill-dot"></span>
          {connected ? "Connected" : "Offline"}
        </span>
        <button class="button ghost" disabled={loadingState || !selected} onclick={() => void refreshState()}>
          {loadingState ? "Refreshing…" : "Refresh state"}
        </button>
      </div>
    </header>

    {#if error}
      <div class="banner error" role="alert">
        <div>
          <strong>{error.code}</strong>
          <span>{error.message}</span>
          {#if error.failed}
            <span class="banner-detail">failed: {error.failed}</span>
          {/if}
        </div>
        <button class="banner-close" aria-label="Dismiss error" onclick={() => (error = null)}>×</button>
      </div>
    {/if}

    {#if watchMessage && !connected}
      <div class="banner warning" role="status">
        <span>{watchMessage}</span>
      </div>
    {/if}

    {#if view === "overview"}
      {#if !snapshot && connecting}
        <div class="panel placeholder">
          <div class="spinner"></div>
          <div>Connecting to the OBSBot4Windows daemon…</div>
        </div>
      {:else if selected}
        <div class="hero panel">
          <div class="hero-main">
            <div class="hero-kicker">Selected camera</div>
            <h2>{selected.name}</h2>
            <div class="hero-tags">
              <span class="tag mono">{selected.model}</span>
              <span class="tag {supportClass(selected.support)}">{selected.support}</span>
              <span class="tag">USB {selected.usb.vendor}:{selected.usb.product}</span>
              {#if selected.firmware}
                <span class="tag">firmware {selected.firmware}</span>
              {/if}
              <span class="tag state-{statusLabel(selected).replace(" ", "-")}">{statusLabel(selected)}</span>
            </div>
          </div>
          <div class="hero-meta">
            <div>
              <span class="meta-label">Device id</span>
              <span class="mono">{selected.id}</span>
            </div>
            <div>
              <span class="meta-label">State revision</span>
              <span class="mono">{selectedRev ?? "—"}</span>
            </div>
            <div>
              <span class="meta-label">Video node</span>
              <span class="mono">{selected.video_node ?? "—"}</span>
            </div>
          </div>
        </div>

        <div class="grid two">
          <div class="panel">
            <div class="panel-head">
              <h3>Live state</h3>
              {#if selectedRev !== null}
                <span class="muted mono">rev {selectedRev}</span>
              {/if}
            </div>
            {#if overviewRows.length > 0}
              <dl class="kv-list">
                {#each overviewRows as row (row.path)}
                  <div class="kv-row">
                    <dt>{row.label}<span>{row.path}</span></dt>
                    <dd class="mono">{displayValue(row.value)}</dd>
                  </div>
                {/each}
              </dl>
            {:else}
              <div class="empty-small">No state values have arrived yet.</div>
            {/if}
          </div>

          <div class="panel">
            <div class="panel-head">
              <h3>USB and hardware</h3>
            </div>
            <dl class="kv-list">
              <div class="kv-row">
                <dt>Product</dt>
                <dd>{selected.usb.product_name ?? "—"}</dd>
              </div>
              <div class="kv-row">
                <dt>USB revision</dt>
                <dd class="mono">{selected.usb.bcd_device}</dd>
              </div>
              <div class="kv-row">
                <dt>USB path</dt>
                <dd class="mono">{selected.usb.path}</dd>
              </div>
              <div class="kv-row">
                <dt>Serial present</dt>
                <dd>{selected.usb.serial_present ? "yes" : "no"}</dd>
              </div>
              <div class="kv-row">
                <dt>Interfaces</dt>
                <dd class="mono">{selected.usb.interfaces.join(", ") || "—"}</dd>
              </div>
              <div class="kv-row">
                <dt>Extension units</dt>
                <dd class="mono">
                  {#each selected.usb.extension_units as unit (unit.unit)}
                    <span class="unit-chip">unit {unit.unit} · {unit.guid}</span>
                  {:else}
                    none
                  {/each}
                </dd>
              </div>
            </dl>
          </div>
        </div>

        <div class="panel">
          <div class="panel-head">
            <h3>Capabilities at a glance</h3>
            <button class="link" onclick={() => (view = "describe")}>Open description →</button>
          </div>
          <div class="stat-grid">
            <div class="stat">
              <div class="stat-number">{Object.keys(selected.settings).length}</div>
              <div class="stat-label">settings described</div>
            </div>
            <div class="stat">
              <div class="stat-number">{Object.keys(selected.actions).length}</div>
              <div class="stat-label">actions described</div>
            </div>
            <div class="stat">
              <div class="stat-number">{Object.keys(selected.limits).length}</div>
              <div class="stat-label">limits described</div>
            </div>
            <div class="stat">
              <div class="stat-number">{selectedState?.unread?.length ?? 0}</div>
              <div class="stat-label">unread leaves</div>
            </div>
          </div>
        </div>
      {:else}
        <div class="panel placeholder">
          <div class="empty-icon">◎</div>
          <h2>No camera found</h2>
          <p>The daemon is reachable, but it reported no devices. Connect an OBSBOT Tiny 2 Lite or start the daemon in fake mode to explore the interface.</p>
        </div>
      {/if}
    {:else if view === "devices"}
      <div class="section-intro">Devices reported by the protocol 2 daemon. Select a card to focus it in Overview.</div>
      <div class="device-grid">
        {#each devices as device (device.id)}
          <button class={`device-card${device.id === selected?.id ? " selected-device" : ""}`} onclick={() => selectDevice(device.id)}>
            <div class="device-card-top">
              <div>
                <div class="device-name">{device.name}</div>
                <div class="device-model mono">{device.model} · {device.id}</div>
              </div>
              <span class="tag {supportClass(device.support)}">{device.support}</span>
            </div>
            <div class="device-details">
              <div><span>USB</span> {device.usb.vendor}:{device.usb.product}</div>
              <div><span>Path</span> {device.usb.path}</div>
              <div><span>Firmware</span> {device.firmware ?? "—"}</div>
              <div><span>State</span> {statusLabel(device)}</div>
            </div>
            <div class="device-card-foot">
              <span>{Object.keys(device.settings).length} settings · {Object.keys(device.actions).length} actions</span>
              {#if device.id === selected?.id}
                <span class="selected-label">Selected</span>
              {/if}
            </div>
          </button>
        {:else}
          <div class="panel placeholder">
            <div class="empty-icon">◎</div>
            <h2>No devices</h2>
            <p>Start the daemon with a connected Tiny 2 Lite, or launch the app with <code>--fake</code>.</p>
          </div>
        {/each}
      </div>
    {:else if view === "describe"}
      {#if selected}
        <div class="section-intro">
          Read-only description of <strong>{selected.name}</strong>. Every bound, value list and requirement comes from the daemon's protocol 2 <code>describe</code> data.
        </div>
        <div class="grid two describe-top">
          <div class="panel">
            <div class="panel-head">
              <h3>Device entry</h3>
              <span class="tag {supportClass(selected.support)}">{selected.support}</span>
            </div>
            <dl class="kv-list">
              <div class="kv-row"><dt>Id</dt><dd class="mono">{selected.id}</dd></div>
              <div class="kv-row"><dt>Name</dt><dd>{selected.name}</dd></div>
              <div class="kv-row"><dt>Model</dt><dd class="mono">{selected.model}</dd></div>
              <div class="kv-row"><dt>Serial</dt><dd class="mono">{selected.serial ?? "—"}</dd></div>
              <div class="kv-row"><dt>Firmware</dt><dd class="mono">{selected.firmware ?? "—"}</dd></div>
              <div class="kv-row"><dt>Available</dt><dd>{selected.available ? "yes" : "no"}</dd></div>
            </dl>
          </div>
          <div class="panel">
            <div class="panel-head"><h3>Limits</h3></div>
            {#if limitEntries.length > 0}
              <dl class="kv-list">
                {#each limitEntries as [path, limit] (path)}
                  <div class="kv-row"><dt class="mono">{path}</dt><dd class="mono">{limit}</dd></div>
                {/each}
              </dl>
            {:else}
              <div class="empty-small">No limits declared.</div>
            {/if}
          </div>
        </div>

        {#each settingGroups as group (group.name)}
          <div class="panel group-panel">
            <div class="panel-head">
              <h3>{group.label} <span class="group-count">{group.items.length}</span></h3>
              <span class="muted mono">{group.name}.*</span>
            </div>
            <div class="setting-list">
              {#each group.items as [path, setting] (path)}
                <div class={`setting-row${setting.readonly ? " readonly" : ""}`}>
                  <div class="setting-title">
                    <span class="setting-label">{setting.label}</span>
                    <span class="mono setting-path">{path}</span>
                    {#if setting.readonly}
                      <span class="mini-tag">read-only</span>
                    {/if}
                  </div>
                  <div class="setting-value mono">
                    {displayValue(valueAt(selectedState, path))}
                  </div>
                  <div class="setting-type mono">{setting.type}</div>
                  {#if settingFacts(setting).length > 0}
                    <div class="setting-facts">
                      {#each settingFacts(setting) as fact}
                        <span class="fact">{fact}</span>
                      {/each}
                    </div>
                  {/if}
                </div>
              {/each}
            </div>
          </div>
        {/each}

        <div class="panel group-panel">
          <div class="panel-head">
            <h3>Actions <span class="group-count">{actionEntries.length}</span></h3>
            <span class="muted mono">do</span>
          </div>
          <div class="action-list">
            {#each actionEntries as [name, action] (name)}
              <div class="action-row">
                <div class="setting-title">
                  <span class="setting-label">{action.label}</span>
                  <span class="mono setting-path">{name}</span>
                </div>
                {#if actionFacts(action).length > 0}
                  <div class="setting-facts">
                    {#each actionFacts(action) as fact}
                      <span class="fact">{fact}</span>
                    {/each}
                  </div>
                {/if}
                {#if actionParams(action).length > 0}
                  <div class="params">
                    <div class="params-title">Parameters</div>
                    {#each actionParams(action) as [paramName, param] (paramName)}
                      <div class="param-row">
                        <span class="mono param-name">{paramName}</span>
                        <span>{param.label}</span>
                        <span class="mono muted">{param.type}</span>
                        {#each settingFacts(param) as fact}
                          <span class="fact">{fact}</span>
                        {/each}
                      </div>
                    {/each}
                  </div>
                {/if}
                {#if actionResults(action).length > 0}
                  <div class="params">
                    <div class="params-title">Result</div>
                    {#each actionResults(action) as [resultName, result] (resultName)}
                      <div class="param-row">
                        <span class="mono param-name">{resultName}</span>
                        <span>{result.label}</span>
                        <span class="mono muted">{result.type}</span>
                      </div>
                    {/each}
                  </div>
                {/if}
              </div>
            {/each}
          </div>
        </div>
      {:else}
        <div class="panel placeholder">
          <div class="empty-icon">◎</div>
          <h2>Nothing to describe</h2>
          <p>Select a device after the daemon reports one.</p>
        </div>
      {/if}
    {/if}

    <footer class="footer">
      <span>OBSBot4Windows desktop shell</span>
      <span>{lastEventAt ? `Last event ${lastEventAt}` : "Read-only protocol 2 bridge"}</span>
    </footer>
  </section>
</main>
