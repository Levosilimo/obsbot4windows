import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  BridgeError,
  BridgeEvent,
  CommandReply,
  DiagnosticsReply,
  HelloOk,
  PreviewFrame,
  PreviewSnapshot,
  PreviewStatus,
  StateReply,
  UpdateInfo,
} from "./types";

export function hello(): Promise<HelloOk> {
  return invoke<HelloOk>("bridge_hello");
}

export function getState(device: string, paths: string[] | null = null): Promise<StateReply> {
  return invoke<StateReply>("bridge_get", { device, paths });
}

export function setLeaf(device: string, path: string, value: unknown): Promise<CommandReply> {
  return invoke<CommandReply>("bridge_set", { device, path, value });
}

export function act(
  device: string,
  action: string,
  params: Record<string, unknown>,
): Promise<CommandReply> {
  return invoke<CommandReply>("bridge_do", { device, action, params });
}

export function onBridgeEvent(handler: (event: BridgeEvent) => void): Promise<UnlistenFn> {
  return listen<BridgeEvent>("bridge-event", (event) => handler(event.payload));
}

export function onTrayNotice(handler: (message: string) => void): Promise<UnlistenFn> {
  return listen<string>("tray-notice", (event) => handler(event.payload));
}

export function onAutostartChanged(handler: (enabled: boolean) => void): Promise<UnlistenFn> {
  return listen<boolean>("autostart-changed", (event) => handler(event.payload));
}

export function diagnosticsInfo(): Promise<DiagnosticsReply> {
  return invoke<DiagnosticsReply>("diagnostics_info");
}

export function setAutostart(enabled: boolean): Promise<boolean> {
  return invoke<boolean>("set_autostart", { enabled });
}

export function openExternalLink(url: string): Promise<void> {
  return invoke<void>("open_external_link", { url });
}

export function checkUpdate(): Promise<UpdateInfo | null> {
  return invoke<UpdateInfo | null>("check_update");
}

export function installUpdate(): Promise<void> {
  return invoke<void>("install_update");
}

export function toBridgeError(error: unknown): BridgeError {
  if (error && typeof error === "object") {
    const record = error as Record<string, unknown>;
    if (typeof record.code === "string" && typeof record.message === "string") {
      const result: BridgeError = { code: record.code, message: record.message };
      if (typeof record.rev === "number") {
        result.rev = record.rev;
      }
      if (Array.isArray(record.applied)) {
        result.applied = record.applied.filter((value): value is string => typeof value === "string");
      }
      if (typeof record.failed === "string") {
        result.failed = record.failed;
      }
      if (Array.isArray(record.supported)) {
        result.supported = record.supported.filter((value): value is number => typeof value === "number");
      }
      return result;
    }
    if (typeof record.message === "string") {
      return { code: "internal", message: record.message };
    }
  }
  return { code: "internal", message: typeof error === "string" ? error : JSON.stringify(error) };
}

export function previewStatus(): Promise<PreviewStatus> {
  return invoke<PreviewStatus>("preview_status");
}

export function previewStart(device: string | null, confirmed = false): Promise<PreviewStatus> {
  return invoke<PreviewStatus>("preview_start", { device, confirmed });
}

export function previewStop(): Promise<PreviewStatus> {
  return invoke<PreviewStatus>("preview_stop");
}

export function previewSnapshot(): Promise<PreviewSnapshot> {
  return invoke<PreviewSnapshot>("preview_snapshot");
}

export function previewClearBlocked(): Promise<PreviewStatus> {
  return invoke<PreviewStatus>("preview_clear_blocked");
}

export function onPreviewStatus(handler: (status: PreviewStatus) => void): Promise<UnlistenFn> {
  return listen<PreviewStatus>("preview-status", (event) => handler(event.payload));
}

export function onPreviewFrame(handler: (frame: PreviewFrame) => void): Promise<UnlistenFn> {
  return listen<PreviewFrame>("preview-frame", (event) => handler(event.payload));
}
