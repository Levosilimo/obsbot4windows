import {
  ACTION_LABELS,
  PANEL_DEFS,
  SETTING_ORDER,
  actionLabel,
  groupLabel,
  settingLabel,
  unitLabel,
  valueLabel,
  type PanelDef,
} from "./labels";
import type {
  Action,
  Bound,
  Device,
  PreviewFormat,
  PreviewState,
  PreviewStatus,
  Requirement,
  Setting,
  State,
  UnitSpec,
} from "./types";

export type DraftValue = string | boolean | Record<string, string>;
export type ParseResult =
  | { ok: true; value: unknown; omit?: boolean }
  | { ok: false; error: string };

export interface Gate {
  allowed: boolean;
  reason?: string;
  requires: string[];
}

export interface GateContext {
  connected: boolean;
  busy: boolean;
}

export interface ConfirmRequest {
  title: string;
  message: string;
  details?: string[];
  confirmLabel: string;
  danger?: boolean;
}

export interface PromptOption {
  label: string;
  value: string | null;
  primary?: boolean;
  danger?: boolean;
}

export interface PromptRequest {
  title: string;
  message: string;
  details?: string[];
  options: PromptOption[];
}

export interface PanelView extends PanelDef {
  settings: string[];
  actions: string[];
  quickSettings: Array<{ path: string; label: string }>;
  quickActions: string[];
}

const SETTING_ORDER_INDEX = new Map(SETTING_ORDER.map((path, index) => [path, index]));
const ACTION_ORDER_INDEX = new Map(Object.keys(ACTION_LABELS).map((name, index) => [name, index]));
const COMPOSITE_COMPONENTS: Record<string, string[]> = {
  range: ["min", "max"],
  pose: ["pan", "tilt", "zoom"],
  point: ["x", "y"],
  box: ["left", "top", "right", "bottom"],
};
const COMPONENT_LABELS: Record<string, string> = {
  min: "Minimum",
  max: "Maximum",
  pan: "Pan",
  tilt: "Tilt",
  zoom: "Zoom",
  x: "X",
  y: "Y",
  left: "Left",
  top: "Top",
  right: "Right",
  bottom: "Bottom",
};

export function componentsOf(setting: Setting): string[] {
  return COMPOSITE_COMPONENTS[setting.type] ?? [];
}

export function isComposite(setting: Setting): boolean {
  return componentsOf(setting).length > 0;
}

export function componentLabel(component: string): string {
  return COMPONENT_LABELS[component] ?? component;
}

export function boundFor(
  setting: Setting,
  field: "min" | "max" | "step" | "precision",
  component?: string,
): number | undefined {
  const bound: Bound | undefined = setting[field];
  if (bound === undefined) {
    return undefined;
  }
  if (typeof bound === "number") {
    return Number.isFinite(bound) ? bound : undefined;
  }
  if (component === undefined) {
    return undefined;
  }
  const value = bound[component];
  return typeof value === "number" && Number.isFinite(value) ? value : undefined;
}

export function unitFor(setting: Setting, component?: string): string {
  const unit: UnitSpec | undefined = setting.unit;
  if (unit === undefined) {
    return "";
  }
  if (typeof unit === "string") {
    return unitLabel(unit);
  }
  if (component !== undefined && typeof unit[component] === "string") {
    return unitLabel(unit[component]);
  }
  return "";
}

export function writableValues(setting: Setting): string[] {
  const writable = setting.writable ?? [];
  if (setting.type === "bool") {
    if (writable.length === 0) {
      return ["true", "false"];
    }
    return writable;
  }
  if (writable.length > 0) {
    return writable;
  }
  return setting.values ?? [];
}

export function settingIsSettable(setting: Setting): boolean {
  return !setting.readonly || setting.writable_null === true;
}

export function settingHasValueEditor(setting: Setting): boolean {
  return !setting.readonly && setting.type !== "list";
}

export function valueAt(state: State | null | undefined, path: string): unknown {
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

export function sameValue(left: unknown, right: unknown): boolean {
  if (Object.is(left, right)) {
    return true;
  }
  if (typeof left === "number" && typeof right === "number") {
    return Math.abs(left - right) < 1e-9;
  }
  if (Array.isArray(left) && Array.isArray(right)) {
    return left.length === right.length && left.every((item, index) => sameValue(item, right[index]));
  }
  if (left && right && typeof left === "object" && typeof right === "object") {
    const leftRecord = left as Record<string, unknown>;
    const rightRecord = right as Record<string, unknown>;
    const leftKeys = Object.keys(leftRecord).sort();
    const rightKeys = Object.keys(rightRecord).sort();
    return (
      leftKeys.length === rightKeys.length &&
      leftKeys.every((key, index) => key === rightKeys[index] && sameValue(leftRecord[key], rightRecord[key]))
    );
  }
  return false;
}

export function formatLiteral(value: unknown): string {
  if (value === null || value === undefined) {
    return "not set";
  }
  if (typeof value === "boolean") {
    return value ? "on" : "off";
  }
  if (typeof value === "string") {
    return valueLabel(value);
  }
  if (typeof value === "number") {
    return String(value);
  }
  return JSON.stringify(value);
}

export function missingRequirements(requirements: Requirement[] | undefined, state: State | null): Requirement[] {
  if (!requirements?.length) {
    return [];
  }
  return requirements.filter((requirement) => !sameValue(valueAt(state, requirement.path), requirement.equals));
}

export function requirementText(requirement: Requirement): string {
  return `${requirement.path} = ${formatLiteral(requirement.equals)}`;
}

function unavailableReason(
  device: Device,
  state: State | null | undefined,
  context: GateContext,
): string | null {
  if (!context.connected) {
    return "Daemon is not connected";
  }
  if (device.support === "unsupported") {
    return "Device is not supported";
  }
  if (device.leased_by) {
    return `Camera is leased by ${device.leased_by}`;
  }
  if (!device.available) {
    return "Camera is unavailable";
  }
  if (!state) {
    return "State is not available yet";
  }
  if (state.available === false) {
    return "Camera state is unavailable";
  }
  if (context.busy) {
    return "Another command is running";
  }
  return null;
}

function asleepReason(asleepBehavior: string | undefined, state: State | null): string | null {
  if (!state || valueAt(state, "asleep") !== true) {
    return null;
  }
  if (asleepBehavior === "accepted") {
    return null;
  }
  if (asleepBehavior === "ignored") {
    return "Ignored while the camera is asleep";
  }
  return "Camera is asleep; wake it first";
}

export function gateSetting(
  path: string,
  setting: Setting,
  device: Device,
  state: State | null | undefined,
  context: GateContext,
): Gate {
  const requires = (setting.requires ?? []).map(requirementText);
  if (!setting.readonly && context.connected && device.available && state) {
    const asleep = asleepReason(setting.asleep, state);
    if (asleep) {
      return { allowed: false, reason: asleep, requires };
    }
  }
  if (!settingIsSettable(setting)) {
    return { allowed: false, reason: "Read-only", requires };
  }
  const unavailable = unavailableReason(device, state, context);
  if (unavailable) {
    return { allowed: false, reason: unavailable, requires };
  }
  const missing = missingRequirements(setting.requires, state ?? null);
  if (missing.length > 0) {
    return {
      allowed: false,
      reason: `Requires ${missing.map(requirementText).join(", ")}`,
      requires,
    };
  }
  return { allowed: true, requires };
}

export function gateAction(
  action: Action,
  device: Device,
  state: State | null | undefined,
  context: GateContext,
): Gate {
  const requires = (action.requires ?? []).map(requirementText);
  const asleep = asleepReason(action.asleep, state ?? null);
  if (asleep && context.connected && device.available) {
    return { allowed: false, reason: asleep, requires };
  }
  const unavailable = unavailableReason(device, state, context);
  if (unavailable) {
    return { allowed: false, reason: unavailable, requires };
  }
  const missing = missingRequirements(action.requires, state ?? null);
  if (missing.length > 0) {
    return {
      allowed: false,
      reason: `Requires ${missing.map(requirementText).join(", ")}`,
      requires,
    };
  }
  return { allowed: true, requires };
}

export function requiresConfirmation(warnings: string[] | undefined): boolean {
  return Boolean(warnings?.some((warning) => warning === "restart" || warning === "destructive"));
}

export function isDestructive(warnings: string[] | undefined): boolean {
  return Boolean(warnings?.some((warning) => warning === "destructive"));
}

export function isGimbalMovement(actionName: string): boolean {
  return actionName === "gimbal.move" || actionName === "gimbal.turn";
}

export function needsTrackingStep(actionName: string, state: State | null): boolean {
  return isGimbalMovement(actionName) && valueAt(state, "tracking.mode") !== "static";
}

function textOfNumber(value: unknown): string {
  if (typeof value === "number" && Number.isFinite(value)) {
    return String(value);
  }
  if (typeof value === "string") {
    return value;
  }
  return "";
}

function defaultCompositeDraft(
  setting: Setting,
  value: unknown,
  optional: boolean,
  state: State | null | undefined,
): Record<string, string> {
  const components = componentsOf(setting);
  const draft: Record<string, string> = {};
  const source =
    value && typeof value === "object" && !Array.isArray(value)
      ? (value as Record<string, unknown>)
      : {};
  const currentPose: Record<string, unknown> =
    setting.type === "pose" && state && !optional
      ? {
          pan: valueAt(state, "gimbal.pan"),
          tilt: valueAt(state, "gimbal.tilt"),
          zoom: valueAt(state, "zoom.factor"),
        }
      : {};
  for (const component of components) {
    const raw = source[component] ?? currentPose[component];
    if (typeof raw === "number" || typeof raw === "string") {
      draft[component] = textOfNumber(raw);
    } else if (!optional) {
      const minimum = boundFor(setting, "min", component);
      draft[component] = minimum === undefined ? "" : textOfNumber(minimum);
    } else {
      draft[component] = "";
    }
  }
  if (setting.type === "pose" && source.zoom === undefined && currentPose.zoom === undefined && !optional) {
    const zoomMinimum = boundFor(setting, "min", "zoom");
    if (zoomMinimum !== undefined) {
      draft.zoom = textOfNumber(zoomMinimum);
    }
  }
  return draft;
}

export function draftFromSetting(
  setting: Setting,
  value: unknown,
  options: { optional?: boolean; name?: string; state?: State | null } = {},
): DraftValue {
  const optional = options.optional ?? false;
  if (isComposite(setting)) {
    return defaultCompositeDraft(setting, value, optional, options.state);
  }
  if (setting.type === "bool") {
    if (typeof value === "boolean") {
      return value;
    }
    if (options.name === "keep") {
      return true;
    }
    return false;
  }
  if (setting.type === "enum") {
    if (optional) {
      return "";
    }
    if (typeof value === "string") {
      return value;
    }
    if (value === null) {
      return "";
    }
    return writableValues(setting)[0] ?? "";
  }
  if (setting.type === "number") {
    if (typeof value === "number" && Number.isFinite(value)) {
      return textOfNumber(value);
    }
    if (optional) {
      return "";
    }
    if (typeof setting.default === "number") {
      return textOfNumber(setting.default);
    }
    const minimum = boundFor(setting, "min");
    return minimum === undefined ? "" : textOfNumber(minimum);
  }
  if (setting.type === "string") {
    return typeof value === "string" ? value : "";
  }
  return "";
}

export function initialParamDrafts(action: Action, state: State | null): Record<string, DraftValue> {
  const drafts: Record<string, DraftValue> = {};
  for (const [name, setting] of Object.entries(action.params)) {
    drafts[name] = draftFromSetting(setting, undefined, {
      optional: setting.optional,
      name,
      state,
    });
  }
  return drafts;
}

function validateNumber(
  setting: Setting,
  text: string,
  component?: string,
): ParseResult {
  const trimmed = text.trim();
  if (trimmed === "") {
    return { ok: false, error: "Enter a number" };
  }
  const value = Number(trimmed);
  if (!Number.isFinite(value)) {
    return { ok: false, error: "Enter a valid number" };
  }
  const minimum = boundFor(setting, "min", component);
  if (minimum !== undefined && value < minimum - 1e-9) {
    return { ok: false, error: `${component ? componentLabel(component) + " " : ""}must be at least ${minimum}` };
  }
  const maximum = boundFor(setting, "max", component);
  if (maximum !== undefined && value > maximum + 1e-9) {
    return { ok: false, error: `${component ? componentLabel(component) + " " : ""}must be at most ${maximum}` };
  }
  const step = boundFor(setting, "step", component);
  if (step !== undefined && step > 0) {
    const start = minimum ?? 0;
    const steps = (value - start) / step;
    if (Math.abs(steps - Math.round(steps)) > 1e-6) {
      return { ok: false, error: `${component ? componentLabel(component) + " " : ""}must be a multiple of ${step}` };
    }
  }
  return { ok: true, value };
}

export function parseDraft(setting: Setting, draft: DraftValue | undefined, optional = false): ParseResult {
  if (isComposite(setting)) {
    if (!draft || typeof draft !== "object" || Array.isArray(draft)) {
      return { ok: false, error: "Enter the component values" };
    }
    const components = componentsOf(setting);
    const values: Record<string, string> = draft as Record<string, string>;
    if (optional && components.every((component) => (values[component] ?? "").trim() === "")) {
      return { ok: true, value: undefined, omit: true };
    }
    const result: Record<string, number> = {};
    for (const component of components) {
      const text = values[component] ?? "";
      if (text.trim() === "") {
        return { ok: false, error: `Enter ${componentLabel(component)}` };
      }
      const parsed = validateNumber(setting, text, component);
      if (!parsed.ok) {
        return parsed;
      }
      result[component] = parsed.value as number;
    }
    if (setting.type === "range" && result.min > result.max) {
      return { ok: false, error: "Minimum must not exceed maximum" };
    }
    return { ok: true, value: result };
  }
  if (setting.type === "bool") {
    if (typeof draft !== "boolean") {
      return { ok: false, error: "Choose on or off" };
    }
    const allowed = writableValues(setting);
    const text = draft ? "true" : "false";
    if (!allowed.includes(text)) {
      return { ok: false, error: `Only ${allowed.join(" or ")} is writable` };
    }
    return { ok: true, value: draft };
  }
  if (setting.type === "enum") {
    if (typeof draft !== "string" || draft === "") {
      return optional ? { ok: true, value: undefined, omit: true } : { ok: false, error: "Select a value" };
    }
    const allowed = writableValues(setting);
    if (!allowed.includes(draft)) {
      return { ok: false, error: `Value must be one of ${allowed.join(", ")}` };
    }
    return { ok: true, value: draft };
  }
  if (setting.type === "number") {
    if (typeof draft !== "string") {
      return { ok: false, error: "Enter a number" };
    }
    if (draft.trim() === "") {
      return optional ? { ok: true, value: undefined, omit: true } : { ok: false, error: "Enter a number" };
    }
    return validateNumber(setting, draft);
  }
  if (setting.type === "string") {
    if (typeof draft !== "string") {
      return { ok: false, error: "Enter text" };
    }
    if (optional && draft === "") {
      return { ok: true, value: undefined, omit: true };
    }
    const length = Array.from(draft).length;
    if (setting.max_len !== undefined && length > setting.max_len) {
      return { ok: false, error: `At most ${setting.max_len} characters` };
    }
    if (setting.ascii && Array.from(draft).some((character) => character.codePointAt(0)! < 0x20 || character.codePointAt(0)! > 0x7e)) {
      return { ok: false, error: "Only printable ASCII characters are allowed" };
    }
    return { ok: true, value: draft };
  }
  if (setting.type === "list") {
    return { ok: false, error: "This list is read-only" };
  }
  return { ok: false, error: `Unsupported setting type ${setting.type}` };
}

export interface ActionBuildOk {
  ok: true;
  params: Record<string, unknown>;
}

export interface ActionBuildError {
  ok: false;
  field?: string;
  error: string;
}

export function buildActionParams(
  actionName: string,
  action: Action,
  drafts: Record<string, DraftValue>,
  confirmed = false,
): ActionBuildOk | ActionBuildError {
  const params: Record<string, unknown> = {};
  for (const [name, setting] of Object.entries(action.params)) {
    if (name === "confirm" && isDestructive(action.warning)) {
      continue;
    }
    const draft = name in drafts ? drafts[name] : draftFromSetting(setting, undefined, { optional: setting.optional, name });
    const parsed = parseDraft(setting, draft, setting.optional);
    if (!parsed.ok) {
      return { ok: false, field: name, error: `${setting.label}: ${parsed.error}` };
    }
    if (!parsed.omit) {
      params[name] = parsed.value;
    }
  }
  if (actionName === "gimbal.move" && params.pan === undefined && params.tilt === undefined) {
    return { ok: false, error: "Enter pan or tilt (or both)" };
  }
  if (isDestructive(action.warning)) {
    if (!confirmed) {
      return { ok: false, field: "confirm", error: "Confirmation is required for this destructive action" };
    }
    if ("confirm" in action.params) {
      params.confirm = true;
    }
  }
  return { ok: true, params };
}

function precisionDigits(precision: number | undefined): number {
  if (precision === undefined) {
    return 3;
  }
  const text = String(precision);
  const exponent = text.match(/e-(\d+)/);
  if (exponent) {
    return Math.max(0, Math.min(6, Number(exponent[1])));
  }
  const dot = text.indexOf(".");
  if (dot >= 0) {
    return Math.max(0, Math.min(6, text.length - dot - 1));
  }
  return 0;
}

function formatNumber(value: number, precision: number | undefined): string {
  if (!Number.isFinite(value)) {
    return String(value);
  }
  const digits = precisionDigits(precision);
  return String(Number(value.toFixed(digits)));
}

function poseText(setting: Setting | undefined, value: unknown): string {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    return "";
  }
  const record = value as Record<string, unknown>;
  const parts: string[] = [];
  for (const component of ["pan", "tilt", "zoom"]) {
    if (typeof record[component] === "number") {
      const precision = setting ? boundFor(setting, "precision", component) : undefined;
      const unit = setting ? unitFor(setting, component) : "";
      parts.push(`${component} ${formatNumber(record[component], precision)}${unit ? ` ${unit}` : ""}`);
    }
  }
  return parts.length ? ` (${parts.join(", ")})` : "";
}

export interface ListEntry {
  title: string;
  detail: string;
}

export function listEntries(setting: Setting, value: unknown, path?: string): ListEntry[] {
  if (!Array.isArray(value)) {
    return [];
  }
  const items = setting.item ?? {};
  return value.map((item) => {
    if (!item || typeof item !== "object" || Array.isArray(item)) {
      return { title: String(item), detail: "" };
    }
    const record = item as Record<string, unknown>;
    if (path === "on_air.apps") {
      return { title: typeof record.name === "string" ? record.name : JSON.stringify(record), detail: "streaming" };
    }
    if (path === "presets") {
      const name = typeof record.name === "string" && record.name ? record.name : "(unnamed)";
      return {
        title: name,
        detail: `slot ${String(record.slot ?? "?")}${poseText(items.pose, record.pose)}`,
      };
    }
    if (path === "views") {
      const name = typeof record.name === "string" && record.name ? record.name : "(unnamed)";
      return {
        title: name,
        detail: `view ${String(record.id ?? "?")}${poseText(items.pose, record.pose)}`,
      };
    }
    const titleField = Object.entries(items).find(([, field]) => field.type === "string")?.[0];
    const title =
      titleField && typeof record[titleField] === "string" && record[titleField]
        ? (record[titleField] as string)
        : "Item";
    const detail = Object.entries(items)
      .filter(([field]) => field !== titleField)
      .map(([field, definition]) => `${definition.label}: ${displayValue(definition, record[field])}`)
      .join(" · ");
    return { title, detail };
  });
}

export function displayValue(setting: Setting, value: unknown, path?: string): string {
  if (value === undefined) {
    return "not read yet";
  }
  if (value === null) {
    return "not set";
  }
  if (typeof value === "boolean") {
    return value ? "On" : "Off";
  }
  if (setting.type === "enum" && typeof value === "string") {
    return value.startsWith("raw:") ? valueLabel(value) : valueLabel(value);
  }
  if (setting.type === "number" && typeof value === "number") {
    const precision = boundFor(setting, "precision");
    const unit = unitFor(setting);
    return `${formatNumber(value, precision)}${unit ? ` ${unit}` : ""}`;
  }
  if (typeof value === "string") {
    return value;
  }
  if (Array.isArray(value)) {
    const entries = listEntries(setting, value, path);
    if (entries.length === 0) {
      return "none";
    }
    return entries.map((entry) => (entry.detail ? `${entry.title} — ${entry.detail}` : entry.title)).join("; ");
  }
  if (isComposite(setting) && typeof value === "object") {
    const record = value as Record<string, unknown>;
    return componentsOf(setting)
      .map((component) => {
        const raw = record[component];
        if (typeof raw !== "number") {
          return `${componentLabel(component)} ${String(raw)}`;
        }
        const precision = boundFor(setting, "precision", component);
        const unit = unitFor(setting, component);
        return `${componentLabel(component)} ${formatNumber(raw, precision)}${unit ? ` ${unit}` : ""}`;
      })
      .join(" · ");
  }
  return JSON.stringify(value);
}

export function conditionSummary(requirements: Requirement[] | undefined): string[] {
  return (requirements ?? []).map(requirementText);
}

export function warningSummary(warnings: string[] | undefined): string[] {
  const result: string[] = [];
  for (const warning of warnings ?? []) {
    if (warning === "restart") {
      result.push("Restarts the camera");
    } else if (warning === "destructive") {
      result.push("Destructive — erases data");
    } else {
      result.push(warning);
    }
  }
  return result;
}

export function sleepSummary(asleepBehavior: string | undefined): string {
  if (asleepBehavior === "accepted") {
    return "Accepted while asleep";
  }
  if (asleepBehavior === "ignored") {
    return "Ignored while asleep";
  }
  if (asleepBehavior === "unknown") {
    return "Disabled while asleep";
  }
  return "";
}

function prefixMatches(prefix: string, path: string): boolean {
  if (path === prefix) {
    return true;
  }
  if (prefix.endsWith(".")) {
    return path.startsWith(prefix);
  }
  return path.startsWith(`${prefix}.`);
}

function sortSettings(paths: string[]): string[] {
  return [...new Set(paths)].sort((left, right) => {
    const leftIndex = SETTING_ORDER_INDEX.get(left) ?? 1000;
    const rightIndex = SETTING_ORDER_INDEX.get(right) ?? 1000;
    if (leftIndex !== rightIndex) {
      return leftIndex - rightIndex;
    }
    return left.localeCompare(right);
  });
}

function sortActions(paths: string[]): string[] {
  return [...new Set(paths)].sort((left, right) => {
    const leftIndex = ACTION_ORDER_INDEX.get(left) ?? 1000;
    const rightIndex = ACTION_ORDER_INDEX.get(right) ?? 1000;
    if (leftIndex !== rightIndex) {
      return leftIndex - rightIndex;
    }
    return left.localeCompare(right);
  });
}

export function panelsForDevice(device: Device): PanelView[] {
  const settingKeys = Object.keys(device.settings);
  const actionKeys = Object.keys(device.actions);
  const panels: PanelView[] = PANEL_DEFS.map((definition) => ({
    ...definition,
    settings: [],
    actions: [],
    quickSettings: (definition.quickSettings ?? []).filter((item) => settingKeys.includes(item.path)),
    quickActions: (definition.quickActions ?? []).filter((name) => actionKeys.includes(name)),
  }));
  const extras = new Map<string, PanelView>();
  const extraPanel = (segment: string): PanelView => {
    const id = `extra-${segment}`;
    let panel = extras.get(id);
    if (!panel) {
      panel = {
        id,
        label: groupLabel(segment),
        help: `Settings and actions described by the daemon under ${segment}.`,
        prefixes: [`${segment}.`],
        settings: [],
        actions: [],
        quickSettings: [],
        quickActions: [],
      };
      extras.set(id, panel);
      panels.push(panel);
    }
    return panel;
  };
  for (const path of settingKeys) {
    const definition = PANEL_DEFS.find(
      (panel) => panel.settings.includes(path) || panel.prefixes.some((prefix) => prefixMatches(prefix, path)),
    );
    if (definition) {
      const target = panels.find((panel) => panel.id === definition.id)!;
      target.settings.push(path);
    } else {
      const segment = path.split(".")[0];
      extraPanel(segment).settings.push(path);
    }
  }
  for (const name of actionKeys) {
    const definition = PANEL_DEFS.find((panel) => panel.actions.includes(name));
    if (definition) {
      panels.find((panel) => panel.id === definition.id)!.actions.push(name);
    } else {
      const segment = name.split(".")[0];
      extraPanel(segment).actions.push(name);
    }
  }
  return panels
    .map((panel) => ({
      ...panel,
      settings: sortSettings(panel.settings),
      actions: sortActions(panel.actions),
    }))
    .filter(
      (panel) =>
        panel.id === "overview" ||
        panel.settings.length > 0 ||
        panel.actions.length > 0 ||
        panel.quickActions.length > 0,
    );
}

export function settingTitle(path: string, setting: Setting): string {
  return settingLabel(path, setting.label);
}

export function actionTitle(name: string, action: Action): string {
  return actionLabel(name, action.label);
}

export function idlePreviewStatus(): PreviewStatus {
  return {
    state: "idle",
    message: null,
    format: null,
    source_opened: false,
    device_present: false,
    frames: 0,
    emitted_frames: 0,
    dropped_frames: 0,
    errors: 0,
    measured_fps: 0,
    last_frame_age_ms: null,
    stalled: false,
    first_frame_ms: null,
    first_frame_timeout_ms: 5000,
    conflict_apps: [],
    can_snapshot: false,
    snapshot_reason: "Preview is not running",
  };
}

export function previewStateLabel(state: PreviewState): string {
  const labels: Record<PreviewState, string> = {
    idle: "Stopped",
    starting: "Starting",
    running: "Running",
    stopping: "Stopping",
    asleep: "Camera asleep",
    conflict: "Camera in use",
    unavailable: "Camera unavailable",
    error: "Error",
  };
  return labels[state] ?? state;
}

export function previewStatusText(status: PreviewStatus): string {
  if (status.state === "starting") {
    return "Starting — waiting for the first frame";
  }
  if (status.state === "running") {
    if (status.stalled) {
      return "Stalled — no recent frame";
    }
    return "Live";
  }
  return previewStateLabel(status.state);
}

export function previewStartGate(status: PreviewStatus, connected: boolean): Gate {
  if (!connected) {
    return { allowed: false, reason: "Connect to the camera daemon before starting preview.", requires: [] };
  }
  if (status.state === "starting" || status.state === "running" || status.state === "stopping") {
    return { allowed: false, reason: "Preview is already active.", requires: [] };
  }
  return { allowed: true, requires: [] };
}

export function previewStopGate(status: PreviewStatus): Gate {
  const allowed = status.state === "starting" || status.state === "running";
  return {
    allowed,
    reason: allowed ? undefined : "Preview is not running.",
    requires: [],
  };
}

export function previewSnapshotGate(status: PreviewStatus): Gate {
  if (status.can_snapshot) {
    return { allowed: true, requires: [] };
  }
  return {
    allowed: false,
    reason: status.snapshot_reason ?? "No decoded frame is available.",
    requires: [],
  };
}

export function previewFormatText(format: PreviewFormat | null): string {
  if (!format) {
    return "Not negotiated";
  }
  const fps = format.frame_rate_den > 0 ? format.frame_rate_num / format.frame_rate_den : format.fps;
  return `${format.width}×${format.height} · ${Number.isFinite(fps) ? fps.toFixed(fps % 1 === 0 ? 0 : 1) : "—"} fps · ${format.media_type}`;
}

export function previewFpsText(status: PreviewStatus): string {
  return status.measured_fps > 0.05 ? `${status.measured_fps.toFixed(1)} fps` : "—";
}

export function previewAgeText(ageMs: number | null): string {
  if (ageMs === null) {
    return "—";
  }
  if (ageMs < 1000) {
    return `${Math.round(ageMs)} ms`;
  }
  return `${(ageMs / 1000).toFixed(1)} s`;
}

export function previewFirstFrameText(status: PreviewStatus): string {
  if (status.first_frame_ms !== null) {
    return `${status.first_frame_ms} ms`;
  }
  return `timeout ${(status.first_frame_timeout_ms / 1000).toFixed(1)} s`;
}

export function cameraAppNames(value: unknown): string[] {
  if (!Array.isArray(value)) {
    return [];
  }
  const names: string[] = [];
  for (const item of value) {
    let name: string | null = null;
    if (typeof item === "string") {
      name = item;
    } else if (item && typeof item === "object" && "name" in item) {
      const candidate = (item as { name: unknown }).name;
      name = typeof candidate === "string" ? candidate : null;
    }
    const trimmed = name?.trim();
    if (trimmed && !names.includes(trimmed)) {
      names.push(trimmed);
    }
  }
  return names;
}
