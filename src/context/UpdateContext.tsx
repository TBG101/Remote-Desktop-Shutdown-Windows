import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import {
  checkForUpdate as checkForUpdateIpc,
  installUpdate as installUpdateIpc,
  onUpdateProgress,
} from "../api/tauri";
import { logger } from "../utils/logger";
import { useSettings } from "./SettingsContext";

export type UpdateStatus =
  | "idle"
  | "checking"
  | "available"
  | "upToDate"
  | "downloading"
  | "verifying"
  | "installing"
  | "permissionRequired"
  | "error";

export interface AvailableUpdateInfo {
  version: string;
  currentVersion: string;
  notes?: string | null;
  pubDate?: string | null;
  downloadSize?: number | null;
}

export interface UpdateDownloadProgress {
  downloadedBytes: number;
  totalBytes?: number | null;
}

interface UpdateContextValue {
  status: UpdateStatus;
  availableUpdate: AvailableUpdateInfo | null;
  progress: UpdateDownloadProgress | null;
  error: string | null;
  isBusy: boolean;
  isBannerVisible: boolean;
  checkForUpdate: (options?: { silent?: boolean }) => Promise<void>;
  installUpdate: () => Promise<void>;
  dismissBanner: () => void;
}

const UpdateContext = createContext<UpdateContextValue | null>(null);

const STARTUP_CHECK_DELAY_MS = 2500;

export function UpdateProvider({ children }: { children: ReactNode }) {
  const {
    settings,
    runtimeInfo,
    loading: settingsLoading,
  } = useSettings();

  const [status, setStatus] = useState<UpdateStatus>("idle");
  const [availableUpdate, setAvailableUpdate] =
    useState<AvailableUpdateInfo | null>(null);
  const [progress, setProgress] = useState<UpdateDownloadProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [dismissedVersion, setDismissedVersion] = useState<string | null>(null);

  const statusRef = useRef<UpdateStatus>(status);
  statusRef.current = status;
  const startupCheckedRef = useRef(false);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;

    onUpdateProgress((event) => {
      if (!active) return;
      switch (event.phase) {
        case "downloading":
          setStatus("downloading");
          setProgress({
            downloadedBytes: event.downloadedBytes,
            totalBytes: event.totalBytes ?? null,
          });
          break;
        case "verifying":
          setStatus("verifying");
          setProgress({
            downloadedBytes: event.downloadedBytes,
            totalBytes: event.totalBytes ?? null,
          });
          break;
        case "installing":
          setStatus("installing");
          break;
        case "permissionRequired":
          setStatus("permissionRequired");
          setProgress(null);
          setError(event.message ?? null);
          break;
        case "completed":
          setProgress(null);
          break;
        case "error":
          setStatus("error");
          setProgress(null);
          setError(event.message ?? "Update failed");
          break;
      }
    }).then((fn) => {
      if (active) {
        unlisten = fn;
      } else {
        fn();
      }
    });

    return () => {
      active = false;
      unlisten?.();
    };
  }, []);

  const checkForUpdate = useCallback(
    async (options?: { silent?: boolean }) => {
      const silent = options?.silent ?? false;
      const currentStatus = statusRef.current;
      if (
        currentStatus === "checking" ||
        currentStatus === "downloading" ||
        currentStatus === "verifying" ||
        currentStatus === "installing"
      ) {
        return;
      }

      if (!silent) {
        setStatus("checking");
        setError(null);
      }

      try {
        const res = await checkForUpdateIpc();
        if (res.status === "available") {
          setAvailableUpdate({
            version: res.version,
            currentVersion: res.currentVersion,
            notes: res.notes,
            pubDate: res.pubDate,
            downloadSize: res.downloadSize,
          });
          setStatus("available");
          setError(null);
          if (!silent) {
            setDismissedVersion(null);
          }
        } else if (res.status === "upToDate") {
          setAvailableUpdate(null);
          setStatus(silent ? "idle" : "upToDate");
          setError(null);
        } else {
          setStatus("idle");
        }
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        if (silent) {
          logger.warn("updater", "Background update check failed", err);
          if (statusRef.current === "checking") {
            setStatus("idle");
          }
        } else {
          logger.error("updater", "Update check failed", err);
          setStatus("error");
          setError(msg);
        }
      }
    },
    []
  );

  useEffect(() => {
    if (settingsLoading || !runtimeInfo || startupCheckedRef.current) {
      return;
    }
    if (runtimeInfo.isDev || !settings.autoCheckUpdates) {
      startupCheckedRef.current = true;
      return;
    }

    const timer = window.setTimeout(() => {
      startupCheckedRef.current = true;
      void checkForUpdate({ silent: true });
    }, STARTUP_CHECK_DELAY_MS);

    return () => {
      window.clearTimeout(timer);
    };
  }, [settingsLoading, runtimeInfo, settings.autoCheckUpdates, checkForUpdate]);

  const installUpdate = useCallback(async () => {
    const currentStatus = statusRef.current;
    if (
      currentStatus === "checking" ||
      currentStatus === "downloading" ||
      currentStatus === "verifying" ||
      currentStatus === "installing"
    ) {
      return;
    }

    setError(null);
    setStatus("downloading");
    setProgress({
      downloadedBytes: 0,
      totalBytes: availableUpdate?.downloadSize ?? null,
    });

    try {
      const res = await installUpdateIpc();
      if (res.outcome === "permissionRequired") {
        setStatus("permissionRequired");
      } else if (res.outcome === "installerLaunched") {
        setStatus("available");
        setProgress(null);
      } else {
        setStatus("installing");
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      logger.error("updater", "Failed to install update", err);
      setStatus("error");
      setError(msg);
      setProgress(null);
    }
  }, [availableUpdate?.downloadSize]);

  const dismissBanner = useCallback(() => {
    if (availableUpdate) {
      setDismissedVersion(availableUpdate.version);
    }
  }, [availableUpdate]);

  const isBusy =
    status === "checking" ||
    status === "downloading" ||
    status === "verifying" ||
    status === "installing";

  const isBannerVisible =
    availableUpdate !== null &&
    dismissedVersion !== availableUpdate.version &&
    (status === "available" ||
      status === "downloading" ||
      status === "verifying" ||
      status === "installing" ||
      status === "permissionRequired" ||
      status === "error");

  return (
    <UpdateContext.Provider
      value={{
        status,
        availableUpdate,
        progress,
        error,
        isBusy,
        isBannerVisible,
        checkForUpdate,
        installUpdate,
        dismissBanner,
      }}
    >
      {children}
    </UpdateContext.Provider>
  );
}

export function useUpdater(): UpdateContextValue {
  const ctx = useContext(UpdateContext);
  if (!ctx) {
    throw new Error("useUpdater must be used within an UpdateProvider");
  }
  return ctx;
}
