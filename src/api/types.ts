export type DeviceType = "android" | "ios" | "desktop";

export type DeviceOs =
  | "windows"
  | "linux"
  | "macos"
  | "android"
  | "ios"
  | "unknown";

export interface TwinLinkHost {
  name: string;
  address: string;
  port: number;
  transferPort?: number | null;
  deviceType: DeviceType;
  os: DeviceOs;
  fingerprint?: string | null;
}

export function formatShortFingerprint(fingerprint: string): string {
  const clean = fingerprint.trim().toUpperCase();
  if (clean.length <= 4) return clean;
  if (clean.length < 8) return clean;
  return `${clean.slice(0, 4)}-${clean.slice(4, 8)}`;
}

export const MouseButton = {
  Left: 0x00,
  Right: 0x01,
  Middle: 0x02,
} as const;
export type MouseButton = (typeof MouseButton)[keyof typeof MouseButton];

export const ClickAction = {
  Click: 0x00,
  Press: 0x01,
  Release: 0x02,
} as const;
export type ClickAction = (typeof ClickAction)[keyof typeof ClickAction];

export const VolumeAction = {
  Mute: 0x00,
  Down: 0x01,
  Up: 0x02,
} as const;
export type VolumeAction = (typeof VolumeAction)[keyof typeof VolumeAction];

export const MediaAction = {
  Stop: 0x00,
  Play: 0x01,
  Next: 0x02,
  Previous: 0x03,
} as const;
export type MediaAction = (typeof MediaAction)[keyof typeof MediaAction];

export const KeyModifier = {
  Ctrl: 0x00,
  Alt: 0x01,
  Shift: 0x02,
  Meta: 0x03,
} as const;
export type KeyModifier = (typeof KeyModifier)[keyof typeof KeyModifier];

export const RemoteKey = {
  Backspace: 0x00,
  Return: 0x01,
  Escape: 0x02,
  Tab: 0x03,
  Delete: 0x04,
  Space: 0x05,
  Left: 0x06,
  Right: 0x07,
  Up: 0x08,
  Down: 0x09,
  Home: 0x0a,
  End: 0x0b,
  PageUp: 0x0c,
  PageDown: 0x0d,
  CapsLock: 0x0e,
  F1: 0x10,
  F2: 0x11,
  F3: 0x12,
  F4: 0x13,
  F5: 0x14,
  F6: 0x15,
  F7: 0x16,
  F8: 0x17,
  F9: 0x18,
  F10: 0x19,
  F11: 0x1a,
  F12: 0x1b,
  Meta: 0x20,
  Control: 0x21,
  Alt: 0x22,
  Shift: 0x23,
  Char: 0xfe,
} as const;
export type RemoteKey = (typeof RemoteKey)[keyof typeof RemoteKey];

export type TransferStatus =
  | "preparing"
  | "uploading"
  | "completed"
  | "canceled"
  | "error";

export interface TransferProgress {
  status: TransferStatus;
  totalFiles: number;
  completedFiles: number;
  currentFileName: string;
  bytesSent: number;
  totalBytes: number;
  errorMessage?: string | null;
}

export interface DownloadHistoryEntry {
  id: string;
  fileName: string;
  size: number;
  fileType?: string | null;
  savedPath?: string | null;
  senderAddress: string;
  senderFingerprint?: string | null;
  timestampMs: number;
}

export interface AppSettings {
  pointerSensitivity: number;
  scrollSensitivity: number;
  naturalScrolling: boolean;
  showScrollStrip: boolean;
  hapticFeedback: boolean;
  confirmPowerActions: boolean;
  downloadDir: string | null;
  recordDownloadHistory: boolean;
  launchAtStartup: boolean;
  startMinimized: boolean;
  closeToTray: boolean;
  discoverable: boolean;
  allowRemoteInput: boolean;
  allowRemotePower: boolean;
  deviceName: string | null;
  verboseLogging: boolean;
  autoCheckUpdates: boolean;
}

export const DEFAULT_SETTINGS: AppSettings = {
  pointerSensitivity: 1.4,
  scrollSensitivity: 0.65,
  naturalScrolling: false,
  showScrollStrip: true,
  hapticFeedback: true,
  confirmPowerActions: true,
  downloadDir: null,
  recordDownloadHistory: true,
  launchAtStartup: true,
  startMinimized: false,
  closeToTray: true,
  discoverable: true,
  allowRemoteInput: true,
  allowRemotePower: true,
  deviceName: null,
  verboseLogging: false,
  autoCheckUpdates: true,
};

export interface RuntimeInfo {
  platform: string;
  isDesktop: boolean;
  isDev: boolean;
  appVersion: string;
  defaultDownloadDir: string;
  defaultDeviceName: string;
  fingerprint: string;
}

export interface LogSnapshot {
  logDir: string;
  activeFile: string | null;
  lines: string[];
  totalBytes: number;
  truncated: boolean;
}

export type UpdateCheckResult =
  | {
      status: "available";
      version: string;
      currentVersion: string;
      notes?: string | null;
      pubDate?: string | null;
      downloadSize?: number | null;
    }
  | {
      status: "upToDate";
      currentVersion: string;
    }
  | {
      status: "disabledInDev";
      currentVersion: string;
    };

export type UpdateProgressPhase =
  | "downloading"
  | "verifying"
  | "installing"
  | "permissionRequired"
  | "completed"
  | "error";

export interface UpdateProgressEvent {
  phase: UpdateProgressPhase;
  downloadedBytes: number;
  totalBytes?: number | null;
  message?: string | null;
}

export type InstallUpdateOutcome =
  | { outcome: "restarting" }
  | { outcome: "installerLaunched" }
  | { outcome: "permissionRequired" };
