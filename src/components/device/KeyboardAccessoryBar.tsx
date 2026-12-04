import { useState } from "react";
import {
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  ChevronDown,
} from "lucide-react";
import { KeyModifier, RemoteKey } from "../../api/types";

interface KeyboardAccessoryBarProps {
  activeModifiers: Set<KeyModifier>;
  onToggleModifier: (modifier: KeyModifier) => void;
  onKey: (key: RemoteKey) => void;
  onClose: () => void;
}

const FN_KEYS: { label: string; key: RemoteKey }[] = [
  { label: "F1", key: RemoteKey.F1 },
  { label: "F2", key: RemoteKey.F2 },
  { label: "F3", key: RemoteKey.F3 },
  { label: "F4", key: RemoteKey.F4 },
  { label: "F5", key: RemoteKey.F5 },
  { label: "F6", key: RemoteKey.F6 },
  { label: "F7", key: RemoteKey.F7 },
  { label: "F8", key: RemoteKey.F8 },
  { label: "F9", key: RemoteKey.F9 },
  { label: "F10", key: RemoteKey.F10 },
  { label: "F11", key: RemoteKey.F11 },
  { label: "F12", key: RemoteKey.F12 },
  { label: "Home", key: RemoteKey.Home },
  { label: "End", key: RemoteKey.End },
  { label: "PgUp", key: RemoteKey.PageUp },
  { label: "PgDn", key: RemoteKey.PageDown },
  { label: "Caps", key: RemoteKey.CapsLock },
];

const CHIP_BASE =
  "inline-flex h-full min-w-[38px] shrink-0 cursor-pointer items-center justify-center rounded-lg border px-2.5 text-xs font-semibold active:scale-[0.97]";
const CHIP_DEFAULT = `${CHIP_BASE} border-border-subtle bg-surface-high text-text-primary`;
const CHIP_ACTIVE = `${CHIP_BASE} min-w-[42px] border-success/70 bg-success/20 text-success`;
const CHIP_MOD_IDLE = `${CHIP_BASE} min-w-[42px] border-border-subtle bg-surface-high text-text-primary`;

export function KeyboardAccessoryBar({
  activeModifiers,
  onToggleModifier,
  onKey,
  onClose,
}: KeyboardAccessoryBarProps) {
  const [showFnRow, setShowFnRow] = useState(false);

  return (
    <div className="flex flex-col gap-1.5 rounded-[14px] border border-border-subtle bg-surface p-1.5">
      {showFnRow && (
        <div className="flex h-[34px] gap-1.5 overflow-x-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden">
          {FN_KEYS.map(({ label, key }) => (
            <button
              key={label}
              type="button"
              className={CHIP_DEFAULT}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => onKey(key)}
            >
              {label}
            </button>
          ))}
        </div>
      )}

      <div className="flex h-9 gap-1.5 overflow-x-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden">
        <button
          type="button"
          className={CHIP_DEFAULT}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => onKey(RemoteKey.Escape)}
        >
          Esc
        </button>
        <button
          type="button"
          className={CHIP_DEFAULT}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => onKey(RemoteKey.Tab)}
        >
          Tab
        </button>

        {(
          [
            ["Ctrl", KeyModifier.Ctrl],
            ["Alt", KeyModifier.Alt],
            ["Shift", KeyModifier.Shift],
            ["Win", KeyModifier.Meta],
          ] as const
        ).map(([label, mod]) => {
          const active = activeModifiers.has(mod);
          return (
            <button
              key={label}
              type="button"
              className={active ? CHIP_ACTIVE : CHIP_MOD_IDLE}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => onToggleModifier(mod)}
            >
              {label}
            </button>
          );
        })}

        <button
          type="button"
          className={CHIP_DEFAULT}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => onKey(RemoteKey.Delete)}
        >
          Del
        </button>
        <button
          type="button"
          className={CHIP_DEFAULT}
          aria-label="Left arrow"
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => onKey(RemoteKey.Left)}
        >
          <ArrowLeft size={16} />
        </button>
        <button
          type="button"
          className={CHIP_DEFAULT}
          aria-label="Up arrow"
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => onKey(RemoteKey.Up)}
        >
          <ArrowUp size={16} />
        </button>
        <button
          type="button"
          className={CHIP_DEFAULT}
          aria-label="Down arrow"
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => onKey(RemoteKey.Down)}
        >
          <ArrowDown size={16} />
        </button>
        <button
          type="button"
          className={CHIP_DEFAULT}
          aria-label="Right arrow"
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => onKey(RemoteKey.Right)}
        >
          <ArrowRight size={16} />
        </button>
        <button
          type="button"
          className={showFnRow ? CHIP_ACTIVE : CHIP_MOD_IDLE}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => setShowFnRow((v) => !v)}
        >
          Fn
        </button>
        <button
          type="button"
          className={CHIP_DEFAULT}
          aria-label="Close keyboard"
          onMouseDown={(e) => e.preventDefault()}
          onClick={onClose}
        >
          <ChevronDown size={16} />
        </button>
      </div>
    </div>
  );
}
