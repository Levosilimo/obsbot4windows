export type Bound = number | Record<string, number>;
export type UnitSpec = string | Record<string, string>;

export interface Requirement {
  path: string;
  equals: unknown;
}

export interface Setting {
  type: string;
  label: string;
  readonly: boolean;
  nullable?: boolean;
  writable_null?: boolean;
  readback?: boolean;
  asleep?: string;
  no_effect?: boolean;
  values?: string[];
  writable?: string[];
  min?: Bound;
  max?: Bound;
  step?: Bound;
  unit?: UnitSpec;
  precision?: Bound;
  max_len?: number;
  ascii?: boolean;
  item?: Record<string, Setting>;
  requires?: Requirement[];
  warning?: string[];
  default?: unknown;
  live?: string;
  settle_ms?: number;
  optional?: boolean;
}

export interface Action {
  label: string;
  params: Record<string, Setting>;
  asleep?: string;
  requires?: Requirement[];
  warning?: string[];
  result?: Record<string, Setting>;
}

export interface ExtensionUnit {
  unit: number;
  guid: string;
  controls: number;
}

export interface Usb {
  vendor: string;
  product: string;
  product_name: string | null;
  bcd_device: string;
  path: string;
  serial_present: boolean;
  interfaces: string[];
  extension_units: ExtensionUnit[];
}

export interface Device {
  id: string;
  name: string;
  model: string;
  support: string;
  serial: string | null;
  firmware: string | null;
  video_node: string | null;
  available: boolean;
  replaced_by?: string;
  leased_by?: string;
  usb: Usb;
  settings: Record<string, Setting>;
  actions: Record<string, Action>;
  limits: Record<string, number>;
}

export interface State {
  available: boolean;
  pending: Record<string, unknown>;
  unread: string[];
  [key: string]: unknown;
}

export interface RevState {
  rev: number;
  state: State;
}

export interface HelloOk {
  protocol: number;
  daemon: string;
  devices: Device[];
  states: Record<string, RevState>;
}

export interface StateReply {
  rev: number;
  state: State;
}

export interface CommandReply {
  rev: number;
  result?: Record<string, unknown> | null;
  state?: State | null;
}

export interface BridgeError {
  code: string;
  message: string;
  rev?: number;
  applied?: string[];
  failed?: string;
  supported?: number[];
}

export type BridgeEvent =
  | { kind: "connected"; hello: HelloOk }
  | { kind: "state"; device: string; rev: number; state: State }
  | { kind: "devices"; devices: Device[] }
  | { kind: "disconnected"; message: string };

export interface UpdateInfo {
  version: string;
  current_version: string;
  notes: string | null;
  date: string | null;
}

export interface DiagnosticsReply {
  version: string;
  log_path: string;
  logs: string;
  report: string;
  report_error: string | null;
  autostart: boolean;
  readme_url: string;
  limitations_url: string;
  releases_url: string;
}

export type PreviewState =
  | "idle"
  | "starting"
  | "running"
  | "stopping"
  | "asleep"
  | "conflict"
  | "unavailable"
  | "error";

export interface PreviewFormat {
  width: number;
  height: number;
  frame_rate_num: number;
  frame_rate_den: number;
  media_type: string;
  fps: number;
}

export interface PreviewStatus {
  state: PreviewState;
  message: string | null;
  format: PreviewFormat | null;
  source_opened: boolean;
  device_present: boolean;
  frames: number;
  emitted_frames: number;
  dropped_frames: number;
  errors: number;
  measured_fps: number;
  last_frame_age_ms: number | null;
  stalled: boolean;
  first_frame_ms: number | null;
  first_frame_timeout_ms: number;
  conflict_apps: string[];
  can_snapshot: boolean;
  snapshot_reason: string | null;
}

export interface PreviewFrame {
  image: string;
  width: number;
  height: number;
  sequence: number;
}

export interface PreviewSnapshot {
  path: string;
  width: number;
  height: number;
}
