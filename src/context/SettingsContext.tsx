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
  getRuntimeInfo,
  getSettings,
  onSettingsUpdated,
  resetSettings as resetSettingsIpc,
  updateSettings as updateSettingsIpc,
} from "../api/tauri";
import {
  DEFAULT_SETTINGS,
  type AppSettings,
  type RuntimeInfo,
} from "../api/types";
import { logger } from "../utils/logger";

interface PatchOptions {
  immediate?: boolean;
}

interface SettingsContextValue {
  settings: AppSettings;
  runtimeInfo: RuntimeInfo | null;
  loading: boolean;
  error: string | null;
  clearError: () => void;
  patchSettings: (
    partial: Partial<AppSettings>,
    options?: PatchOptions
  ) => Promise<void>;
  resetSettings: () => Promise<void>;
}

const SettingsContext = createContext<SettingsContextValue | null>(null);

const PERSIST_DEBOUNCE_MS = 150;

export function SettingsProvider({ children }: { children: ReactNode }) {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [runtimeInfo, setRuntimeInfo] = useState<RuntimeInfo | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const settingsRef = useRef<AppSettings>(DEFAULT_SETTINGS);
  const debounceTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const pendingRef = useRef<AppSettings | null>(null);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;

    Promise.all([getSettings(), getRuntimeInfo()])
      .then(([loadedSettings, info]) => {
        if (!active) return;
        settingsRef.current = loadedSettings;
        setSettings(loadedSettings);
        setRuntimeInfo(info);
        setLoading(false);
      })
      .catch((err) => {
        if (!active) return;
        logger.error("settings", "Failed to load settings or runtime info", err);
        setError(err instanceof Error ? err.message : String(err));
        setLoading(false);
      });

    onSettingsUpdated((next) => {
      if (!active) return;
      if (pendingRef.current === null) {
        settingsRef.current = next;
        setSettings(next);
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
      if (debounceTimerRef.current !== null) {
        clearTimeout(debounceTimerRef.current);
      }
    };
  }, []);

  const persist = useCallback(async (next: AppSettings) => {
    try {
      const saved = await updateSettingsIpc(next);
      if (pendingRef.current === null) {
        settingsRef.current = saved;
        setSettings(saved);
      }
      setError(null);
    } catch (err) {
      logger.error("settings", "Failed to persist settings", err);
      setError(err instanceof Error ? err.message : String(err));
    }
  }, []);

  const patchSettings = useCallback(
    async (partial: Partial<AppSettings>, options?: PatchOptions) => {
      const next: AppSettings = {
        ...settingsRef.current,
        ...partial,
      };
      settingsRef.current = next;
      setSettings(next);
      setError(null);

      if (options?.immediate ?? true) {
        if (debounceTimerRef.current !== null) {
          clearTimeout(debounceTimerRef.current);
          debounceTimerRef.current = null;
        }
        pendingRef.current = null;
        await persist(next);
        return;
      }

      pendingRef.current = next;
      if (debounceTimerRef.current !== null) {
        clearTimeout(debounceTimerRef.current);
      }
      debounceTimerRef.current = setTimeout(() => {
        debounceTimerRef.current = null;
        const toSave = pendingRef.current;
        pendingRef.current = null;
        if (toSave) {
          void persist(toSave);
        }
      }, PERSIST_DEBOUNCE_MS);
    },
    [persist]
  );

  const resetSettings = useCallback(async () => {
    if (debounceTimerRef.current !== null) {
      clearTimeout(debounceTimerRef.current);
      debounceTimerRef.current = null;
    }
    pendingRef.current = null;
    try {
      const saved = await resetSettingsIpc();
      settingsRef.current = saved;
      setSettings(saved);
      setError(null);
    } catch (err) {
      logger.error("settings", "Failed to reset settings", err);
      setError(err instanceof Error ? err.message : String(err));
    }
  }, []);

  const clearError = useCallback(() => setError(null), []);

  return (
    <SettingsContext.Provider
      value={{
        settings,
        runtimeInfo,
        loading,
        error,
        clearError,
        patchSettings,
        resetSettings,
      }}
    >
      {children}
    </SettingsContext.Provider>
  );
}

export function useSettings(): SettingsContextValue {
  const ctx = useContext(SettingsContext);
  if (!ctx) {
    throw new Error("useSettings must be used within a SettingsProvider");
  }
  return ctx;
}
