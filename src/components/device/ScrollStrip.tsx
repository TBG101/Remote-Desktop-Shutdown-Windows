import { useEffect, useRef } from "react";
import { ChevronsUpDown } from "lucide-react";
import { DEFAULT_SETTINGS } from "../../api/types";
import { useSettings } from "../../context/SettingsContext";

const BASE_SCROLL_SENSITIVITY = 1.0;
const AXIS_LOCK_THRESHOLD = 4;

interface ScrollStripProps {
  onScroll: (amount: number, axis: number) => void;
}

export function ScrollStrip({ onScroll }: ScrollStripProps) {
  const { settings } = useSettings();
  const scrollSensitivity =
    BASE_SCROLL_SENSITIVITY *
    (settings.scrollSensitivity / DEFAULT_SETTINGS.scrollSensitivity);
  const naturalScrollingRef = useRef(settings.naturalScrolling);
  naturalScrollingRef.current = settings.naturalScrolling;

  const pointerIdRef = useRef<number | null>(null);
  const lastXRef = useRef(0);
  const lastYRef = useRef(0);
  const totalDxRef = useRef(0);
  const totalDyRef = useRef(0);
  const lockedAxisRef = useRef<"x" | "y" | null>(null);
  const remXRef = useRef(0);
  const remYRef = useRef(0);
  const rafRef = useRef<number | null>(null);

  const flushScroll = () => {
    rafRef.current = null;
    const scrollDir = naturalScrollingRef.current ? -1 : 1;
    if (lockedAxisRef.current === "y" || lockedAxisRef.current === null) {
      const amount = Math.trunc(remYRef.current);
      if (amount !== 0) {
        remYRef.current -= amount;
        onScroll(-amount * scrollDir, 1);
      }
    }
    if (lockedAxisRef.current === "x") {
      const amount = Math.trunc(remXRef.current);
      if (amount !== 0) {
        remXRef.current -= amount;
        onScroll(amount * scrollDir, 0);
      }
    }
  };

  useEffect(() => {
    return () => {
      if (rafRef.current !== null) {
        cancelAnimationFrame(rafRef.current);
      }
    };
  }, []);

  const resetGesture = () => {
    if (rafRef.current !== null) {
      cancelAnimationFrame(rafRef.current);
      rafRef.current = null;
    }
    pointerIdRef.current = null;
    lockedAxisRef.current = null;
    totalDxRef.current = 0;
    totalDyRef.current = 0;
    remXRef.current = 0;
    remYRef.current = 0;
  };

  return (
    <div
      className="relative flex w-[52px] max-w-[52px] flex-1 touch-none items-center justify-center overflow-hidden rounded-[20px] border border-border bg-surface-high"
      role="slider"
      aria-label="Scroll strip"
      aria-valuenow={0}
      onPointerDown={(e) => {
        if (pointerIdRef.current !== null) return;
        pointerIdRef.current = e.pointerId;
        e.currentTarget.setPointerCapture(e.pointerId);
        lastXRef.current = e.clientX;
        lastYRef.current = e.clientY;
        lockedAxisRef.current = null;
        totalDxRef.current = 0;
        totalDyRef.current = 0;
        remXRef.current = 0;
        remYRef.current = 0;
      }}
      onPointerMove={(e) => {
        if (pointerIdRef.current !== e.pointerId) return;
        const dx = e.clientX - lastXRef.current;
        const dy = e.clientY - lastYRef.current;
        lastXRef.current = e.clientX;
        lastYRef.current = e.clientY;

        totalDxRef.current += Math.abs(dx);
        totalDyRef.current += Math.abs(dy);

        if (lockedAxisRef.current === null) {
          if (
            totalDyRef.current >= AXIS_LOCK_THRESHOLD ||
            totalDxRef.current >= AXIS_LOCK_THRESHOLD
          ) {
            lockedAxisRef.current =
              totalDyRef.current >= totalDxRef.current ? "y" : "x";
          }
        }

        if (lockedAxisRef.current === "x") {
          remXRef.current += dx * scrollSensitivity;
        } else {
          remYRef.current += dy * scrollSensitivity;
        }

        if (rafRef.current === null) {
          rafRef.current = requestAnimationFrame(flushScroll);
        }
      }}
      onPointerUp={(e) => {
        if (pointerIdRef.current !== e.pointerId) return;
        if (e.currentTarget.hasPointerCapture(e.pointerId)) {
          e.currentTarget.releasePointerCapture(e.pointerId);
        }
        if (rafRef.current !== null) {
          cancelAnimationFrame(rafRef.current);
          flushScroll();
        }
        resetGesture();
      }}
      onPointerCancel={() => {
        resetGesture();
      }}
    >
      <div className="pointer-events-none flex flex-col items-center gap-1.5 text-text-ghost">
        <ChevronsUpDown size={22} />
      </div>
    </div>
  );
}
