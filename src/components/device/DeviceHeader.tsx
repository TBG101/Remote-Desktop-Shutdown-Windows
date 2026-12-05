import {
  ChevronLeft,
  Keyboard,
  Power,
  RotateCcw,
  Upload,
} from "lucide-react";

interface DeviceHeaderProps {
  address: string;
  keyboardOpen: boolean;
  canSendFiles: boolean;
  mobileHost?: boolean;
  onBack: () => void;
  onToggleKeyboard: () => void;
  onSendFiles: () => void;
  onReboot: () => void;
  onShutdown: () => void;
}

const ICON_BTN_BASE =
  "inline-flex h-[46px] w-[46px] shrink-0 cursor-pointer items-center justify-center rounded-[14px] transition duration-150 active:scale-[0.97]";

export function DeviceHeader({
  address,
  keyboardOpen,
  canSendFiles,
  mobileHost = false,
  onBack,
  onToggleKeyboard,
  onSendFiles,
  onReboot,
  onShutdown,
}: DeviceHeaderProps) {
  return (
    <header className="flex items-center gap-2">
      <button
        type="button"
        className={`${ICON_BTN_BASE} bg-surface-high text-text-primary hover:bg-[#2b2b31]`}
        title="Back"
        aria-label="Back"
        onClick={onBack}
      >
        <ChevronLeft size={22} />
      </button>

      <div className="flex min-w-0 flex-1 items-center gap-2 pl-1">
        <span
          className="h-2 w-2 shrink-0 rounded-full bg-success"
          aria-hidden="true"
        />
        <span className="truncate text-base font-semibold text-text-primary">
          {address}
        </span>
      </div>

      {!mobileHost && (
        <>
          <button
            type="button"
            className={`${ICON_BTN_BASE} ${
              keyboardOpen
                ? "bg-success/14 text-success"
                : "bg-surface-high text-text-primary hover:bg-[#2b2b31]"
            }`}
            title={keyboardOpen ? "Hide keyboard" : "Show keyboard"}
            aria-label={keyboardOpen ? "Hide keyboard" : "Show keyboard"}
            onClick={onToggleKeyboard}
          >
            <Keyboard size={20} />
          </button>

          {canSendFiles && (
            <button
              type="button"
              className={`${ICON_BTN_BASE} bg-surface-high text-text-primary hover:bg-[#2b2b31]`}
              title="Send files"
              aria-label="Send files"
              onClick={onSendFiles}
            >
              <Upload size={20} />
            </button>
          )}

          <button
            type="button"
            className={`${ICON_BTN_BASE} bg-warning/14 text-warning`}
            title="Reboot"
            aria-label="Reboot"
            onClick={onReboot}
          >
            <RotateCcw size={20} />
          </button>

          <button
            type="button"
            className={`${ICON_BTN_BASE} bg-danger/14 text-danger`}
            title="Shut down"
            aria-label="Shut down"
            onClick={onShutdown}
          >
            <Power size={20} />
          </button>
        </>
      )}
    </header>
  );
}
