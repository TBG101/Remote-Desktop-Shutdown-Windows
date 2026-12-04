import { ChevronRight, Monitor } from "lucide-react";
import type { RdeskHost } from "../../api/types";

interface DeviceCardProps {
  host: RdeskHost;
  index: number;
  onSelect: (host: RdeskHost) => void;
}

export function DeviceCard({ host, index, onSelect }: DeviceCardProps) {
  return (
    <button
      type="button"
      className="animate-item-in flex w-full cursor-pointer items-center gap-3.5 rounded-[20px] border border-border bg-surface p-4 text-left opacity-0 transition duration-150 hover:border-white/20 hover:bg-[#202026] active:scale-[0.98]"
      style={{ animationDelay: `${Math.min(index, 8) * 45}ms` }}
      onClick={() => onSelect(host)}
    >
      <div className="flex h-[52px] w-[52px] shrink-0 items-center justify-center rounded-[14px] bg-surface-high text-text-primary">
        <Monitor size={26} />
      </div>
      <div className="min-w-0 flex-1">
        <div className="truncate text-base font-semibold text-text-primary">
          {host.name || "Desktop"}
        </div>
        <div className="mt-1 truncate text-[13px] text-text-muted">
          {host.address}
        </div>
      </div>
      <ChevronRight size={20} className="shrink-0 text-text-faint" />
    </button>
  );
}
