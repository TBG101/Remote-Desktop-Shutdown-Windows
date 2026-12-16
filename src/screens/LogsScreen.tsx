import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Check,
  ChevronLeft,
  Copy,
  FileText,
  FolderOpen,
  RefreshCw,
  Trash2,
} from "lucide-react";
import { clearLogs, getRecentLogs, openLogFolder } from "../api/tauri";
import type { LogSnapshot } from "../api/types";
import { ConfirmDialog } from "../components/device/ConfirmDialog";
import { useSettings } from "../context/SettingsContext";
import { formatBytes } from "../utils/format";
import { logger } from "../utils/logger";

type LogFilter = "all" | "warn" | "error";

interface LogsScreenProps {
  onBack: () => void;
}

const ICON_BTN_BASE =
  "inline-flex h-[46px] w-[46px] shrink-0 cursor-pointer items-center justify-center rounded-[14px] transition duration-150 active:scale-[0.97]";

function detectLineLevel(line: string): "error" | "warn" | "debug" | "info" {
  if (line.includes("[ERROR]") || /\bERROR\b/.test(line)) return "error";
  if (line.includes("[WARN]") || /\bWARN\b/.test(line)) return "warn";
  if (line.includes("[DEBUG]") || line.includes("[TRACE]") || /\bDEBUG\b/.test(line)) {
    return "debug";
  }
  return "info";
}

function lineColorClass(line: string): string {
  switch (detectLineLevel(line)) {
    case "error":
      return "text-danger";
    case "warn":
      return "text-warning";
    case "debug":
      return "text-text-muted";
    default:
      return "text-text-primary";
  }
}

export function LogsScreen({ onBack }: LogsScreenProps) {
  const { runtimeInfo } = useSettings();
  const isDesktop = runtimeInfo?.isDesktop ?? true;

  const [snapshot, setSnapshot] = useState<LogSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [refreshing, setRefreshing] = useState(false);
  const [filter, setFilter] = useState<LogFilter>("all");
  const [copied, setCopied] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [confirmClearOpen, setConfirmClearOpen] = useState(false);

  const listRef = useRef<HTMLDivElement | null>(null);
  const initialScrollDone = useRef(false);

  const loadLogs = useCallback(async (isRefresh = false) => {
    if (isRefresh) {
      setRefreshing(true);
    }
    setErrorMsg(null);
    try {
      const next = await getRecentLogs(500);
      setSnapshot(next);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      logger.warn("logs", "Failed to load application logs", err);
      setErrorMsg(message);
    } finally {
      setLoading(false);
      setRefreshing(false);
    }
  }, []);

  useEffect(() => {
    void loadLogs(false);
  }, [loadLogs]);

  const filteredLines = useMemo(() => {
    const lines = snapshot?.lines ?? [];
    if (filter === "all") return lines;
    return lines.filter((line) => {
      const level = detectLineLevel(line);
      if (filter === "error") return level === "error";
      return level === "error" || level === "warn";
    });
  }, [snapshot, filter]);

  useEffect(() => {
    if (!loading && !initialScrollDone.current && listRef.current) {
      listRef.current.scrollTop = listRef.current.scrollHeight;
      initialScrollDone.current = true;
    }
  }, [loading, filteredLines.length]);

  const handleCopy = useCallback(async () => {
    if (filteredLines.length === 0) return;
    try {
      await navigator.clipboard.writeText(filteredLines.join("\n"));
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1600);
    } catch {
      setErrorMsg("Could not copy logs to clipboard");
    }
  }, [filteredLines]);

  const handleOpenFolder = useCallback(async () => {
    setErrorMsg(null);
    try {
      await openLogFolder();
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    }
  }, []);

  const handleClearConfirm = useCallback(async () => {
    setConfirmClearOpen(false);
    setErrorMsg(null);
    try {
      await clearLogs();
      initialScrollDone.current = false;
      await loadLogs(true);
    } catch (err) {
      setErrorMsg(err instanceof Error ? err.message : String(err));
    }
  }, [loadLogs]);

  const subtitle = snapshot
    ? `${filteredLines.length} line${filteredLines.length === 1 ? "" : "s"} · ${formatBytes(snapshot.totalBytes)}${
        snapshot.truncated ? " (tail)" : ""
      }`
    : "Loading recent log entries...";

  return (
    <div className="animate-screen-in absolute inset-0 z-10 flex flex-col overflow-hidden bg-bg pt-[env(safe-area-inset-top,0px)] pb-[env(safe-area-inset-bottom,0px)]">
      <header className="flex items-center gap-3 px-4 pt-4 pb-3">
        <button
          type="button"
          className={`${ICON_BTN_BASE} bg-surface-high text-text-primary hover:bg-[#2b2b31]`}
          title="Back"
          aria-label="Back"
          onClick={onBack}
        >
          <ChevronLeft size={22} />
        </button>

        <div className="min-w-0 flex-1">
          <h1 className="m-0 text-[22px] leading-tight font-bold tracking-[-0.01em] text-text-primary">
            Logs
          </h1>
          <p className="mt-0.5 mb-0 truncate text-xs text-text-muted">
            {subtitle}
          </p>
        </div>

        <button
          type="button"
          className={`${ICON_BTN_BASE} bg-surface-high text-text-primary hover:bg-[#2b2b31]`}
          title="Refresh logs"
          aria-label="Refresh logs"
          onClick={() => void loadLogs(true)}
        >
          <RefreshCw size={18} className={refreshing ? "animate-spin" : ""} />
        </button>
      </header>

      <div className="flex flex-wrap items-center justify-between gap-2 px-4 pb-3">
        <div className="inline-flex rounded-xl border border-border-subtle bg-surface p-0.5">
          {(
            [
              { id: "all", label: "All" },
              { id: "warn", label: "Warn+" },
              { id: "error", label: "Errors" },
            ] as const
          ).map((item) => {
            const active = filter === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setFilter(item.id)}
                className={`cursor-pointer rounded-[10px] px-3 py-1.5 text-xs font-semibold transition ${
                  active
                    ? "bg-primary-container text-on-primary-container"
                    : "text-text-secondary hover:text-text-primary"
                }`}
              >
                {item.label}
              </button>
            );
          })}
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            disabled={filteredLines.length === 0}
            className="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-xl bg-surface-high px-3 text-xs font-semibold text-text-primary transition hover:bg-[#2b2b31] active:scale-[0.95] disabled:cursor-not-allowed disabled:opacity-45"
            onClick={handleCopy}
          >
            {copied ? (
              <>
                <Check size={14} className="text-success" />
                <span className="text-success">Copied</span>
              </>
            ) : (
              <>
                <Copy size={14} />
                <span>Copy</span>
              </>
            )}
          </button>

          {isDesktop && (
            <button
              type="button"
              className="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-xl bg-surface-high px-3 text-xs font-semibold text-text-primary transition hover:bg-[#2b2b31] active:scale-[0.95]"
              title="Open logs folder"
              aria-label="Open logs folder"
              onClick={handleOpenFolder}
            >
              <FolderOpen size={14} />
              <span>Folder</span>
            </button>
          )}

          <button
            type="button"
            className="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-xl bg-danger/14 px-3 text-xs font-semibold text-danger transition hover:bg-danger/22 active:scale-[0.95]"
            onClick={() => setConfirmClearOpen(true)}
          >
            <Trash2 size={14} />
            <span>Clear</span>
          </button>
        </div>
      </div>

      {errorMsg && (
        <div className="mx-4 mb-2 rounded-xl border border-danger/30 bg-danger/12 px-3.5 py-2.5 text-xs text-danger">
          {errorMsg}
        </div>
      )}

      <main className="flex min-h-0 flex-1 flex-col px-4 pb-4">
        {loading ? (
          <div className="flex flex-1 items-center justify-center text-sm text-text-muted">
            Loading logs...
          </div>
        ) : filteredLines.length === 0 ? (
          <div className="flex flex-1 flex-col items-center justify-center px-6 text-center">
            <div className="mb-3 flex h-14 w-14 items-center justify-center rounded-2xl bg-surface text-text-faint">
              <FileText size={26} />
            </div>
            <h2 className="m-0 text-base font-semibold text-text-primary">
              No matching log entries
            </h2>
            <p className="mt-1.5 max-w-[260px] text-xs leading-relaxed text-text-muted">
              {filter === "all"
                ? "Application logs will appear here as activity occurs."
                : "Try switching the filter to All to see informational logs."}
            </p>
          </div>
        ) : (
          <div
            ref={listRef}
            className="min-h-0 flex-1 overflow-auto rounded-2xl border border-border-subtle bg-surface p-3 font-mono text-[11px] leading-relaxed select-text"
          >
            {filteredLines.map((line, index) => (
              <div
                key={index}
                className={`break-all whitespace-pre-wrap ${lineColorClass(line)}`}
              >
                {line}
              </div>
            ))}
          </div>
        )}
      </main>

      <ConfirmDialog
        open={confirmClearOpen}
        icon={<Trash2 size={24} />}
        title="Clear application logs?"
        description="This will empty the active log file and remove rotated log archives."
        confirmLabel="Clear"
        tone="danger"
        onCancel={() => setConfirmClearOpen(false)}
        onConfirm={handleClearConfirm}
      />
    </div>
  );
}
