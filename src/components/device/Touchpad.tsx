import { useEffect, useRef } from "react";
import { Hand } from "lucide-react";

const POINTER_SENSITIVITY = 1.4;
const TAP_MAX_DISTANCE_PX = 6;
const TAP_MAX_DURATION_MS = 250;

interface TouchpadProps {
  onMove: (dx: number, dy: number) => void;
  onTap: () => void;
}

export function Touchpad({ onMove, onTap }: TouchpadProps) {
  const pointerIdRef = useRef<number | null>(null);
  const lastXRef = useRef(0);
  const lastYRef = useRef(0);
  const startTimeRef = useRef(0);
  const movedDistRef = useRef(0);
  const remXRef = useRef(0);
  const remYRef = useRef(0);
  const rafRef = useRef<number | null>(null);

  const flushMove = () => {
    rafRef.current = null;
    const dx = Math.trunc(remXRef.current);
    const dy = Math.trunc(remYRef.current);
    if (dx !== 0 || dy !== 0) {
      remXRef.current -= dx;
      remYRef.current -= dy;
      onMove(dx, dy);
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
    remXRef.current = 0;
    remYRef.current = 0;
  };

  return (
    <div
      className="relative flex flex-5 touch-none items-center justify-center overflow-hidden rounded-[20px] border border-border bg-surface"
      role="application"
      aria-label="Touchpad"
      onPointerDown={(e) => {
        if (pointerIdRef.current !== null) return;
        pointerIdRef.current = e.pointerId;
        e.currentTarget.setPointerCapture(e.pointerId);
        lastXRef.current = e.clientX;
        lastYRef.current = e.clientY;
        startTimeRef.current = performance.now();
        movedDistRef.current = 0;
        remXRef.current = 0;
        remYRef.current = 0;
      }}
      onPointerMove={(e) => {
        if (pointerIdRef.current !== e.pointerId) return;
        const dx = e.clientX - lastXRef.current;
        const dy = e.clientY - lastYRef.current;
        lastXRef.current = e.clientX;
        lastYRef.current = e.clientY;

        movedDistRef.current += Math.hypot(dx, dy);
        remXRef.current += dx * POINTER_SENSITIVITY;
        remYRef.current += dy * POINTER_SENSITIVITY;

        if (rafRef.current === null) {
          rafRef.current = requestAnimationFrame(flushMove);
        }
      }}
      onPointerUp={(e) => {
        if (pointerIdRef.current !== e.pointerId) return;
        if (e.currentTarget.hasPointerCapture(e.pointerId)) {
          e.currentTarget.releasePointerCapture(e.pointerId);
        }
        const wasTap =
          movedDistRef.current < TAP_MAX_DISTANCE_PX &&
          performance.now() - startTimeRef.current < TAP_MAX_DURATION_MS;

        if (rafRef.current !== null) {
          cancelAnimationFrame(rafRef.current);
          flushMove();
        }
        resetGesture();

        if (wasTap) {
          onTap();
        }
      }}
      onPointerCancel={() => {
        resetGesture();
      }}
    >
      <div className="pointer-events-none flex flex-col items-center gap-1.5 text-xs tracking-[0.6px] text-text-ghost">
        <Hand size={32} />
        <span>Touchpad</span>
      </div>
    </div>
  );
}
