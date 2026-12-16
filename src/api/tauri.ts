import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AppSettings,
  ClickAction,
  DownloadHistoryEntry,
  KeyModifier,
  LogSnapshot,
  MediaAction,
  MouseButton,
  TwinLinkHost,
  RemoteKey,
  RuntimeInfo,
  TransferProgress,
  UpdateCheckResult,
  UpdateProgressEvent,
  InstallUpdateOutcome,
  VolumeAction,
} from "./types";

export function getDeviceFingerprint(): Promise<string> {
  return invoke("get_device_fingerprint");
}

export function startDiscovery(): Promise<void> {
  return invoke("start_discovery");
}

export function stopDiscovery(): Promise<void> {
  return invoke("stop_discovery");
}

export function getHosts(): Promise<TwinLinkHost[]> {
  return invoke("get_hosts");
}

export function onHostsUpdated(
  handler: (hosts: TwinLinkHost[]) => void
): Promise<UnlistenFn> {
  return listen<TwinLinkHost[]>("hosts-updated", (event) => {
    handler(event.payload);
  });
}

export function connectHost(
  address: string,
  port: number,
  fingerprint?: string | null
): Promise<void> {
  return invoke("connect_host", {
    address,
    port,
    fingerprint: fingerprint ?? null,
  });
}

export function disconnectHost(): Promise<void> {
  return invoke("disconnect_host");
}

export function sendMouseMove(dx: number, dy: number): Promise<void> {
  return invoke("send_mouse_move", { dx, dy });
}

export function sendMouseClick(
  button: MouseButton,
  action: ClickAction
): Promise<void> {
  return invoke("send_mouse_click", { button, action });
}

export function sendMouseScroll(amount: number, axis: number): Promise<void> {
  return invoke("send_mouse_scroll", { amount, axis });
}

export function sendMouseZoom(delta: number): Promise<void> {
  return invoke("send_mouse_zoom", { delta });
}

export function sendVolume(action: VolumeAction): Promise<void> {
  return invoke("send_volume", { action });
}

export function sendMedia(action: MediaAction): Promise<void> {
  return invoke("send_media", { action });
}

export function sendKeyText(text: string): Promise<void> {
  return invoke("send_key_text", { text });
}

export function sendKeyEvent(
  key: RemoteKey,
  options?: {
    action?: ClickAction;
    modifiers?: KeyModifier[];
    char?: string;
  }
): Promise<void> {
  return invoke("send_key_event", {
    key,
    action: options?.action ?? 0x00,
    modifiers: options?.modifiers ?? [],
    char: options?.char ?? null,
  });
}

export function sendShutdown(): Promise<void> {
  return invoke("send_shutdown");
}

export function sendReboot(): Promise<void> {
  return invoke("send_reboot");
}

export async function pickFiles(): Promise<string[]> {
  const selected = await open({ multiple: true, directory: false });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export function sendFiles(host: TwinLinkHost, paths: string[]): Promise<void> {
  return invoke("send_files", { host, paths });
}

export function cancelTransfer(): Promise<void> {
  return invoke("cancel_transfer");
}

export function onTransferProgress(
  handler: (progress: TransferProgress) => void
): Promise<UnlistenFn> {
  return listen<TransferProgress>("transfer-progress", (event) => {
    handler(event.payload);
  });
}

export function getDownloadHistory(): Promise<DownloadHistoryEntry[]> {
  return invoke("get_download_history");
}

export function deleteDownloadHistoryEntry(
  id: string
): Promise<DownloadHistoryEntry[]> {
  return invoke("delete_download_history_entry", { id });
}

export function clearDownloadHistory(): Promise<DownloadHistoryEntry[]> {
  return invoke("clear_download_history");
}

export function openDownloadLocation(path: string): Promise<void> {
  return invoke("open_download_location", { path });
}

export function onDownloadHistoryUpdated(
  handler: (entries: DownloadHistoryEntry[]) => void
): Promise<UnlistenFn> {
  return listen<DownloadHistoryEntry[]>("download-history-updated", (event) => {
    handler(event.payload);
  });
}

export function getSettings(): Promise<AppSettings> {
  return invoke("get_settings");
}

export function updateSettings(settings: AppSettings): Promise<AppSettings> {
  return invoke("update_settings", { settings });
}

export function resetSettings(): Promise<AppSettings> {
  return invoke("reset_settings");
}

export function getRuntimeInfo(): Promise<RuntimeInfo> {
  return invoke("get_runtime_info");
}

export function onSettingsUpdated(
  handler: (settings: AppSettings) => void
): Promise<UnlistenFn> {
  return listen<AppSettings>("settings-updated", (event) => {
    handler(event.payload);
  });
}

export async function pickDirectory(): Promise<string | null> {
  const selected = await open({ multiple: false, directory: true });
  if (!selected) return null;
  return Array.isArray(selected) ? selected[0] ?? null : selected;
}

export function getRecentLogs(maxLines?: number): Promise<LogSnapshot> {
  return invoke("get_recent_logs", { maxLines: maxLines ?? null });
}

export function clearLogs(): Promise<void> {
  return invoke("clear_logs");
}

export function openLogFolder(): Promise<void> {
  return invoke("open_log_folder");
}

export function checkForUpdate(): Promise<UpdateCheckResult> {
  return invoke("check_for_update");
}

export function installUpdate(): Promise<InstallUpdateOutcome> {
  return invoke("install_update");
}

export function onUpdateProgress(
  handler: (event: UpdateProgressEvent) => void
): Promise<UnlistenFn> {
  return listen<UpdateProgressEvent>("update-progress", (event) => {
    handler(event.payload);
  });
}
