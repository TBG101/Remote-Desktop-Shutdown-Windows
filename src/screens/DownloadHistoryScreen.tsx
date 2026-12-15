import { useCallback, useEffect, useState } from "react";
import {
  ChevronLeft,
  Download,
  File as FileIcon,
  FolderOpen,
  Trash2,
  X,
} from "lucide-react";
import {
  clearDownloadHistory,
  deleteDownloadHistoryEntry,
  getDownloadHistory,
  onDownloadHistoryUpdated,
  openDownloadLocation,
} from "../api/tauri";
import {
  type DownloadHistoryEntry,
  formatShortFingerprint,
} from "../api/types";
import { ConfirmDialog } from "../components/device/ConfirmDialog";
import { formatBytes, formatTimestamp } from "../utils/format";

interface DownloadHistoryScreenProps {
  onBack: () => void;
}

const ICON_BTN_BASE =
  "inline-flex h-[46px] w-[46px] shrink-0 cursor-pointer items-center justify-center rounded-[14px] transition duration-150 active:scale-[0.97]";

export function DownloadHistoryScreen({ onBack }: DownloadHistoryScreenProps) {
  const [entries, setEntries] = useState<DownloadHistoryEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [confirmClearOpen, setConfirmClearOpen] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let active = true;

    getDownloadHistory()
      .then((list) => {
        if (active) {
          setEntries(list);
          setLoading(false);
        }
      })
      .catch(() => {
        if (active) {
          setErrorMsg("Failed to load download history");
          setLoading(false);
        }
      });

    onDownloadHistoryUpdated((next) => {
      if (active) {
        setEntries(next);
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

  const handleDelete = useCallback(async (id: string) => {
    setErrorMsg(null);
    try {
      const updated = await deleteDownloadHistoryEntry(id);
      setEntries(updated);
    } catch (err) {
      setErrorMsg(String(err));
    }
  }, []);

  const handleClearConfirm = useCallback(async () => {
    setConfirmClearOpen(false);
    setErrorMsg(null);
    try {
      const updated = await clearDownloadHistory();
      setEntries(updated);
    } catch (err) {
      setErrorMsg(String(err));
    }
  }, []);

  const handleOpenLocation = useCallback(async (path: string) => {
    setErrorMsg(null);
    try {
      await openDownloadLocation(path);
    } catch (err) {
      setErrorMsg(String(err));
    }
  }, []);

  return (
    <div className="animate-screen-in absolute inset-0 z-10 flex flex-col overflow-x-hidden overflow-y-auto bg-bg pt-[env(safe-area-inset-top,0px)] pb-[env(safe-area-inset-bottom,0px)]">
      <div className="mx-auto flex w-full max-w-2xl flex-1 flex-col">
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
            Downloads
          </h1>
          <p className="mt-0.5 mb-0 text-xs text-text-muted">
            {entries.length === 0
              ? "No received files yet"
              : `${entries.length} received file${entries.length === 1 ? "" : "s"}`}
          </p>
        </div>

        {entries.length > 0 && (
          <button
            type="button"
            className={`${ICON_BTN_BASE} bg-danger/14 text-danger hover:bg-danger/22`}
            title="Clear history"
            aria-label="Clear history"
            onClick={() => setConfirmClearOpen(true)}
          >
            <Trash2 size={19} />
          </button>
        )}
      </header>

      {errorMsg && (
        <div className="mx-4 mb-2 rounded-xl border border-danger/30 bg-danger/12 px-3.5 py-2.5 text-xs text-danger">
          {errorMsg}
        </div>
      )}

      <main className="flex flex-1 flex-col px-4 pt-1 pb-6">
        {loading ? (
          <div className="flex flex-1 items-center justify-center text-sm text-text-muted">
            Loading history...
          </div>
        ) : entries.length === 0 ? (
          <div className="flex flex-1 flex-col items-center justify-center px-6 text-center">
            <div className="mb-4 flex h-16 w-16 items-center justify-center rounded-full bg-surface-high text-text-muted">
              <Download size={28} />
            </div>
            <h2 className="m-0 text-base font-semibold text-text-primary">
              No downloads yet
            </h2>
            <p className="mt-1.5 max-w-[260px] text-sm text-text-muted">
              Files sent to this device from other devices on your network will
              appear here.
            </p>
          </div>
        ) : (
          <div className="flex flex-col gap-2.5">
            {entries.map((entry, index) => {
              const senderLabel = entry.senderFingerprint
                ? `${formatShortFingerprint(entry.senderFingerprint)} · ${entry.senderAddress}`
                : entry.senderAddress;

              return (
                <div
                  key={entry.id}
                  style={{ animationDelay: `${Math.min(index * 30, 180)}ms` }}
                  className="animate-item-in flex items-center gap-3 rounded-2xl border border-border-subtle bg-surface px-3.5 py-3"
                >
                  <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-primary/14 text-primary">
                    <FileIcon size={19} />
                  </div>

                  <div className="min-w-0 flex-1">
                    <div
                      className="truncate text-sm font-semibold text-text-primary"
                      title={entry.fileName}
                    >
                      {entry.fileName}
                    </div>
                    <div className="mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-xs text-text-muted">
                      <span>{formatBytes(entry.size)}</span>
                      <span aria-hidden="true">·</span>
                      <span>{formatTimestamp(entry.timestampMs)}</span>
                    </div>
                    <div className="mt-0.5 truncate font-mono text-[11px] text-text-faint">
                      From {senderLabel}
                    </div>
                  </div>

                  <div className="flex shrink-0 items-center gap-1.5">
                    {entry.savedPath && (
                      <button
                        type="button"
                        className="inline-flex h-9 w-9 cursor-pointer items-center justify-center rounded-xl bg-surface-high text-text-secondary transition hover:bg-[#2b2b31] hover:text-text-primary active:scale-[0.95]"
                        title="Show in folder"
                        aria-label="Show in folder"
                        onClick={() => handleOpenLocation(entry.savedPath!)}
                      >
                        <FolderOpen size={16} />
                      </button>
                    )}
                    <button
                      type="button"
                      className="inline-flex h-9 w-9 cursor-pointer items-center justify-center rounded-xl bg-surface-high text-text-muted transition hover:bg-danger/14 hover:text-danger active:scale-[0.95]"
                      title="Remove from history"
                      aria-label="Remove from history"
                      onClick={() => handleDelete(entry.id)}
                    >
                      <X size={16} />
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </main>

      <ConfirmDialog
        open={confirmClearOpen}
        icon={<Trash2 size={24} />}
        title="Clear download history?"
        description="This removes all entries from your history list. Downloaded files on disk will not be deleted."
        confirmLabel="Clear"
        tone="danger"
        onCancel={() => setConfirmClearOpen(false)}
        onConfirm={handleClearConfirm}
      />
      </div>
    </div>
  );
}
