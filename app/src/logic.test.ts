import { describe, expect, it } from "vitest";
import description from "../../descriptions/tiny2lite.json";
import {
  ACTION_HELP,
  ACTION_LABELS,
  PANEL_DEFS,
  SETTING_HELP,
  SETTING_LABELS,
  VALUE_LABELS,
  settingLabel,
  valueLabel,
} from "./labels";
import {
  actionTitle,
  buildActionParams,
  cameraAppNames,
  conditionSummary,
  displayValue,
  draftFromSetting,
  formatLiteral,
  gateAction,
  gateSetting,
  idlePreviewStatus,
  initialParamDrafts,
  listEntries,
  missingRequirements,
  panelsForDevice,
  parseDraft,
  previewAgeText,
  previewFirstFrameText,
  previewFormatText,
  previewFpsText,
  previewSnapshotGate,
  previewStartGate,
  previewStateLabel,
  previewStatusText,
  previewStopGate,
  requirementText,
  sameValue,
  sleepSummary,
  valueAt,
  warningSummary,
} from "./logic";
import type { Action, Device, PreviewStatus, Setting, State } from "./types";

const tinySettings = description.settings as unknown as Record<string, Setting>;
const tinyActions = description.actions as unknown as Record<string, Action>;

function device(overrides: Partial<Device> = {}): Device {
  return {
    id: "tiny-1",
    name: "OBSBOT Tiny 2 Lite",
    model: "tiny2lite",
    support: "tested",
    serial: "1234",
    firmware: "6.2.8.1",
    video_node: "\\\\?\\usb#vid_3564",
    available: true,
    usb: {
      vendor: "3564",
      product: "fef9",
      product_name: "OBSBOT Tiny 2 Lite StreamCamera",
      bcd_device: "5.10",
      path: "5-3",
      serial_present: true,
      interfaces: ["video", "audio"],
      extension_units: [{ unit: 2, guid: "9a1e7291-6843-4683-6d92-39bc7906ee49", controls: 2 }],
    },
    settings: tinySettings,
    actions: tinyActions,
    limits: description.limits as Record<string, number>,
    ...overrides,
  };
}

function state(overrides: Partial<State> = {}): State {
  return {
    available: true,
    pending: {},
    unread: [],
    asleep: false,
    focus: { mode: "auto", region: "global", position: 0 },
    exposure: { mode: "auto", region: "global", compensation: 0, time: 1000, gain: 1 },
    image: { white_balance: { auto: true, temperature: 5000 }, brightness: 50 },
    tracking: { mode: "normal" },
    gimbal: { pan: 10, tilt: -5 },
    zoom: { factor: 1, field_of_view: "wide" },
    ...overrides,
  };
}

const connected = { connected: true, busy: false };

describe("description panels", () => {
  it("assigns every tiny 2 lite setting and action exactly once", () => {
    const panels = panelsForDevice(device());
    const settings = panels.flatMap((panel) => panel.settings);
    const actions = panels.flatMap((panel) => panel.actions);
    expect(new Set(settings).size).toBe(settings.length);
    expect(new Set(actions).size).toBe(actions.length);
    expect(settings.sort()).toEqual(Object.keys(tinySettings).sort());
    expect(actions.sort()).toEqual(Object.keys(tinyActions).sort());
    expect(panels[0].id).toBe("overview");
    expect(panels.every((panel) => panel.label.length > 0)).toBe(true);
    for (const panel of panels) {
      for (const quick of panel.quickSettings) {
        expect(tinySettings[quick.path]).toBeDefined();
      }
      for (const quick of panel.quickActions) {
        expect(tinyActions[quick]).toBeDefined();
      }
    }
  });

  it("places unknown settings and actions in an extra panel instead of dropping them", () => {
    const extraSetting: Setting = {
      type: "number",
      label: "Beacon interval",
      readonly: false,
      min: 1,
      max: 10,
    };
    const extraAction: Action = {
      label: "Flash beacon",
      params: {},
    };
    const custom = device({
      settings: { asleep: tinySettings.asleep, "beacon.interval": extraSetting },
      actions: { "beacon.flash": extraAction },
    });
    const panels = panelsForDevice(custom);
    const extra = panels.find((panel) => panel.id === "extra-beacon");
    expect(extra).toBeDefined();
    expect(extra?.label).toBe("Beacon");
    expect(extra?.settings).toEqual(["beacon.interval"]);
    expect(extra?.actions).toEqual(["beacon.flash"]);
    expect(panels.find((panel) => panel.id === "overview")?.settings).toEqual(["asleep"]);
    expect(panels.find((panel) => panel.id === "image")).toBeUndefined();
  });

  it("keeps quick entries only when the device describes them", () => {
    const minimal = device({
      settings: { "image.brightness": tinySettings["image.brightness"] },
      actions: { wake: tinyActions.wake },
    });
    const panels = panelsForDevice(minimal);
    const overview = panels.find((panel) => panel.id === "overview");
    expect(overview?.quickSettings.map((item) => item.path)).toEqual(["image.brightness"]);
    expect(overview?.quickActions).toEqual(["wake"]);
    expect(overview?.settings).toEqual([]);
  });
});

describe("display metadata", () => {
  it("labels and explains every tiny 2 lite setting and action", () => {
    for (const path of Object.keys(tinySettings)) {
      expect(SETTING_LABELS[path], path).toBeTruthy();
      expect(SETTING_HELP[path], path).toBeTruthy();
      expect(settingLabel(path, tinySettings[path].label)).not.toBe("");
      expect(settingLabel(path, tinySettings[path].label)).not.toBe(path);
    }
    for (const name of Object.keys(tinyActions)) {
      expect(ACTION_LABELS[name], name).toBeTruthy();
      expect(ACTION_HELP[name], name).toBeTruthy();
      expect(actionTitle(name, tinyActions[name])).not.toBe("");
    }
  });

  it("labels every enum value the description can show or accept", () => {
    const values = new Set<string>();
    const collect = (setting: Setting) => {
      if (setting.type === "enum") {
        for (const value of setting.values ?? []) {
          values.add(value);
        }
        for (const value of setting.writable ?? []) {
          values.add(value);
        }
      }
      for (const item of Object.values(setting.item ?? {})) {
        collect(item);
      }
    };
    for (const setting of Object.values(tinySettings)) {
      collect(setting);
    }
    for (const action of Object.values(tinyActions)) {
      for (const param of Object.values(action.params)) {
        collect(param);
      }
    }
    expect(values.size).toBeGreaterThan(20);
    for (const value of values) {
      expect(VALUE_LABELS[value], value).toBeTruthy();
      expect(valueLabel(value)).not.toBe(value);
    }
    expect(valueLabel("raw:ab12")).toBe("Raw ab12");
    expect(valueLabel("some_unknown_value")).toBe("Some Unknown Value");
  });

  it("describes every panel and action name in the sidebar plan", () => {
    expect(PANEL_DEFS[0].id).toBe("overview");
    expect(new Set(PANEL_DEFS.map((panel) => panel.id)).size).toBe(PANEL_DEFS.length);
  });
});

describe("value access and comparisons", () => {
  it("reads nested paths and missing paths safely", () => {
    const current = state();
    expect(valueAt(current, "image.white_balance.auto")).toBe(true);
    expect(valueAt(current, "gimbal.pan")).toBe(10);
    expect(valueAt(current, "missing.path")).toBeUndefined();
    expect(valueAt(null, "asleep")).toBeUndefined();
    expect(valueAt(current, "asleep")).toBe(false);
  });

  it("compares primitives, numbers, arrays and objects", () => {
    expect(sameValue(1, 1)).toBe(true);
    expect(sameValue(1, 1.0000000001)).toBe(true);
    expect(sameValue(1, 2)).toBe(false);
    expect(sameValue(false, false)).toBe(true);
    expect(sameValue([1, 2], [1, 2])).toBe(true);
    expect(sameValue([1, 2], [2, 1])).toBe(false);
    expect(sameValue({ a: 1, b: 2 }, { b: 2, a: 1 })).toBe(true);
    expect(sameValue({ a: 1 }, { a: 2 })).toBe(false);
    expect(sameValue(null, undefined)).toBe(false);
  });

  it("finds unmet requirements and formats them", () => {
    const requirements = [
      { path: "exposure.mode", equals: "manual" },
      { path: "image.white_balance.auto", equals: false },
    ];
    expect(missingRequirements(requirements, state())).toEqual(requirements);
    expect(missingRequirements(requirements, state({ exposure: { mode: "manual" }, image: { white_balance: { auto: false } } }))).toEqual([]);
    expect(missingRequirements(undefined, state())).toEqual([]);
    expect(requirementText(requirements[0])).toBe("exposure.mode = Manual");
    expect(requirementText({ path: "asleep", equals: true })).toBe("asleep = on");
    expect(formatLiteral(null)).toBe("not set");
    expect(formatLiteral(false)).toBe("off");
    expect(formatLiteral("50hz")).toBe("50 Hz");
    expect(formatLiteral(3)).toBe("3");
  });

  it("summarizes warnings, conditions and sleep behavior", () => {
    expect(warningSummary(["destructive", "restart"])).toEqual([
      "Destructive — erases data",
      "Restarts the camera",
    ]);
    expect(warningSummary(["future_warning"])).toEqual(["future_warning"]);
    expect(conditionSummary([{ path: "asleep", equals: false }])).toEqual(["asleep = off"]);
    expect(sleepSummary("accepted")).toBe("Accepted while asleep");
    expect(sleepSummary("ignored")).toBe("Ignored while asleep");
    expect(sleepSummary("unknown")).toBe("Disabled while asleep");
    expect(sleepSummary(undefined)).toBe("");
  });
});

describe("gating settings", () => {
  const current = state();
  const sleepSetting = tinySettings["usb.name"];
  const ignoredAsleep = tinySettings["zoom.field_of_view"];
  const acceptedAsleep = tinySettings["audio.volume"];
  const conditional = tinySettings["exposure.time"];
  const readOnly = tinySettings["presets"];
  const clearOnly = tinySettings["power_on.settings.image.white_balance.auto"];

  it("blocks on connection, support, availability, lease, state and busy", () => {
    expect(gateSetting("usb.name", tinySettings["usb.name"], device(), current, { connected: false, busy: false }).reason).toBe(
      "Daemon is not connected",
    );
    expect(gateSetting("usb.name", tinySettings["usb.name"], device({ support: "unsupported" }), current, connected).reason).toBe(
      "Device is not supported",
    );
    expect(gateSetting("usb.name", tinySettings["usb.name"], device({ available: false }), current, connected).reason).toBe(
      "Camera is unavailable",
    );
    expect(
      gateSetting("usb.name", tinySettings["usb.name"], device({ leased_by: "obsbot4windows" }), current, connected).reason,
    ).toBe("Camera is leased by obsbot4windows");
    expect(gateSetting("usb.name", tinySettings["usb.name"], device(), null, connected).reason).toBe(
      "State is not available yet",
    );
    expect(
      gateSetting("usb.name", tinySettings["usb.name"], device(), current, { connected: true, busy: true }).reason,
    ).toBe("Another command is running");
    expect(
      gateSetting("usb.name", tinySettings["usb.name"], device(), { ...current, available: false }, connected).reason,
    ).toBe("Camera state is unavailable");
    expect(gateSetting("usb.name", tinySettings["usb.name"], device(), current, connected).allowed).toBe(true);
    expect(gateSetting("usb.name", tinySettings["usb.name"], device(), current, connected).requires).toEqual([]);
  });

  it("handles asleep behavior, read-only leaves and null clearing", () => {
    const asleepState = state({ asleep: true });
    const ignored = gateSetting("zoom.field_of_view", ignoredAsleep, device(), asleepState, connected);
    expect(ignored.allowed).toBe(false);
    expect(ignored.reason).toBe("Ignored while the camera is asleep");
    const unknown = gateSetting("led.blink", sleepSetting, device(), asleepState, connected);
    expect(unknown.allowed).toBe(false);
    expect(unknown.reason).toBe("Camera is asleep; wake it first");
    expect(gateSetting("audio.volume", acceptedAsleep, device(), asleepState, connected).allowed).toBe(true);
    expect(gateSetting("presets", readOnly, device(), current, connected).allowed).toBe(false);
    expect(gateSetting("presets", readOnly, device(), current, connected).reason).toBe("Read-only");
    expect(gateSetting("power_on.settings.image.white_balance.auto", clearOnly, device(), current, connected).allowed).toBe(true);
  });

  it("gates a writable leaf on its requirements", () => {
    const blocked = gateSetting("exposure.time", conditional, device(), current, connected);
    expect(blocked.allowed).toBe(false);
    expect(blocked.reason).toBe("Requires exposure.mode = Manual");
    expect(blocked.requires).toEqual(["exposure.mode = Manual"]);
    const allowed = gateSetting(
      "exposure.time",
      conditional,
      device(),
      state({ exposure: { mode: "manual" } }),
      connected,
    );
    expect(allowed.allowed).toBe(true);
  });
});

describe("gating actions", () => {
  const current = state();

  it("handles asleep, availability and busy state", () => {
    const ignored = gateAction(tinyActions["view.save"], device(), state({ asleep: true }), connected);
    expect(ignored.allowed).toBe(false);
    expect(ignored.reason).toBe("Ignored while the camera is asleep");
    expect(gateAction(tinyActions.wake, device(), state({ asleep: true }), connected).allowed).toBe(true);
    expect(gateAction(tinyActions.wake, device({ support: "unsupported" }), current, connected).allowed).toBe(false);
    expect(gateAction(tinyActions.wake, device({ available: false }), current, connected).reason).toBe("Camera is unavailable");
    expect(gateAction(tinyActions.wake, device(), current, { connected: true, busy: true }).reason).toBe(
      "Another command is running",
    );
    expect(gateAction(tinyActions.wake, device(), null, connected).reason).toBe("State is not available yet");
    expect(gateAction(tinyActions.wake, device(), current, connected).requires).toEqual([]);
  });

  it("gates every tiny 2 lite action without throwing and explains every refusal", () => {
    for (const [name, action] of Object.entries(tinyActions)) {
      const gate = gateAction(action, device(), current, connected);
      if (!gate.allowed) {
        expect(gate.reason, name).toBeTruthy();
      }
    }
    for (const [path, setting] of Object.entries(tinySettings)) {
      const gate = gateSetting(path, setting, device(), current, connected);
      if (!gate.allowed) {
        expect(gate.reason, path).toBeTruthy();
      }
    }
  });
});

describe("draft values and parsing", () => {
  const current = state();

  it("builds drafts from current values, defaults and optionality", () => {
    expect(draftFromSetting(tinySettings["image.brightness"], 64)).toBe("64");
    expect(draftFromSetting(tinySettings["image.brightness"], undefined)).toBe("50");
    expect(draftFromSetting(tinySettings["image.brightness"], undefined, { optional: true })).toBe("");
    expect(draftFromSetting(tinySettings["audio.enabled"], true)).toBe(true);
    expect(draftFromSetting(tinySettings["usb.name"], "Camera")).toBe("Camera");
    expect(draftFromSetting(tinySettings["power_on.settings.focus.mode"], null)).toBe("");
    expect(draftFromSetting(tinySettings["power_on.settings.focus.mode"], "manual", { optional: true })).toBe("");
    expect(draftFromSetting(tinyActions["gimbal.turn"].params.keep, undefined, { optional: true, name: "keep" })).toBe(true);
    expect(draftFromSetting(tinyActions["gimbal.turn"].params.pan_speed, undefined, { optional: true })).toBe("");
    expect(draftFromSetting(tinySettings["hand.area.pan"], { min: -10, max: 10 })).toEqual({ min: "-10", max: "10" });
    expect(draftFromSetting(tinySettings["hand.area.pan"], undefined, { optional: true })).toEqual({ min: "", max: "" });
    expect(draftFromSetting(tinyActions["view.save"].params.pose, undefined, { optional: true, state: current })).toEqual({
      pan: "",
      tilt: "",
      zoom: "",
    });
    expect(draftFromSetting(tinyActions["power_on.set_pose"].params.pose, undefined, { optional: false, state: current })).toEqual({
      pan: "10",
      tilt: "-5",
      zoom: "1",
    });
    expect(draftFromSetting(tinyActions["power_on.set_pose"].params.pose, undefined)).toEqual({
      pan: "-150",
      tilt: "-70",
      zoom: "1",
    });
  });

  it("initializes action parameters from the description", () => {
    const gimbalMove = initialParamDrafts(tinyActions["gimbal.move"], current);
    expect(gimbalMove).toEqual({ pan: "", speed: "", tilt: "", time: "" });
    const turn = initialParamDrafts(tinyActions["gimbal.turn"], current);
    expect(turn).toEqual({ keep: true, pan_speed: "", tilt_speed: "" });
    const save = initialParamDrafts(tinyActions["preset.save"], current);
    expect(save).toEqual({ mode: "", name: "", pose: { pan: "", tilt: "", zoom: "" }, slot: "0" });
    const pose = initialParamDrafts(tinyActions["power_on.set_pose"], current);
    expect(pose).toEqual({ pose: { pan: "10", tilt: "-5", zoom: "1" } });
  });

  it("parses and validates numbers", () => {
    const brightness = tinySettings["image.brightness"];
    expect(parseDraft(brightness, "64")).toEqual({ ok: true, value: 64 });
    expect(parseDraft(brightness, "0")).toEqual({ ok: true, value: 0 });
    expect(parseDraft(brightness, "100")).toEqual({ ok: true, value: 100 });
    expect(parseDraft(brightness, "")).toEqual({ ok: false, error: "Enter a number" });
    expect(parseDraft(brightness, "abc")).toEqual({ ok: false, error: "Enter a valid number" });
    expect(parseDraft(brightness, "101")).toMatchObject({ ok: false });
    expect(parseDraft(brightness, "1.5")).toMatchObject({ ok: false });
    expect(parseDraft(brightness, "", true)).toEqual({ ok: true, value: undefined, omit: true });
    const zoom = tinySettings["zoom.factor"];
    expect(parseDraft(zoom, "2.5")).toEqual({ ok: true, value: 2.5 });
    expect(parseDraft(zoom, "5")).toMatchObject({ ok: false });
    expect(parseDraft(zoom, "0.5")).toMatchObject({ ok: false });
  });

  it("parses enums, booleans, strings and lists by their description bounds", () => {
    const focusMode = tinySettings["power_on.settings.focus.mode"];
    expect(parseDraft(focusMode, "continuous")).toEqual({ ok: true, value: "continuous" });
    expect(parseDraft(focusMode, "manual")).toMatchObject({ ok: false });
    expect(parseDraft(focusMode, "", true)).toEqual({ ok: true, value: undefined, omit: true });
    const trackingMode = tinySettings["tracking.mode"];
    expect(parseDraft(trackingMode, "static")).toEqual({ ok: true, value: "static" });
    expect(parseDraft(trackingMode, "flying")).toMatchObject({ ok: false });
    expect(parseDraft(tinyActions["preset.save"].params.mode, "", true)).toEqual({
      ok: true,
      value: undefined,
      omit: true,
    });
    const auto = tinySettings["image.white_balance.auto"];
    expect(parseDraft(auto, true)).toEqual({ ok: true, value: true });
    expect(parseDraft(auto, false)).toEqual({ ok: true, value: false });
    expect(parseDraft(auto, "on")).toMatchObject({ ok: false });
    const name = tinySettings["usb.name"];
    expect(parseDraft(name, "Camera Renamed")).toEqual({ ok: true, value: "Camera Renamed" });
    expect(parseDraft(name, "x".repeat(31))).toEqual({ ok: true, value: "x".repeat(31) });
    expect(parseDraft(name, "x".repeat(32))).toMatchObject({ ok: false });
    expect(parseDraft(name, "café")).toMatchObject({ ok: false });
    expect(parseDraft(tinyActions["preset.save"].params.name, "", true)).toEqual({
      ok: true,
      value: undefined,
      omit: true,
    });
    expect(parseDraft(tinySettings.presets, "anything")).toMatchObject({ ok: false });
  });

  it("parses composite ranges and poses", () => {
    const range = tinySettings["hand.area.pan"];
    expect(parseDraft(range, { min: "-30", max: "45" })).toEqual({ ok: true, value: { min: -30, max: 45 } });
    expect(parseDraft(range, { min: "10", max: "5" })).toEqual({ ok: false, error: "Minimum must not exceed maximum" });
    expect(parseDraft(range, { min: "-200", max: "0" })).toMatchObject({ ok: false });
    expect(parseDraft(range, { min: "", max: "0" })).toEqual({ ok: false, error: "Enter Minimum" });
    expect(parseDraft(range, { min: "", max: "" }, true)).toEqual({ ok: true, value: undefined, omit: true });
    const pose = tinyActions["power_on.set_pose"].params.pose;
    expect(parseDraft(pose, { pan: "10", tilt: "-5", zoom: "2.5" })).toEqual({
      ok: true,
      value: { pan: 10, tilt: -5, zoom: 2.5 },
    });
    expect(parseDraft(pose, { pan: "10", tilt: "-5", zoom: "5" })).toMatchObject({ ok: false });
    expect(parseDraft(pose, { pan: "10", tilt: "", zoom: "1" })).toEqual({ ok: false, error: "Enter Tilt" });
    expect(parseDraft(pose, { pan: "", tilt: "", zoom: "" }, true)).toEqual({ ok: true, value: undefined, omit: true });
  });
});

describe("building action parameters", () => {
  const current = state();

  it("omits optional blanks and validates required parameters", () => {
    const move = tinyActions["gimbal.move"];
    expect(buildActionParams("gimbal.move", move, initialParamDrafts(move, current))).toEqual({
      ok: false,
      error: "Enter pan or tilt (or both)",
    });
    expect(
      buildActionParams("gimbal.move", move, { pan: "15", speed: "", tilt: "", time: "" }),
    ).toEqual({ ok: true, params: { pan: 15 } });
    expect(buildActionParams("gimbal.move", move, { pan: "", speed: "50", tilt: "0", time: "2" })).toEqual({
      ok: true,
      params: { speed: 50, tilt: 0, time: 2 },
    });
    expect(buildActionParams("gimbal.move", move, { pan: "", speed: "0", tilt: "0", time: "" })).toMatchObject({
      ok: false,
      field: "speed",
    });
    const turn = tinyActions["gimbal.turn"];
    expect(buildActionParams("gimbal.turn", turn, initialParamDrafts(turn, current))).toEqual({
      ok: true,
      params: { keep: true },
    });
    expect(
      buildActionParams("gimbal.turn", turn, { keep: false, pan_speed: "30", tilt_speed: "" }),
    ).toEqual({ ok: true, params: { keep: false, pan_speed: 30 } });
    const save = tinyActions["view.save"];
    expect(buildActionParams("view.save", save, initialParamDrafts(save, current))).toEqual({
      ok: true,
      params: { name: "" },
    });
    expect(
      buildActionParams("view.save", save, { name: "Desk", pose: { pan: "", tilt: "", zoom: "" } }),
    ).toEqual({ ok: true, params: { name: "Desk" } });
    expect(
      buildActionParams("view.save", save, { name: "Desk", pose: { pan: "5", tilt: "", zoom: "" } }),
    ).toEqual({ ok: false, field: "pose", error: "Pose: Enter Tilt" });
    expect(
      buildActionParams("view.save", save, { name: "Desk", pose: { pan: "5", tilt: "2", zoom: "1.5" } }),
    ).toEqual({ ok: true, params: { name: "Desk", pose: { pan: 5, tilt: 2, zoom: 1.5 } } });
    const preset = tinyActions["preset.save"];
    expect(
      buildActionParams("preset.save", preset, { slot: "1", mode: "", name: "Home", pose: { pan: "", tilt: "", zoom: "" } }),
    ).toEqual({ ok: true, params: { slot: 1, name: "Home" } });
    expect(buildActionParams("preset.save", preset, { slot: "9", mode: "", name: "", pose: { pan: "", tilt: "", zoom: "" } })).toMatchObject(
      { ok: false, field: "slot" },
    );
  });

  it("requires confirmation for destructive actions and sets confirm true", () => {
    const reset = tinyActions.factory_reset;
    expect(buildActionParams("factory_reset", reset, {}, false)).toEqual({
      ok: false,
      field: "confirm",
      error: "Confirmation is required for this destructive action",
    });
    expect(buildActionParams("factory_reset", reset, {}, true)).toEqual({
      ok: true,
      params: { confirm: true },
    });
    const save = tinyActions["view.save"];
    expect(buildActionParams("view.save", save, { name: "Desk", pose: { pan: "", tilt: "", zoom: "" } }, false)).toEqual({
      ok: true,
      params: { name: "Desk" },
    });
  });
});

describe("display values and lists", () => {
  it("formats primitives, units, composites and missing values", () => {
    expect(displayValue(tinySettings["image.white_balance.auto"], true)).toBe("On");
    expect(displayValue(tinySettings["image.white_balance.auto"], false)).toBe("Off");
    expect(displayValue(tinySettings["image.brightness"], 64)).toBe("64");
    expect(displayValue(tinySettings["zoom.factor"], 2.5)).toBe("2.5 x");
    expect(displayValue(tinySettings["exposure.anti_flicker"], "50hz")).toBe("50 Hz");
    expect(displayValue(tinySettings["hand.area.pan"], { min: -10, max: 10 })).toBe("Minimum -10 deg · Maximum 10 deg");
    expect(displayValue(tinyActions["view.save"].params.pose, { pan: 10, tilt: -5, zoom: 2.5 })).toBe(
      "Pan 10 deg · Tilt -5 deg · Zoom 2.5 x",
    );
    expect(displayValue(tinySettings["image.brightness"], null)).toBe("not set");
    expect(displayValue(tinySettings["image.brightness"], undefined)).toBe("not read yet");
    expect(displayValue(tinySettings["usb.name"], "My Camera")).toBe("My Camera");
  });

  it("formats presets, views and streaming applications", () => {
    const presets: Setting = {
      type: "list",
      label: "Presets",
      readonly: true,
      item: {
        slot: { type: "number", label: "Slot", readonly: true },
        name: { type: "string", label: "Name", readonly: true },
        pose: tinyActions["view.save"].params.pose,
      },
    };
    expect(
      displayValue(presets, [{ slot: 0, name: "Home", pose: { pan: 0, tilt: 0, zoom: 1 } }], "presets"),
    ).toBe("Home — slot 0 (pan 0 deg, tilt 0 deg, zoom 1 x)");
    expect(listEntries(presets, [{ slot: 1, name: "", pose: { pan: 5, tilt: 0, zoom: 2 } }], "presets")).toEqual([
      { title: "(unnamed)", detail: "slot 1 (pan 5 deg, tilt 0 deg, zoom 2 x)" },
    ]);
    const views: Setting = { ...presets, label: "Views", item: { ...presets.item, id: { type: "number", label: "Id", readonly: true } } };
    expect(listEntries(views, [{ id: 0, name: "Wide", pose: { pan: 0, tilt: 0, zoom: 1 } }], "views")).toEqual([
      { title: "Wide", detail: "view 0 (pan 0 deg, tilt 0 deg, zoom 1 x)" },
    ]);
    const apps: Setting = {
      type: "list",
      label: "Apps",
      readonly: true,
      item: { name: { type: "string", label: "Name", readonly: true } },
    };
    expect(displayValue(apps, [{ name: "obs64.exe" }, { name: "Teams.exe" }], "on_air.apps")).toBe(
      "obs64.exe — streaming; Teams.exe — streaming",
    );
    expect(displayValue(apps, [], "on_air.apps")).toBe("none");
    const generic: Setting = {
      type: "list",
      label: "Items",
      readonly: true,
      item: { name: { type: "string", label: "Name", readonly: true }, count: { type: "number", label: "Count", readonly: true } },
    };
    expect(listEntries(generic, [{ name: "One", count: 3 }])).toEqual([{ title: "One", detail: "Count: 3" }]);
    expect(listEntries(generic, [{ count: 3 }])).toEqual([{ title: "Item", detail: "Count: 3" }]);
  });

  it("gates preview start, stop and snapshot without claiming live too early", () => {
    const idle = idlePreviewStatus();
    expect(previewStateLabel(idle.state)).toBe("Stopped");
    expect(previewStatusText(idle)).toBe("Stopped");
    expect(previewStartGate(idle, true).allowed).toBe(true);
    expect(previewStartGate(idle, false).allowed).toBe(false);
    expect(previewStopGate(idle).allowed).toBe(false);
    expect(previewSnapshotGate(idle).allowed).toBe(false);
    expect(previewSnapshotGate(idle).reason).toBe("Preview is not running");
    const starting: PreviewStatus = { ...idle, state: "starting", source_opened: true, format: { width: 640, height: 480, frame_rate_num: 30, frame_rate_den: 1, media_type: "YUY2", fps: 30 } };
    expect(previewStatusText(starting)).toContain("waiting for the first frame");
    expect(previewStartGate(starting, true).allowed).toBe(false);
    expect(previewStopGate(starting).allowed).toBe(true);
    const running: PreviewStatus = { ...starting, state: "running", frames: 12, measured_fps: 29.8, first_frame_ms: 84, can_snapshot: true, snapshot_reason: null, last_frame_age_ms: 12 };
    expect(previewStatusText(running)).toBe("Live");
    expect(previewSnapshotGate(running).allowed).toBe(true);
    expect(previewFpsText(running)).toBe("29.8 fps");
    expect(previewAgeText(12)).toBe("12 ms");
    expect(previewAgeText(null)).toBe("—");
    expect(previewFirstFrameText(running)).toBe("84 ms");
    expect(previewFormatText(running.format)).toBe("640×480 · 30 fps · YUY2");
    const stalled: PreviewStatus = { ...running, stalled: true, last_frame_age_ms: 1700 };
    expect(previewStatusText(stalled)).toContain("Stalled");
    expect(previewAgeText(1700)).toBe("1.7 s");
    const conflict: PreviewStatus = { ...idle, state: "conflict", conflict_apps: ["obs64.exe", "chrome.exe"] };
    expect(previewStateLabel(conflict.state)).toBe("Camera in use");
    expect(previewStartGate(conflict, true).allowed).toBe(true);
    expect(previewStatusText({ ...idle, state: "asleep" })).toBe("Camera asleep");
    expect(previewStatusText({ ...idle, state: "error" })).toBe("Error");
  });

  it("extracts camera application names for conflict confirmation", () => {
    expect(cameraAppNames([{ name: "obs64.exe" }, { name: "chrome.exe" }, { name: "obs64.exe" }, "Teams.exe", null, 5])).toEqual([
      "obs64.exe",
      "chrome.exe",
      "Teams.exe",
    ]);
    expect(cameraAppNames("obs64.exe")).toEqual([]);
    expect(cameraAppNames([])).toEqual([]);
  });
});
