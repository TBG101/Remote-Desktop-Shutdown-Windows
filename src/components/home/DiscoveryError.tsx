import { RefreshCw, WifiOff } from "lucide-react";

interface DiscoveryErrorProps {
  onRetry: () => void;
}

export function DiscoveryError({ onRetry }: DiscoveryErrorProps) {
  return (
    <div className="flex flex-1 flex-col items-center justify-center px-9 pb-10 text-center">
      <div className="flex h-[88px] w-[88px] items-center justify-center rounded-full bg-danger/14 text-danger">
        <WifiOff size={40} />
      </div>
      <h2 className="mt-5 mb-1.5 text-[17px] font-semibold text-text-primary">
        Something went wrong
      </h2>
      <p className="mt-0 mb-5 text-sm leading-[1.4] text-text-muted">
        Device discovery failed. Check your network connection and try again.
      </p>
      <button
        type="button"
        className="inline-flex cursor-pointer items-center gap-2 rounded-full bg-primary px-[18px] py-2.5 text-sm font-semibold text-[#1c1b1f] active:scale-[0.97]"
        onClick={onRetry}
      >
        <RefreshCw size={16} />
        <span>Try again</span>
      </button>
    </div>
  );
}
