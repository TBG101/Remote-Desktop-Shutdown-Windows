import { useEffect, useState } from "react";
import {
  Check,
  ChevronLeft,
  Copy,
  Download,
  FileText,
  FolderOpen,
  RefreshCw,
  RotateCcw,
  Trash2,
} from "lucide-react";
import {
  clearDownloadHistory,
  openLogFolder,
  pickDirectory,
} from "../api/tauri";
import { ConfirmDialog } from "../components/device/ConfirmDialog";
import {
  SettingsActionRow,
  SettingsSection,
  SettingsSliderRow,
  SettingsToggleRow,
} from "../components/settings/SettingsControls";
import { useSettings } from "../context/SettingsContext";
import { useUpdater } from "../context/UpdateContext";
import { formatBytes } from "../utils/format";

interface SettingsScreenProps {
  onBack: () => void;
  onOpenLogs: () => void;
}

const ICON_BTN_BASE =
  "inline-flex h-[46px] w-[46px] shrink-0 cursor-pointer items-center justify-center rounded-[14px] transition duration-150 active:scale-[0.97]";

export function SettingsScreen({
  onBack,
  onOpenLogs,
}: SettingsScreenProps) {
  const {
    settings,
    runtimeInfo,
    loading,
    error,
    clearError,
    patchSettings,
    resetSettings,
  } = useSettings();

  const {
    status: updateStatus,
    availableUpdate,
    progress: updateProgress,
    error: updateError,
    isBusy: isUpdatingBusy,
    checkForUpdate,
    installUpdate,
  } = useUpdater();

  const isDesktop = runtimeInfo?.isDesktop ?? true;

  const [deviceNameDraft, setDeviceNameDraft] = useState(
    settings.deviceName ?? ""
  );
  const [copiedFingerprint, setCopiedFingerprint] = useState(false);
  const [confirmResetOpen, setConfirmResetOpen] = useState(false);
  const [confirmClearHistoryOpen, setConfirmClearHistoryOpen] = useState(false);
  const [actionMessage, setActionMessage] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  useEffect(() => {
    setDeviceNameDraft(settings.deviceName ?? "");
  }, [settings.deviceName]);

  const commitDeviceName = async () => {
    const trimmed = deviceNameDraft.trim();
    const normalized = trimmed.length > 0 ? trimmed : null;
    if (normalized === settings.deviceName) return;
    await patchSettings({ deviceName: normalized }, { immediate: true });
  };

  const handlePickFolder = async () => {
    setActionError(null);
    try {
      const folder = await pickDirectory();
      if (folder) {
        await patchSettings({ downloadDir: folder }, { immediate: true });
      }
    } catch (err) {
      setActionError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleCopyFingerprint = async () => {
    if (!runtimeInfo?.fingerprint) return;
    try {
      await navigator.clipboard.writeText(runtimeInfo.fingerprint);
      setCopiedFingerprint(true);
      window.setTimeout(() => setCopiedFingerprint(false), 1600);
    } catch {
      setActionError("Could not copy fingerprint to clipboard");
    }
  };

  const handleOpenLogFolder = async () => {
    setActionError(null);
    try {
      await openLogFolder();
    } catch (err) {
      setActionError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleClearHistory = async () => {
    setConfirmClearHistoryOpen(false);
    setActionError(null);
    try {
      await clearDownloadHistory();
      setActionMessage("Download history cleared");
      window.setTimeout(() => setActionMessage(null), 2000);
    } catch (err) {
      setActionError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleResetAll = async () => {
    setConfirmResetOpen(false);
    setActionError(null);
    clearError();
    await resetSettings();
    setActionMessage("Settings restored to defaults");
    window.setTimeout(() => setActionMessage(null), 2000);
  };

  const displayError = actionError ?? error;
  const effectiveDownloadDir =
    settings.downloadDir ?? runtimeInfo?.defaultDownloadDir ?? "Default folder";

  const isDev = Boolean(runtimeInfo?.isDev);
  const currentVersion = runtimeInfo?.appVersion ?? "2.0.0";

  let updateSubtitle = `Current version v${currentVersion}`;
  let updateButtonLabel = "Check";
  let updateAction: () => void = () => void checkForUpdate({ silent: false });
  let showDownloadIcon = false;

  if (isDev) {
    updateSubtitle = `Disabled in development builds (v${currentVersion})`;
  } else if (updateStatus === "checking") {
    updateSubtitle = "Checking for updates...";
    updateButtonLabel = "Checking";
  } else if (updateStatus === "downloading") {
    const total = updateProgress?.totalBytes ?? availableUpdate?.downloadSize;
    const downloaded = updateProgress?.downloadedBytes ?? 0;
    if (total && total > 0) {
      const pct = Math.min(100, Math.round((downloaded / total) * 100));
      updateSubtitle = `Downloading v${availableUpdate?.version ?? ""} (${pct}% · ${formatBytes(downloaded)} / ${formatBytes(total)})`;
    } else {
      updateSubtitle = `Downloading v${availableUpdate?.version ?? ""}...`;
    }
    updateButtonLabel = "Downloading";
  } else if (updateStatus === "verifying") {
    updateSubtitle = "Verifying package integrity...";
    updateButtonLabel = "Verifying";
  } else if (updateStatus === "installing") {
    updateSubtitle = "Installing update...";
    updateButtonLabel = "Installing";
  } else if (updateStatus === "permissionRequired") {
    updateSubtitle =
      updateError ??
      'Permission needed — allow "Install unknown apps" and tap Install';
    updateButtonLabel = "Install";
    updateAction = () => void installUpdate();
    showDownloadIcon = true;
  } else if (updateStatus === "available" && availableUpdate) {
    updateSubtitle = availableUpdate.downloadSize
      ? `Version ${availableUpdate.version} available (${formatBytes(availableUpdate.downloadSize)})`
      : `Version ${availableUpdate.version} available`;
    updateButtonLabel = "Update";
    updateAction = () => void installUpdate();
    showDownloadIcon = true;
  } else if (updateStatus === "upToDate") {
    updateSubtitle = `You're up to date (v${currentVersion})`;
  } else if (updateStatus === "error") {
    updateSubtitle = updateError ?? "Update check failed";
    if (availableUpdate) {
      updateButtonLabel = "Retry";
      updateAction = () => void installUpdate();
      showDownloadIcon = true;
    }
  }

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
            Settings
          </h1>
          <p className="mt-0.5 mb-0 text-xs text-text-muted">
            Controls, transfers, and host preferences
          </p>
        </div>
      </header>

      {displayError && (
        <div className="mx-4 mb-2 rounded-xl border border-danger/30 bg-danger/12 px-3.5 py-2.5 text-xs text-danger">
          {displayError}
        </div>
      )}

      {actionMessage && (
        <div className="mx-4 mb-2 rounded-xl border border-success/30 bg-success/12 px-3.5 py-2.5 text-xs text-success">
          {actionMessage}
        </div>
      )}

      <main className="flex flex-1 flex-col gap-5 px-4 pt-1 pb-8">
        {loading ? (
          <div className="flex flex-1 items-center justify-center text-sm text-text-muted">
            Loading settings...
          </div>
        ) : (
          <>
            <SettingsSection title="Touchpad & Controls">
              <SettingsSliderRow
                title="Pointer sensitivity"
                description="Cursor speed while moving on the touchpad"
                value={settings.pointerSensitivity}
                min={0.5}
                max={3.0}
                step={0.1}
                formatValue={(v) => `${v.toFixed(1)}x`}
                onChange={(pointerSensitivity) =>
                  void patchSettings(
                    { pointerSensitivity },
                    { immediate: false }
                  )
                }
              />
              <SettingsSliderRow
                title="Scroll speed"
                description="Sensitivity for two-finger and side-strip scrolling"
                value={settings.scrollSensitivity}
                min={0.25}
                max={2.5}
                step={0.05}
                formatValue={(v) => `${v.toFixed(2)}x`}
                onChange={(scrollSensitivity) =>
                  void patchSettings(
                    { scrollSensitivity },
                    { immediate: false }
                  )
                }
              />
              <SettingsToggleRow
                title="Natural scrolling"
                description="Content moves in the same direction as your fingers"
                checked={settings.naturalScrolling}
                onChange={(naturalScrolling) =>
                  void patchSettings({ naturalScrolling })
                }
              />
              <SettingsToggleRow
                title="Show side scroll strip"
                description="Dedicated scroll bar next to the touchpad"
                checked={settings.showScrollStrip}
                onChange={(showScrollStrip) =>
                  void patchSettings({ showScrollStrip })
                }
              />
              {!isDesktop && (
                <SettingsToggleRow
                  title="Haptic feedback"
                  description="Vibrate briefly when starting a drag gesture"
                  checked={settings.hapticFeedback}
                  onChange={(hapticFeedback) =>
                    void patchSettings({ hapticFeedback })
                  }
                />
              )}
              <SettingsToggleRow
                title="Confirm shutdown & reboot"
                description="Show a confirmation prompt before power actions"
                checked={settings.confirmPowerActions}
                onChange={(confirmPowerActions) =>
                  void patchSettings({ confirmPowerActions })
                }
              />
            </SettingsSection>

            <SettingsSection title="Transfers & Downloads">
              {isDesktop && (
                <SettingsActionRow
                  title="Download folder"
                  subtitle={effectiveDownloadDir}
                  actions={
                    <>
                      {settings.downloadDir && (
                        <button
                          type="button"
                          className="inline-flex h-9 w-9 cursor-pointer items-center justify-center rounded-xl bg-surface-high text-text-secondary transition hover:bg-[#2b2b31] hover:text-text-primary active:scale-[0.95]"
                          title="Reset to default folder"
                          aria-label="Reset to default folder"
                          onClick={() =>
                            void patchSettings({ downloadDir: null })
                          }
                        >
                          <RotateCcw size={15} />
                        </button>
                      )}
                      <button
                        type="button"
                        className="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-xl bg-surface-high px-3 text-xs font-semibold text-text-primary transition hover:bg-[#2b2b31] active:scale-[0.95]"
                        onClick={handlePickFolder}
                      >
                        <FolderOpen size={15} />
                        <span>Change</span>
                      </button>
                    </>
                  }
                />
              )}
              <SettingsToggleRow
                title="Record download history"
                description="Keep a log of received files on this device"
                checked={settings.recordDownloadHistory}
                onChange={(recordDownloadHistory) =>
                  void patchSettings({ recordDownloadHistory })
                }
              />
              <SettingsActionRow
                title="Clear download history"
                subtitle="Removes history entries without deleting files"
                actions={
                  <button
                    type="button"
                    className="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-xl bg-danger/14 px-3 text-xs font-semibold text-danger transition hover:bg-danger/22 active:scale-[0.95]"
                    onClick={() => setConfirmClearHistoryOpen(true)}
                  >
                    <Trash2 size={14} />
                    <span>Clear</span>
                  </button>
                }
              />
            </SettingsSection>

            {isDesktop && (
              <SettingsSection title="System & Startup">
                <SettingsToggleRow
                  title="Launch at startup"
                  description={
                    runtimeInfo?.isDev
                      ? "Disabled in development builds"
                      : "Start TwinLink automatically when you sign in"
                  }
                  checked={runtimeInfo?.isDev ? false : settings.launchAtStartup}
                  disabled={Boolean(runtimeInfo?.isDev)}
                  onChange={(launchAtStartup) =>
                    void patchSettings({ launchAtStartup })
                  }
                />
                <SettingsToggleRow
                  title="Start minimized to tray"
                  description="Open quietly in the background on launch"
                  checked={settings.startMinimized}
                  onChange={(startMinimized) =>
                    void patchSettings({ startMinimized })
                  }
                />
                <SettingsToggleRow
                  title="Close button minimizes to tray"
                  description="Keep host services running when closing the window"
                  checked={settings.closeToTray}
                  onChange={(closeToTray) =>
                    void patchSettings({ closeToTray })
                  }
                />
              </SettingsSection>
            )}

            <SettingsSection title="Host & Security">
              <SettingsToggleRow
                title="Discoverable on LAN"
                description="Advertise this device and accept incoming connections"
                checked={settings.discoverable}
                onChange={(discoverable) =>
                  void patchSettings({ discoverable })
                }
              />
              {isDesktop && (
                <>
                  <SettingsToggleRow
                    title="Allow remote input"
                    description="Let peers control mouse, keyboard, volume, and media"
                    checked={settings.allowRemoteInput}
                    onChange={(allowRemoteInput) =>
                      void patchSettings({ allowRemoteInput })
                    }
                  />
                  <SettingsToggleRow
                    title="Allow remote shutdown & reboot"
                    description="Permit connected peers to power off or restart this PC"
                    checked={settings.allowRemotePower}
                    onChange={(allowRemotePower) =>
                      void patchSettings({ allowRemotePower })
                    }
                  />
                </>
              )}
            </SettingsSection>

            <SettingsSection title="Device & Identity">
              <div className="flex flex-col gap-2 px-4 py-3.5">
                <div className="text-sm font-medium text-text-primary">
                  Device display name
                </div>
                <div className="flex items-center gap-2">
                  <input
                    type="text"
                    value={deviceNameDraft}
                    maxLength={64}
                    placeholder={
                      runtimeInfo?.defaultDeviceName ?? "Device name"
                    }
                    onChange={(e) => setDeviceNameDraft(e.target.value)}
                    onBlur={() => void commitDeviceName()}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") {
                        e.currentTarget.blur();
                      }
                    }}
                    className="min-w-0 flex-1 rounded-xl border border-border bg-bg px-3 py-2 text-sm text-text-primary placeholder:text-text-faint focus:border-primary focus:outline-none"
                  />
                  {(deviceNameDraft.trim().length > 0 ||
                    settings.deviceName !== null) && (
                    <button
                      type="button"
                      className="inline-flex h-9 w-9 shrink-0 cursor-pointer items-center justify-center rounded-xl bg-surface-high text-text-secondary transition hover:bg-[#2b2b31] hover:text-text-primary active:scale-[0.95]"
                      title="Reset to system name"
                      aria-label="Reset to system name"
                      onClick={() => {
                        setDeviceNameDraft("");
                        void patchSettings({ deviceName: null });
                      }}
                    >
                      <RotateCcw size={15} />
                    </button>
                  )}
                </div>
                <div className="text-xs text-text-muted">
                  Shown to other devices on your network (defaults to{" "}
                  {runtimeInfo?.defaultDeviceName ?? "system hostname"}).
                </div>
              </div>

              <SettingsActionRow
                title="Device fingerprint"
                subtitle={runtimeInfo?.fingerprint ?? "Loading..."}
                monospace
                actions={
                  <button
                    type="button"
                    disabled={!runtimeInfo?.fingerprint}
                    className="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-xl bg-surface-high px-3 text-xs font-semibold text-text-primary transition hover:bg-[#2b2b31] active:scale-[0.95] disabled:opacity-50"
                    onClick={handleCopyFingerprint}
                  >
                    {copiedFingerprint ? (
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
                }
              />
            </SettingsSection>

            <SettingsSection title="Diagnostics & Logs">
              <SettingsToggleRow
                title="Verbose logging"
                description="Record detailed network, discovery, and transfer debug events"
                checked={settings.verboseLogging}
                onChange={(verboseLogging) =>
                  void patchSettings({ verboseLogging })
                }
              />
              <SettingsActionRow
                title="Application logs"
                subtitle="Inspect recent logs or copy them for troubleshooting"
                actions={
                  <>
                    {isDesktop && (
                      <button
                        type="button"
                        className="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-xl bg-surface-high px-3 text-xs font-semibold text-text-primary transition hover:bg-[#2b2b31] active:scale-[0.95]"
                        onClick={handleOpenLogFolder}
                      >
                        <FolderOpen size={14} />
                        <span>Folder</span>
                      </button>
                    )}
                    <button
                      type="button"
                      className="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-xl bg-surface-high px-3 text-xs font-semibold text-text-primary transition hover:bg-[#2b2b31] active:scale-[0.95]"
                      onClick={onOpenLogs}
                    >
                      <FileText size={14} />
                      <span>View</span>
                    </button>
                  </>
                }
              />
            </SettingsSection>

            <SettingsSection title="Updates">
              <SettingsToggleRow
                title="Check for updates automatically"
                description={
                  isDev
                    ? "Disabled in development builds"
                    : "Check GitHub Releases when TwinLink launches"
                }
                checked={isDev ? false : settings.autoCheckUpdates}
                disabled={isDev}
                onChange={(autoCheckUpdates) =>
                  void patchSettings({ autoCheckUpdates })
                }
              />
              <SettingsActionRow
                title="Software update"
                subtitle={updateSubtitle}
                actions={
                  <button
                    type="button"
                    disabled={isDev || isUpdatingBusy}
                    onClick={updateAction}
                    className={`inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-xl px-3 text-xs font-semibold transition active:scale-[0.95] disabled:cursor-not-allowed disabled:opacity-50 ${
                      showDownloadIcon
                        ? "bg-primary text-bg hover:opacity-90"
                        : "bg-surface-high text-text-primary hover:bg-[#2b2b31]"
                    }`}
                  >
                    {isUpdatingBusy ? (
                      <RefreshCw size={14} className="animate-spin" />
                    ) : showDownloadIcon ? (
                      <Download size={14} />
                    ) : (
                      <RefreshCw size={14} />
                    )}
                    <span>{updateButtonLabel}</span>
                  </button>
                }
              />
            </SettingsSection>

            <SettingsSection title="About & Reset">
              <SettingsActionRow
                title={runtimeInfo?.isDev ? "TwinLink (Dev)" : "TwinLink"}
                subtitle={`Version ${runtimeInfo?.appVersion ?? "2.0.0"} · ${
                  runtimeInfo?.platform ?? "unknown"
                } · HTTP/3 (QUIC) + mTLS`}
              />
              <SettingsActionRow
                title="Reset all settings"
                subtitle="Restore every option on this page to its default"
                actions={
                  <button
                    type="button"
                    className="inline-flex h-9 cursor-pointer items-center gap-1.5 rounded-xl bg-danger/14 px-3 text-xs font-semibold text-danger transition hover:bg-danger/22 active:scale-[0.95]"
                    onClick={() => setConfirmResetOpen(true)}
                  >
                    <RotateCcw size={14} />
                    <span>Reset</span>
                  </button>
                }
              />
            </SettingsSection>
          </>
        )}
      </main>

      <ConfirmDialog
        open={confirmClearHistoryOpen}
        icon={<Trash2 size={24} />}
        title="Clear download history?"
        description="This removes all entries from your history list. Downloaded files on disk will not be deleted."
        confirmLabel="Clear"
        tone="danger"
        onCancel={() => setConfirmClearHistoryOpen(false)}
        onConfirm={handleClearHistory}
      />

      <ConfirmDialog
        open={confirmResetOpen}
        icon={<RotateCcw size={24} />}
        title="Reset all settings?"
        description="All preferences will be restored to their default values."
        confirmLabel="Reset"
        tone="danger"
        onCancel={() => setConfirmResetOpen(false)}
        onConfirm={handleResetAll}
      />
      </div>
    </div>
  );
}
