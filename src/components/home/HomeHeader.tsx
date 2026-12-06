import { AlertCircle, History, RefreshCw, Settings } from "lucide-react";
import { formatShortFingerprint } from "../../api/types";

interface HomeHeaderProps {
  count: number;
  hasError: boolean;
  isRescanning: boolean;
  fingerprint?: string | null;
  onRescan: () => void;
  onOpenHistory: () => void;
  onOpenSettings: () => void;
}

export function HomeHeader({
  count,
  hasError,
  isRescanning,
  fingerprint,
  onRescan,
  onOpenHistory,
  onOpenSettings,
}: HomeHeaderProps) {
  let label: string;
  let pillClasses: string;

  if (hasError) {
    label = "Discovery stopped";
    pillClasses = "bg-danger/14 text-danger";
  } else if (count === 0) {
    label = "Scanning your network";
    pillClasses = "bg-primary/14 text-primary";
  } else {
    label = `${count} device${count === 1 ? "" : "s"} found`;
    pillClasses = "bg-success/14 text-success";
  }

  return (
    <header className="px-5 pt-5 pb-3">
      <div className="flex items-start justify-between gap-3">
        <div>
          <h1 className="m-0 text-[30px] leading-[1.15] font-bold tracking-[-0.02em] text-text-primary">
            Devices
          </h1>
          <p className="mt-1 mb-0 text-sm text-text-muted">
            Pick a computer to control
          </p>
        </div>
        <div className="flex shrink-0 items-center gap-2">
          <button
            type="button"
            className="inline-flex h-[46px] w-[46px] shrink-0 cursor-pointer items-center justify-center rounded-[14px] bg-surface-high text-text-primary transition duration-150 hover:bg-[#2b2b31] active:scale-[0.97]"
            title="Download history"
            aria-label="Download history"
            onClick={onOpenHistory}
          >
            <History size={20} />
          </button>
          <button
            type="button"
            className="inline-flex h-[46px] w-[46px] shrink-0 cursor-pointer items-center justify-center rounded-[14px] bg-surface-high text-text-primary transition duration-150 hover:bg-[#2b2b31] active:scale-[0.97]"
            title="Settings"
            aria-label="Settings"
            onClick={onOpenSettings}
          >
            <Settings size={20} />
          </button>
          <button
            type="button"
            className="inline-flex h-[46px] w-[46px] shrink-0 cursor-pointer items-center justify-center rounded-[14px] bg-surface-high text-text-primary transition duration-150 hover:bg-[#2b2b31] active:scale-[0.97]"
            title="Rescan"
            aria-label="Rescan"
            onClick={onRescan}
          >
            <RefreshCw
              size={20}
              className={isRescanning ? "animate-spin" : undefined}
            />
          </button>
        </div>
      </div>

      <div className="mt-4 flex flex-wrap items-center gap-2">
        <div
          className={`inline-flex items-center gap-2 rounded-full px-3 py-2 text-[13px] font-semibold ${pillClasses}`}
          key={label}
        >
          {hasError ? (
            <AlertCircle size={15} />
          ) : count === 0 ? (
            <span
              className="h-3 w-3 animate-spin rounded-full border-2 border-current border-r-transparent"
              aria-hidden="true"
            />
          ) : (
            <span
              className="h-2 w-2 rounded-full bg-current"
              aria-hidden="true"
            />
          )}
          <span>{label}</span>
        </div>

        {fingerprint && (
          <div
            className="inline-flex items-center rounded-full bg-surface-high px-3 py-2 font-mono text-[12px] font-medium text-text-muted"
            title={fingerprint}
          >
            ID {formatShortFingerprint(fingerprint)}
          </div>
        )}
      </div>
    </header>
  );
}
