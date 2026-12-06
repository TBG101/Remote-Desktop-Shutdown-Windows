export type SwipeDirection = "up" | "down" | "left" | "right";

export type GestureFeedback =
  | "dragging"
  | "scrolling"
  | "zooming"
  | "right-click"
  | "middle-click"
  | "swipe"
  | null;

export interface TouchpadOptions {
  pointerSensitivity: number;
  scrollSensitivity: number;
  naturalScrolling: boolean;
  hapticFeedback: boolean;
}

export const DEFAULT_TOUCHPAD_OPTIONS: TouchpadOptions = {
  pointerSensitivity: 1.4,
  scrollSensitivity: 0.65,
  naturalScrolling: false,
  hapticFeedback: true,
};

export interface TouchpadGestureCallbacks {
  onMove: (dx: number, dy: number) => void;
  onLeftClick: () => void;
  onRightClick: () => void;
  onMiddleClick: () => void;
  onLeftDown: () => void;
  onLeftUp: () => void;
  onScroll: (amount: number, axis: 0 | 1) => void;
  onZoom: (delta: number) => void;
  onThreeFingerSwipe: (direction: SwipeDirection) => void;
  onFeedback?: (feedback: GestureFeedback) => void;
}

interface PointerState {
  id: number;
  x: number;
  y: number;
  startX: number;
  startY: number;
  downTime: number;
  maxMoved: number;
}

type GestureMode =
  | "idle"
  | "one_pending"
  | "one_move"
  | "dragging"
  | "two_pending"
  | "two_scroll"
  | "two_pinch"
  | "three_pending"
  | "three_swiped"
  | "settling";

const PINCH_PIXELS_PER_STEP = 26;

const TAP_MAX_DISTANCE_PX = 8;
const TAP_MAX_DURATION_MS = 250;
const MULTI_TAP_MAX_DURATION_MS = 280;

const DOUBLE_TAP_WINDOW_MS = 250;
const DOUBLE_TAP_SLOP_PX = 34;
const TAP_DRAG_HOLD_MS = 120;

const LONG_PRESS_MS = 380;
const HOLD_MAX_DISTANCE_PX = 8;

const TWO_FINGER_SCROLL_THRESHOLD_PX = 10;
const TWO_FINGER_PINCH_THRESHOLD_PX = 16;
const SCROLL_AXIS_LOCK_PX = 8;

const THREE_FINGER_SWIPE_THRESHOLD_PX = 42;

/**
 * Multi-touch pointer state machine for the remote touchpad.
 * Translates pointer events into cursor movement, taps, drag-hold,
 * 2-finger scroll/pinch, and 3-finger tap/swipe gestures.
 */
export class TouchpadGestureController {
  private callbacks: TouchpadGestureCallbacks;
  private options: TouchpadOptions;
  private pointers = new Map<number, PointerState>();
  private mode: GestureMode = "idle";
  private maxPointersInGesture = 0;
  private maxMovedInGesture = 0;
  private gestureStartTime = 0;

  private leftButtonHeld = false;
  private tapDragCandidate = false;
  private lastSingleTap: { time: number; x: number; y: number } | null = null;
  private activeContinuousFeedback: "dragging" | "scrolling" | "zooming" | null =
    null;

  private longPressTimer: ReturnType<typeof setTimeout> | null = null;
  private tapDragTimer: ReturnType<typeof setTimeout> | null = null;
  private rafId: number | null = null;

  private remMoveX = 0;
  private remMoveY = 0;
  private remScrollX = 0;
  private remScrollY = 0;
  private remPinch = 0;

  private twoStartCentroidX = 0;
  private twoStartCentroidY = 0;
  private twoLastCentroidX = 0;
  private twoLastCentroidY = 0;
  private twoStartDist = 0;
  private twoLastDist = 0;
  private scrollAxis: "x" | "y" | null = null;
  private scrollTotalDx = 0;
  private scrollTotalDy = 0;

  private threeStartCentroidX = 0;
  private threeStartCentroidY = 0;

  constructor(
    callbacks: TouchpadGestureCallbacks,
    options: Partial<TouchpadOptions> = {}
  ) {
    this.callbacks = callbacks;
    this.options = { ...DEFAULT_TOUCHPAD_OPTIONS, ...options };
  }

  setCallbacks(callbacks: TouchpadGestureCallbacks): void {
    this.callbacks = callbacks;
  }

  setOptions(options: Partial<TouchpadOptions>): void {
    this.options = { ...this.options, ...options };
  }

  handlePointerDown(pointerId: number, x: number, y: number): void {
    const now = performance.now();
    this.pointers.set(pointerId, {
      id: pointerId,
      x,
      y,
      startX: x,
      startY: y,
      downTime: now,
      maxMoved: 0,
    });

    const count = this.pointers.size;
    if (count > this.maxPointersInGesture) {
      this.maxPointersInGesture = count;
    }

    if (count === 1) {
      this.resetAccumulators();
      this.maxPointersInGesture = 1;
      this.maxMovedInGesture = 0;
      this.gestureStartTime = now;
      this.mode = "one_pending";

      const prevTap = this.lastSingleTap;
      const isDoubleTapCandidate =
        prevTap !== null &&
        now - prevTap.time <= DOUBLE_TAP_WINDOW_MS &&
        Math.hypot(x - prevTap.x, y - prevTap.y) <= DOUBLE_TAP_SLOP_PX;

      if (isDoubleTapCandidate) {
        this.tapDragCandidate = true;
        this.tapDragTimer = setTimeout(() => {
          this.tapDragTimer = null;
          if (this.mode === "one_pending" && this.pointers.size === 1) {
            this.engageDrag();
          }
        }, TAP_DRAG_HOLD_MS);
      } else {
        this.tapDragCandidate = false;
        this.longPressTimer = setTimeout(() => {
          this.longPressTimer = null;
          if (
            this.mode === "one_pending" &&
            this.pointers.size === 1 &&
            this.maxMovedInGesture <= HOLD_MAX_DISTANCE_PX
          ) {
            this.engageDrag();
          }
        }, LONG_PRESS_MS);
      }
      return;
    }

    this.clearTimers();

    if (this.leftButtonHeld) {
      return;
    }

    if (count === 2 && (this.mode === "one_pending" || this.mode === "one_move")) {
      this.flushRaf();
      this.resetAccumulators();
      this.initTwoFingerState();
      this.mode = "two_pending";
      return;
    }

    if (
      count === 3 &&
      (this.mode === "one_pending" ||
        this.mode === "one_move" ||
        this.mode === "two_pending")
    ) {
      this.flushRaf();
      this.resetAccumulators();
      this.initThreeFingerState();
      this.mode = "three_pending";
    }
  }

  handlePointerMove(pointerId: number, x: number, y: number): void {
    const ptr = this.pointers.get(pointerId);
    if (!ptr) return;

    const dx = x - ptr.x;
    const dy = y - ptr.y;
    ptr.x = x;
    ptr.y = y;

    const distFromStart = Math.hypot(x - ptr.startX, y - ptr.startY);
    if (distFromStart > ptr.maxMoved) {
      ptr.maxMoved = distFromStart;
    }
    if (ptr.maxMoved > this.maxMovedInGesture) {
      this.maxMovedInGesture = ptr.maxMoved;
    }

    if (this.mode === "one_pending") {
      if (this.maxMovedInGesture > HOLD_MAX_DISTANCE_PX && this.longPressTimer) {
        clearTimeout(this.longPressTimer);
        this.longPressTimer = null;
      }

      if (this.tapDragCandidate && this.maxMovedInGesture > 5) {
        if (this.tapDragTimer) {
          clearTimeout(this.tapDragTimer);
          this.tapDragTimer = null;
        }
        this.engageDrag();
        this.queueMove(dx, dy);
        return;
      }

      if (!this.tapDragCandidate && this.maxMovedInGesture > TAP_MAX_DISTANCE_PX) {
        this.mode = "one_move";
        this.queueMove(dx, dy);
      }
      return;
    }

    if (this.mode === "one_move" || this.mode === "dragging") {
      if (this.pointers.size === 1 || this.leftButtonHeld) {
        this.queueMove(dx, dy);
      }
      return;
    }

    if (this.mode === "two_pending" && this.pointers.size === 2) {
      const metrics = this.getTwoFingerMetrics();
      if (!metrics) return;

      const centroidTravel = Math.hypot(
        metrics.cx - this.twoStartCentroidX,
        metrics.cy - this.twoStartCentroidY
      );
      const distChange = Math.abs(metrics.dist - this.twoStartDist);

      if (
        distChange >= TWO_FINGER_PINCH_THRESHOLD_PX &&
        distChange > centroidTravel * 0.85
      ) {
        this.mode = "two_pinch";
        this.twoLastDist = metrics.dist;
        this.setContinuousFeedback("zooming");
      } else if (centroidTravel >= TWO_FINGER_SCROLL_THRESHOLD_PX) {
        this.mode = "two_scroll";
        this.twoLastCentroidX = metrics.cx;
        this.twoLastCentroidY = metrics.cy;
        this.setContinuousFeedback("scrolling");
      }
      return;
    }

    if (this.mode === "two_scroll" && this.pointers.size === 2) {
      const metrics = this.getTwoFingerMetrics();
      if (!metrics) return;

      const cdx = metrics.cx - this.twoLastCentroidX;
      const cdy = metrics.cy - this.twoLastCentroidY;
      this.twoLastCentroidX = metrics.cx;
      this.twoLastCentroidY = metrics.cy;

      this.scrollTotalDx += Math.abs(cdx);
      this.scrollTotalDy += Math.abs(cdy);

      if (this.scrollAxis === null) {
        if (
          this.scrollTotalDy >= SCROLL_AXIS_LOCK_PX ||
          this.scrollTotalDx >= SCROLL_AXIS_LOCK_PX
        ) {
          this.scrollAxis =
            this.scrollTotalDy >= this.scrollTotalDx ? "y" : "x";
        }
      }

      if (this.scrollAxis === "x") {
        this.remScrollX += cdx * this.options.scrollSensitivity;
      } else {
        this.remScrollY += cdy * this.options.scrollSensitivity;
      }
      this.scheduleRaf();
      return;
    }

    if (this.mode === "two_pinch" && this.pointers.size === 2) {
      const metrics = this.getTwoFingerMetrics();
      if (!metrics) return;

      const deltaDist = metrics.dist - this.twoLastDist;
      this.twoLastDist = metrics.dist;
      this.remPinch += deltaDist / PINCH_PIXELS_PER_STEP;
      this.scheduleRaf();
      return;
    }

    if (this.mode === "three_pending" && this.pointers.size === 3) {
      const centroid = this.getCentroid();
      if (!centroid) return;

      const sdx = centroid.cx - this.threeStartCentroidX;
      const sdy = centroid.cy - this.threeStartCentroidY;

      if (Math.hypot(sdx, sdy) >= THREE_FINGER_SWIPE_THRESHOLD_PX) {
        const direction: SwipeDirection =
          Math.abs(sdx) > Math.abs(sdy)
            ? sdx > 0
              ? "right"
              : "left"
            : sdy > 0
              ? "down"
              : "up";
        this.mode = "three_swiped";
        this.callbacks.onThreeFingerSwipe(direction);
        this.callbacks.onFeedback?.("swipe");
      }
    }
  }

  handlePointerUp(pointerId: number): void {
    const ptr = this.pointers.get(pointerId);
    if (!ptr) return;

    this.flushRaf();
    this.pointers.delete(pointerId);

    if (this.leftButtonHeld) {
      if (this.pointers.size === 0) {
        this.releaseLeft();
        this.resetToIdle();
      }
      return;
    }

    if (this.pointers.size > 0) {
      if (this.mode !== "two_pending" && this.mode !== "three_pending") {
        this.clearContinuousFeedback();
        this.mode = "settling";
      }
      return;
    }

    this.clearTimers();
    const now = performance.now();
    const duration = now - this.gestureStartTime;

    if (this.mode === "one_pending") {
      if (this.tapDragCandidate) {
        this.callbacks.onLeftClick();
        this.lastSingleTap = null;
      } else if (
        duration < TAP_MAX_DURATION_MS &&
        this.maxMovedInGesture < TAP_MAX_DISTANCE_PX
      ) {
        this.callbacks.onLeftClick();
        this.lastSingleTap = { time: now, x: ptr.x, y: ptr.y };
      }
    } else if (
      this.mode === "two_pending" &&
      this.maxPointersInGesture === 2 &&
      duration < MULTI_TAP_MAX_DURATION_MS &&
      this.maxMovedInGesture < TAP_MAX_DISTANCE_PX * 1.5
    ) {
      this.lastSingleTap = null;
      this.callbacks.onRightClick();
      this.callbacks.onFeedback?.("right-click");
    } else if (
      this.mode === "three_pending" &&
      this.maxPointersInGesture === 3 &&
      duration < MULTI_TAP_MAX_DURATION_MS &&
      this.maxMovedInGesture < TAP_MAX_DISTANCE_PX * 1.75
    ) {
      this.lastSingleTap = null;
      this.callbacks.onMiddleClick();
      this.callbacks.onFeedback?.("middle-click");
    }

    this.resetToIdle();
  }

  handlePointerCancel(pointerId: number): void {
    if (!this.pointers.has(pointerId)) return;
    this.cancelAll();
  }

  cancelAll(): void {
    this.clearTimers();
    if (this.rafId !== null) {
      cancelAnimationFrame(this.rafId);
      this.rafId = null;
    }
    this.releaseLeft();
    this.pointers.clear();
    this.lastSingleTap = null;
    this.resetToIdle();
  }

  dispose(): void {
    this.cancelAll();
  }

  private engageDrag(): void {
    if (this.leftButtonHeld) return;
    this.clearTimers();
    this.mode = "dragging";
    this.leftButtonHeld = true;
    this.tapDragCandidate = false;
    this.lastSingleTap = null;
    this.callbacks.onLeftDown();
    this.setContinuousFeedback("dragging");
    if (this.options.hapticFeedback) {
      try {
        navigator.vibrate?.(15);
      } catch {
        // Ignore vibration errors in unsupported WebViews.
      }
    }
  }

  private releaseLeft(): void {
    if (!this.leftButtonHeld) return;
    this.leftButtonHeld = false;
    this.callbacks.onLeftUp();
  }

  private setContinuousFeedback(
    feedback: "dragging" | "scrolling" | "zooming"
  ): void {
    this.activeContinuousFeedback = feedback;
    this.callbacks.onFeedback?.(feedback);
  }

  private clearContinuousFeedback(): void {
    if (this.activeContinuousFeedback !== null) {
      this.activeContinuousFeedback = null;
      this.callbacks.onFeedback?.(null);
    }
  }

  private resetAccumulators(): void {
    this.remMoveX = 0;
    this.remMoveY = 0;
    this.remScrollX = 0;
    this.remScrollY = 0;
    this.remPinch = 0;
    this.scrollAxis = null;
    this.scrollTotalDx = 0;
    this.scrollTotalDy = 0;
  }

  private resetToIdle(): void {
    this.clearTimers();
    this.clearContinuousFeedback();
    this.resetAccumulators();
    this.mode = "idle";
    this.maxPointersInGesture = 0;
    this.maxMovedInGesture = 0;
    this.tapDragCandidate = false;
  }

  private clearTimers(): void {
    if (this.longPressTimer !== null) {
      clearTimeout(this.longPressTimer);
      this.longPressTimer = null;
    }
    if (this.tapDragTimer !== null) {
      clearTimeout(this.tapDragTimer);
      this.tapDragTimer = null;
    }
  }

  private queueMove(dx: number, dy: number): void {
    this.remMoveX += dx * this.options.pointerSensitivity;
    this.remMoveY += dy * this.options.pointerSensitivity;
    this.scheduleRaf();
  }

  private scheduleRaf(): void {
    if (this.rafId === null) {
      this.rafId = requestAnimationFrame(() => this.flushValues());
    }
  }

  private flushRaf(): void {
    if (this.rafId !== null) {
      cancelAnimationFrame(this.rafId);
      this.flushValues();
    }
  }

  private flushValues(): void {
    this.rafId = null;

    const moveDx = Math.trunc(this.remMoveX);
    const moveDy = Math.trunc(this.remMoveY);
    if (moveDx !== 0 || moveDy !== 0) {
      this.remMoveX -= moveDx;
      this.remMoveY -= moveDy;
      this.callbacks.onMove(moveDx, moveDy);
    }

    const scrollDir = this.options.naturalScrolling ? -1 : 1;

    if (this.scrollAxis === "y" || this.scrollAxis === null) {
      const scrollY = Math.trunc(this.remScrollY);
      if (scrollY !== 0) {
        this.remScrollY -= scrollY;
        this.callbacks.onScroll(-scrollY * scrollDir, 1);
      }
    }
    if (this.scrollAxis === "x") {
      const scrollX = Math.trunc(this.remScrollX);
      if (scrollX !== 0) {
        this.remScrollX -= scrollX;
        this.callbacks.onScroll(scrollX * scrollDir, 0);
      }
    }

    const zoomSteps = Math.trunc(this.remPinch);
    if (zoomSteps !== 0) {
      this.remPinch -= zoomSteps;
      this.callbacks.onZoom(zoomSteps);
    }
  }

  private initTwoFingerState(): void {
    const metrics = this.getTwoFingerMetrics();
    if (!metrics) return;
    this.twoStartCentroidX = metrics.cx;
    this.twoStartCentroidY = metrics.cy;
    this.twoLastCentroidX = metrics.cx;
    this.twoLastCentroidY = metrics.cy;
    this.twoStartDist = metrics.dist;
    this.twoLastDist = metrics.dist;
  }

  private initThreeFingerState(): void {
    const centroid = this.getCentroid();
    if (!centroid) return;
    this.threeStartCentroidX = centroid.cx;
    this.threeStartCentroidY = centroid.cy;
  }

  private getCentroid(): { cx: number; cy: number } | null {
    if (this.pointers.size === 0) return null;
    let sumX = 0;
    let sumY = 0;
    for (const p of this.pointers.values()) {
      sumX += p.x;
      sumY += p.y;
    }
    return {
      cx: sumX / this.pointers.size,
      cy: sumY / this.pointers.size,
    };
  }

  private getTwoFingerMetrics(): {
    cx: number;
    cy: number;
    dist: number;
  } | null {
    if (this.pointers.size < 2) return null;
    const iter = this.pointers.values();
    const a = iter.next().value;
    const b = iter.next().value;
    if (!a || !b) return null;
    return {
      cx: (a.x + b.x) / 2,
      cy: (a.y + b.y) / 2,
      dist: Math.hypot(a.x - b.x, a.y - b.y),
    };
  }
}
