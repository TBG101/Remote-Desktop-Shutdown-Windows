import type { ReactNode } from "react";

export function SettingsSection({
  title,
  children,
}: {
  title: string;
  children: ReactNode;
}) {
  return (
    <section className="flex flex-col gap-2">
      <h2 className="m-0 px-1 text-[11px] font-semibold tracking-wider text-text-muted uppercase">
        {title}
      </h2>
      <div className="divide-y divide-border-subtle overflow-hidden rounded-2xl border border-border-subtle bg-surface">
        {children}
      </div>
    </section>
  );
}

export function SettingsToggleRow({
  title,
  description,
  checked,
  disabled = false,
  onChange,
}: {
  title: string;
  description?: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (next: boolean) => void;
}) {
  return (
    <div
      className={`flex items-center justify-between gap-3 px-4 py-3.5 ${
        disabled ? "opacity-60" : ""
      }`}
    >
      <div className="min-w-0 flex-1">
        <div className="text-sm font-medium text-text-primary">{title}</div>
        {description && (
          <div className="mt-0.5 text-xs text-text-muted">{description}</div>
        )}
      </div>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-label={title}
        disabled={disabled}
        onClick={() => {
          if (!disabled) onChange(!checked);
        }}
        className={`relative inline-flex h-7 w-12 shrink-0 items-center rounded-full border transition-colors duration-150 ${
          disabled ? "cursor-not-allowed" : "cursor-pointer"
        } ${
          checked
            ? "border-primary bg-primary"
            : "border-border bg-surface-high"
        }`}
      >
        <span
          className={`inline-block h-5 w-5 transform rounded-full transition-transform duration-150 ${
            checked
              ? "translate-x-6 bg-bg"
              : "translate-x-1 bg-text-secondary"
          }`}
        />
      </button>
    </div>
  );
}

export function SettingsSliderRow({
  title,
  description,
  value,
  min,
  max,
  step,
  formatValue,
  onChange,
}: {
  title: string;
  description?: string;
  value: number;
  min: number;
  max: number;
  step: number;
  formatValue: (val: number) => string;
  onChange: (next: number) => void;
}) {
  return (
    <div className="flex flex-col gap-2.5 px-4 py-3.5">
      <div className="flex items-center justify-between gap-3">
        <div className="min-w-0 flex-1">
          <div className="text-sm font-medium text-text-primary">{title}</div>
          {description && (
            <div className="mt-0.5 text-xs text-text-muted">{description}</div>
          )}
        </div>
        <span className="shrink-0 rounded-full bg-primary/14 px-2.5 py-0.5 font-mono text-xs font-semibold text-primary">
          {formatValue(value)}
        </span>
      </div>
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        aria-label={title}
        onChange={(e) => onChange(parseFloat(e.target.value))}
        className="h-1.5 w-full cursor-pointer appearance-none rounded-full bg-surface-high accent-primary"
      />
    </div>
  );
}

export function SettingsActionRow({
  title,
  subtitle,
  monospace = false,
  actions,
}: {
  title: string;
  subtitle?: string;
  monospace?: boolean;
  actions?: ReactNode;
}) {
  return (
    <div className="flex items-center justify-between gap-3 px-4 py-3.5">
      <div className="min-w-0 flex-1">
        <div className="text-sm font-medium text-text-primary">{title}</div>
        {subtitle && (
          <div
            className={`mt-0.5 truncate text-xs text-text-muted ${
              monospace ? "font-mono" : ""
            }`}
            title={subtitle}
          >
            {subtitle}
          </div>
        )}
      </div>
      {actions && (
        <div className="flex shrink-0 items-center gap-1.5">{actions}</div>
      )}
    </div>
  );
}
