import type { TransferProgress } from "../../api/types";

interface TransferProgressDialogProps {
  progress: TransferProgress | null;
  onCancel: () => void;
  onClose: () => void;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  }
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function TransferProgressDialog({
  progress,
  onCancel,
  onClose,
}: TransferProgressDialogProps) {
  if (!progress) return null;

  const isFinished =
    progress.status === "completed" ||
    progress.status === "canceled" ||
    progress.status === "error";

  let title: string;
  switch (progress.status) {
    case "preparing":
      title = "Preparing transfer...";
      break;
    case "uploading":
      title = `Sending (${progress.completedFiles + 1}/${progress.totalFiles})`;
      break;
    case "completed":
      title = "Transfer complete";
      break;
    case "canceled":
      title = "Transfer canceled";
      break;
    case "error":
      title = "Transfer failed";
      break;
  }

  const pct =
    progress.totalBytes > 0
      ? Math.min(100, Math.max(0, (progress.bytesSent / progress.totalBytes) * 100))
      : 0;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-5 backdrop-blur-xs"
      role="dialog"
      aria-modal="true"
    >
      <div className="w-full max-w-[340px] rounded-3xl border border-border bg-surface px-5 pt-[22px] pb-[18px] text-left">
        <h3 className="mt-0 mb-3.5 text-[19px] font-semibold text-text-primary">
          {title}
        </h3>

        {progress.currentFileName && (
          <div className="mb-3 truncate text-sm font-medium text-text-primary">
            {progress.currentFileName}
          </div>
        )}

        <div className="h-[5px] w-full overflow-hidden rounded-full bg-white/12">
          <div
            className={`h-full rounded-full transition-[width] duration-120 ${
              progress.status === "error" ? "bg-danger" : "bg-success"
            } ${
              progress.status === "preparing"
                ? "w-[40%] animate-indeterminate"
                : ""
            }`}
            style={
              progress.status === "preparing"
                ? undefined
                : { width: `${pct}%` }
            }
          />
        </div>

        <div className="mt-2 text-xs text-text-secondary">
          {formatBytes(progress.bytesSent)} / {formatBytes(progress.totalBytes)}
        </div>

        {progress.errorMessage && (
          <div className="mt-2 text-xs break-words text-danger">
            {progress.errorMessage}
          </div>
        )}

        <div className="mt-4 flex justify-end gap-2.5">
          {!isFinished ? (
            <button
              type="button"
              className="cursor-pointer rounded-full px-[18px] py-2.5 text-sm font-semibold text-primary active:scale-[0.97]"
              onClick={onCancel}
            >
              Cancel
            </button>
          ) : (
            <button
              type="button"
              className="cursor-pointer rounded-full bg-primary px-[18px] py-2.5 text-sm font-semibold text-[#1c1b1f] active:scale-[0.97]"
              onClick={onClose}
            >
              Done
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
