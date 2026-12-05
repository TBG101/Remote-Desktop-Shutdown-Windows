import { Upload } from "lucide-react";

interface UploadOnlyPanelProps {
  hostName: string;
  canSendFiles: boolean;
  onSendFiles: () => void;
}

export function UploadOnlyPanel({
  hostName,
  canSendFiles,
  onSendFiles,
}: UploadOnlyPanelProps) {
  return (
    <div className="flex min-h-0 flex-1 items-center justify-center px-2">
      <div className="w-full max-w-[360px] rounded-3xl border border-border bg-surface p-6 text-center">
        <div className="mx-auto mb-4 flex h-14 w-14 items-center justify-center rounded-2xl bg-primary-container text-on-primary-container">
          <Upload size={26} />
        </div>

        <h2 className="m-0 text-lg font-semibold text-text-primary">
          Send files to {hostName}
        </h2>

        <p className="mt-2 mb-0 text-sm text-text-secondary">
          {canSendFiles
            ? "Choose one or more files from this device to transfer."
            : "File transfer is unavailable on this device."}
        </p>

        <button
          type="button"
          disabled={!canSendFiles}
          onClick={onSendFiles}
          className="mt-5 inline-flex w-full cursor-pointer items-center justify-center gap-2 rounded-2xl bg-primary px-5 py-3.5 text-sm font-semibold text-[#1c1b1f] transition duration-150 active:scale-[0.98] disabled:cursor-not-allowed disabled:opacity-45"
        >
          <Upload size={18} />
          <span>Send files</span>
        </button>
      </div>
    </div>
  );
}
