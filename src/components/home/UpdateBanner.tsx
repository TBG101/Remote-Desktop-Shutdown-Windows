import { AlertCircle, Download, RefreshCw, ShieldAlert, X } from "lucide-react";
import { useUpdater } from "../../context/UpdateContext";
import { formatBytes } from "../../utils/format";

export function UpdateBanner() {
  const {
    status,
    availableUpdate,
    progress,
    error,
    isBusy,
    isBannerVisible,
    installUpdate,
    dismissBanner,
  } = useUpdater();

  if (!isBannerVisible || !availableUpdate) {
    return null;
  }

  const totalBytes = progress?.totalBytes ?? availableUpdate.downloadSize ?? null;
  const downloadedBytes = progress?.downloadedBytes ?? 0;
  const percent =
    totalBytes && totalBytes > 0
      ? Math.min(100, Math.round((downloadedBytes / totalBytes) * 100))
      : null;

  let title = `TwinLink v${availableUpdate.version} available`;
  let subtitle = availableUpdate.downloadSize
    ? `Version ${availableUpdate.currentVersion} → ${availableUpdate.version} · ${formatBytes(availableUpdate.downloadSize)}`
    : `Update from v${availableUpdate.currentVersion} to v${availableUpdate.version}`;
  let actionLabel = "Update";

  if (status === "downloading") {
    title = `Downloading v${availableUpdate.version}...`;
    subtitle =
      totalBytes && totalBytes > 0
        ? `${formatBytes(downloadedBytes)} / ${formatBytes(totalBytes)} (${percent ?? 0}%)`
        : downloadedBytes > 0
          ? `${formatBytes(downloadedBytes)} downloaded`
          : "Starting download...";
  } else if (status === "verifying") {
    title = "Verifying download...";
    subtitle = "Checking package integrity before installing";
  } else if (status === "installing") {
    title = "Installing update...";
    subtitle = "Follow the installer prompt if requested";
  } else if (status === "permissionRequired") {
    title = "Allow app installs to continue";
    subtitle =
      error ??
      'Enable "Install unknown apps" for TwinLink, then tap Install.';
    actionLabel = "Install";
  } else if (status === "error") {
    title = `Update to v${availableUpdate.version} failed`;
    subtitle = error ?? "Something went wrong while updating";
    actionLabel = "Retry";
  }

  const Icon =
    status === "error"
      ? AlertCircle
      : status === "permissionRequired"
        ? ShieldAlert
        : status === "downloading" ||
            status === "verifying" ||
            status === "installing"
          ? RefreshCw
          : Download;

  const iconTone =
    status === "error"
      ? "bg-danger/14 text-danger"
      : status === "permissionRequired"
        ? "bg-warning/14 text-warning"
        : "bg-primary/14 text-primary";

  return (
    <div className="px-4 pt-1 pb-2">
      <div className="rounded-2xl border border-primary/25 bg-surface px-4 py-3">
        <div className="flex items-start gap-3">
          <div
            className={`mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-xl ${iconTone}`}
          >
            <Icon
              size={18}
              className={
                status === "downloading" ||
                status === "verifying" ||
                status === "installing"
                  ? "animate-spin"
                  : undefined
              }
            />
          </div>

          <div className="min-w-0 flex-1">
            <div className="text-sm font-semibold text-text-primary">
              {title}
            </div>
            <div className="mt-0.5 text-xs text-text-muted">{subtitle}</div>

            {(status === "downloading" || status === "verifying") && (
              <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-surface-high">
                <div
                  className="h-full rounded-full bg-primary transition-[width] duration-150"
                  style={{
                    width:
                      status === "verifying"
                        ? "100%"
                        : percent !== null
                          ? `${percent}%`
                          : "35%",
                  }}
                />
              </div>
            )}
          </div>

          <div className="flex shrink-0 items-center gap-1.5">
            {!isBusy && (
              <>
                <button
                  type="button"
                  onClick={() => void installUpdate()}
                  className="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-xl bg-primary px-3 text-xs font-semibold text-bg transition hover:opacity-90 active:scale-[0.97]"
                >
                  <Download size={14} />
                  <span>{actionLabel}</span>
                </button>
                <button
                  type="button"
                  onClick={dismissBanner}
                  title="Later"
                  aria-label="Dismiss update notification"
                  className="inline-flex h-9 w-9 cursor-pointer items-center justify-center rounded-xl bg-surface-high text-text-secondary transition hover:bg-[#2b2b31] hover:text-text-primary active:scale-[0.95]"
                >
                  <X size={15} />
                </button>
              </>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
