import {
  debug as logDebug,
  error as logError,
  info as logInfo,
  warn as logWarn,
} from "@tauri-apps/plugin-log";

type LogLevel = "debug" | "info" | "warn" | "error";

const throttleMap = new Map<string, number>();
let globalHandlersInstalled = false;

function formatMeta(meta: unknown): string {
  if (meta === undefined || meta === null) {
    return "";
  }
  if (meta instanceof Error) {
    return meta.stack ? `${meta.message}\n${meta.stack}` : meta.message;
  }
  if (typeof meta === "string") {
    return meta;
  }
  try {
    return JSON.stringify(meta);
  } catch {
    return String(meta);
  }
}

function formatLine(scope: string, message: string, meta?: unknown): string {
  const base = `[${scope}] ${message}`;
  const extra = formatMeta(meta);
  return extra ? `${base}: ${extra}` : base;
}

function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    ("__TAURI_INTERNALS__" in window || "__TAURI__" in window)
  );
}

function emitToPlugin(level: LogLevel, line: string): void {
  if (!isTauriRuntime()) return;

  const fn =
    level === "debug"
      ? logDebug
      : level === "info"
        ? logInfo
        : level === "warn"
          ? logWarn
          : logError;

  void fn(line).catch(() => {});
}

function emitToConsole(
  level: LogLevel,
  line: string,
  meta?: unknown
): void {
  if (!import.meta.env.DEV && isTauriRuntime()) {
    return;
  }

  const fn =
    level === "debug"
      ? console.debug
      : level === "info"
        ? console.info
        : level === "warn"
          ? console.warn
          : console.error;

  if (meta !== undefined) {
    fn(line, meta);
  } else {
    fn(line);
  }
}

function writeLog(
  level: LogLevel,
  scope: string,
  message: string,
  meta?: unknown
): void {
  const line = formatLine(scope, message, meta);
  emitToConsole(level, line, meta);
  emitToPlugin(level, line);
}

export const logger = {
  debug(scope: string, message: string, meta?: unknown): void {
    writeLog("debug", scope, message, meta);
  },
  info(scope: string, message: string, meta?: unknown): void {
    writeLog("info", scope, message, meta);
  },
  warn(scope: string, message: string, meta?: unknown): void {
    writeLog("warn", scope, message, meta);
  },
  error(scope: string, message: string, meta?: unknown): void {
    writeLog("error", scope, message, meta);
  },
  errorThrottled(
    key: string,
    scope: string,
    message: string,
    meta?: unknown,
    intervalMs = 2000
  ): void {
    const now = Date.now();
    const last = throttleMap.get(key) ?? 0;
    if (now - last < intervalMs) {
      return;
    }
    throttleMap.set(key, now);
    writeLog("error", scope, message, meta);
  },
};

export function installGlobalErrorHandlers(): void {
  if (globalHandlersInstalled || typeof window === "undefined") {
    return;
  }
  globalHandlersInstalled = true;

  window.addEventListener("error", (event) => {
    const location = event.filename
      ? ` (${event.filename}:${event.lineno}:${event.colno})`
      : "";
    logger.error(
      "window",
      `Uncaught error${location}: ${event.message}`,
      event.error
    );
  });

  window.addEventListener("unhandledrejection", (event) => {
    logger.error("window", "Unhandled promise rejection", event.reason);
  });
}
