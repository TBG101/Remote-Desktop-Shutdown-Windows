import { ChevronRight, Monitor, Smartphone } from "lucide-react";
import { formatShortFingerprint, type TwinLinkHost } from "../../api/types";

interface DeviceCardProps {
  host: TwinLinkHost;
  index: number;
  onSelect: (host: TwinLinkHost) => void;
}

function getDeviceLabel(host: TwinLinkHost): string {
  if (host.deviceType === "android") {
    return "Android";
  }
  if (host.deviceType === "ios") {
    return "iOS";
  }
  switch (host.os) {
    case "windows":
      return "Windows";
    case "linux":
      return "Linux";
    case "macos":
      return "macOS";
    default:
      return "Desktop";
  }
}

function getFallbackName(host: TwinLinkHost): string {
  switch (host.deviceType) {
    case "android":
      return "Android";
    case "ios":
      return "iOS";
    default:
      return "Desktop";
  }
}

export function DeviceCard({ host, index, onSelect }: DeviceCardProps) {
  const isMobile = host.deviceType === "android" || host.deviceType === "ios";
  const deviceLabel = getDeviceLabel(host);

  return (
    <button
      type="button"
      className="animate-item-in flex w-full cursor-pointer items-center gap-3.5 rounded-[20px] border border-border bg-surface p-4 text-left opacity-0 transition duration-150 hover:border-white/20 hover:bg-[#202026] active:scale-[0.98]"
      style={{ animationDelay: `${Math.min(index, 8) * 45}ms` }}
      onClick={() => onSelect(host)}
    >
      <div className="flex h-[52px] w-[52px] shrink-0 items-center justify-center rounded-[14px] bg-surface-high text-text-primary">
        {isMobile ? <Smartphone size={26} /> : <Monitor size={26} />}
      </div>
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2">
          <div className="truncate text-base font-semibold text-text-primary">
            {host.name || getFallbackName(host)}
          </div>
          <span className="shrink-0 rounded-md bg-surface-high px-2 py-0.5 text-[11px] font-medium text-text-muted">
            {deviceLabel}
          </span>
        </div>
        <div className="mt-1 flex items-center gap-1.5 truncate text-[13px] text-text-muted">
          <span className="truncate">{host.address}</span>
          {host.fingerprint && (
            <span
              className="shrink-0 font-mono text-[12px] text-text-faint"
              title={host.fingerprint}
            >
              · {formatShortFingerprint(host.fingerprint)}
            </span>
          )}
        </div>
      </div>
      <ChevronRight size={20} className="shrink-0 text-text-faint" />
    </button>
  );
}
