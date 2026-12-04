import type { ReactNode } from "react";

interface ConfirmDialogProps {
  open: boolean;
  icon: ReactNode;
  title: string;
  description: string;
  confirmLabel: string;
  tone: "danger" | "warning";
  onCancel: () => void;
  onConfirm: () => void;
}

export function ConfirmDialog({
  open,
  icon,
  title,
  description,
  confirmLabel,
  tone,
  onCancel,
  onConfirm,
}: ConfirmDialogProps) {
  if (!open) return null;

  const iconClasses =
    tone === "danger"
      ? "bg-danger/14 text-danger"
      : "bg-warning/14 text-warning";

  const confirmClasses =
    tone === "danger"
      ? "bg-danger text-text-primary"
      : "bg-warning text-bg";

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-5 backdrop-blur-xs"
      role="dialog"
      aria-modal="true"
    >
      <div className="w-full max-w-[340px] rounded-3xl border border-border bg-surface px-5 pt-[22px] pb-[18px] text-center">
        <div
          className={`mx-auto mb-3 flex h-[52px] w-[52px] items-center justify-center rounded-full ${iconClasses}`}
        >
          {icon}
        </div>
        <h3 className="m-0 text-[19px] font-semibold text-text-primary">
          {title}
        </h3>
        <p className="mt-2 mb-5 text-sm text-text-secondary">{description}</p>
        <div className="flex justify-evenly gap-2.5">
          <button
            type="button"
            className="cursor-pointer rounded-full px-[18px] py-2.5 text-sm font-semibold text-primary active:scale-[0.97]"
            onClick={onCancel}
          >
            Cancel
          </button>
          <button
            type="button"
            className={`cursor-pointer rounded-full px-[18px] py-2.5 text-sm font-semibold active:scale-[0.97] ${confirmClasses}`}
            onClick={onConfirm}
          >
            {confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}
