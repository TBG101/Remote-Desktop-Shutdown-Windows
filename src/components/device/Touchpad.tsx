import { useEffect, useRef, useState } from "react";
import { Hand } from "lucide-react";
import { useSettings } from "../../context/SettingsContext";
import {
  TouchpadGestureController,
  type GestureFeedback,
  type SwipeDirection,
  type TouchpadGestureCallbacks,
} from "./touchpadGestures";

export interface TouchpadProps {
  onMove: (dx: number, dy: number) => void;
  onLeftClick: () => void;
  onRightClick: () => void;
  onMiddleClick: () => void;
  onLeftDown: () => void;
  onLeftUp: () => void;
  onScroll: (amount: number, axis: number) => void;
  onZoom: (delta: number) => void;
  onThreeFingerSwipe: (direction: SwipeDirection) => void;
}

const FEEDBACK_LABELS: Record<Exclude<GestureFeedback, null>, string> = {
  dragging: "Dragging",
  scrolling: "Scrolling",
  zooming: "Zooming",
  "right-click": "Right Click",
  "middle-click": "Middle Click",
  swipe: "Swipe",
};

const TRANSIENT_FEEDBACK = new Set<GestureFeedback>([
  "right-click",
  "middle-click",
  "swipe",
]);

export function Touchpad({
  onMove,
  onLeftClick,
  onRightClick,
  onMiddleClick,
  onLeftDown,
  onLeftUp,
  onScroll,
  onZoom,
  onThreeFingerSwipe,
}: TouchpadProps) {
  const { settings } = useSettings();
  const [feedback, setFeedback] = useState<GestureFeedback>(null);
  const transientTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const callbacksRef = useRef<TouchpadGestureCallbacks>({
    onMove,
    onLeftClick,
    onRightClick,
    onMiddleClick,
    onLeftDown,
    onLeftUp,
    onScroll,
    onZoom,
    onThreeFingerSwipe,
  });

  const handleFeedback = (next: GestureFeedback) => {
    if (transientTimerRef.current !== null) {
      clearTimeout(transientTimerRef.current);
      transientTimerRef.current = null;
    }

    if (next !== null && TRANSIENT_FEEDBACK.has(next)) {
      setFeedback(next);
      transientTimerRef.current = setTimeout(() => {
        transientTimerRef.current = null;
        setFeedback((curr) => (curr === next ? null : curr));
      }, 650);
      return;
    }

    setFeedback(next);
  };

  callbacksRef.current = {
    onMove,
    onLeftClick,
    onRightClick,
    onMiddleClick,
    onLeftDown,
    onLeftUp,
    onScroll,
    onZoom,
    onThreeFingerSwipe,
    onFeedback: handleFeedback,
  };

  const controllerRef = useRef<TouchpadGestureController | null>(null);
  if (controllerRef.current === null) {
    controllerRef.current = new TouchpadGestureController(
      {
        onMove: (dx, dy) => callbacksRef.current.onMove(dx, dy),
        onLeftClick: () => callbacksRef.current.onLeftClick(),
        onRightClick: () => callbacksRef.current.onRightClick(),
        onMiddleClick: () => callbacksRef.current.onMiddleClick(),
        onLeftDown: () => callbacksRef.current.onLeftDown(),
        onLeftUp: () => callbacksRef.current.onLeftUp(),
        onScroll: (amount, axis) => callbacksRef.current.onScroll(amount, axis),
        onZoom: (delta) => callbacksRef.current.onZoom(delta),
        onThreeFingerSwipe: (dir) =>
          callbacksRef.current.onThreeFingerSwipe(dir),
        onFeedback: (fb) => callbacksRef.current.onFeedback?.(fb),
      },
      {
        pointerSensitivity: settings.pointerSensitivity,
        scrollSensitivity: settings.scrollSensitivity,
        naturalScrolling: settings.naturalScrolling,
        hapticFeedback: settings.hapticFeedback,
      }
    );
  }

  useEffect(() => {
    controllerRef.current?.setOptions({
      pointerSensitivity: settings.pointerSensitivity,
      scrollSensitivity: settings.scrollSensitivity,
      naturalScrolling: settings.naturalScrolling,
      hapticFeedback: settings.hapticFeedback,
    });
  }, [
    settings.pointerSensitivity,
    settings.scrollSensitivity,
    settings.naturalScrolling,
    settings.hapticFeedback,
  ]);

  useEffect(() => {
    const controller = controllerRef.current;
    const handleBlur = () => {
      controller?.cancelAll();
    };
    window.addEventListener("blur", handleBlur);
    return () => {
      window.removeEventListener("blur", handleBlur);
      if (transientTimerRef.current !== null) {
        clearTimeout(transientTimerRef.current);
      }
      controller?.dispose();
    };
  }, []);

  const isDragging = feedback === "dragging";

  return (
    <div
      className={`relative flex flex-5 touch-none items-center justify-center overflow-hidden rounded-[20px] border transition-colors duration-150 ${
        isDragging
          ? "border-primary/70 bg-primary/5"
          : "border-border bg-surface"
      }`}
      role="application"
      aria-label="Touchpad"
      onContextMenu={(e) => e.preventDefault()}
      onPointerDown={(e) => {
        try {
          e.currentTarget.setPointerCapture(e.pointerId);
        } catch {
          // Ignore if pointer cannot be captured.
        }
        controllerRef.current?.handlePointerDown(
          e.pointerId,
          e.clientX,
          e.clientY
        );
      }}
      onPointerMove={(e) => {
        controllerRef.current?.handlePointerMove(
          e.pointerId,
          e.clientX,
          e.clientY
        );
      }}
      onPointerUp={(e) => {
        if (e.currentTarget.hasPointerCapture(e.pointerId)) {
          e.currentTarget.releasePointerCapture(e.pointerId);
        }
        controllerRef.current?.handlePointerUp(e.pointerId);
      }}
      onPointerCancel={(e) => {
        if (e.currentTarget.hasPointerCapture(e.pointerId)) {
          e.currentTarget.releasePointerCapture(e.pointerId);
        }
        controllerRef.current?.handlePointerCancel(e.pointerId);
      }}
    >
      {feedback !== null && (
        <div
          className={`pointer-events-none absolute top-3 left-1/2 -translate-x-1/2 rounded-full border px-2.5 py-0.5 text-[11px] font-medium tracking-wide ${
            isDragging
              ? "border-primary/50 bg-primary-container/70 text-on-primary-container"
              : "border-border bg-surface-high/90 text-text-secondary"
          }`}
        >
          {FEEDBACK_LABELS[feedback]}
        </div>
      )}

      <div className="pointer-events-none flex flex-col items-center gap-1.5 text-xs tracking-[0.6px] text-text-ghost">
        <Hand size={32} />
        <span>Touchpad</span>
      </div>
    </div>
  );
}
