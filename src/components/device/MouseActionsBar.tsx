import { useRef } from "react";

interface MouseActionsBarProps {
  onLeftDown: () => void;
  onLeftUp: () => void;
  onMiddle: () => void;
  onRight: () => void;
}

const MOUSE_BTN_CLASS =
  "h-[52px] cursor-pointer border border-border bg-surface-high transition duration-120 hover:bg-[#2b2b31] active:scale-[0.98] active:bg-[#34343c]";

export function MouseActionsBar({
  onLeftDown,
  onLeftUp,
  onMiddle,
  onRight,
}: MouseActionsBarProps) {
  const leftPressedRef = useRef(false);

  const releaseLeft = () => {
    if (!leftPressedRef.current) return;
    leftPressedRef.current = false;
    onLeftUp();
  };

  return (
    <div className="flex h-[52px] gap-1.5">
      <button
        type="button"
        className={`${MOUSE_BTN_CLASS} flex-1 rounded-l-2xl rounded-r-md`}
        aria-label="Left mouse button"
        onPointerDown={(e) => {
          e.currentTarget.setPointerCapture(e.pointerId);
          leftPressedRef.current = true;
          onLeftDown();
        }}
        onPointerUp={(e) => {
          if (e.currentTarget.hasPointerCapture(e.pointerId)) {
            e.currentTarget.releasePointerCapture(e.pointerId);
          }
          releaseLeft();
        }}
        onPointerCancel={releaseLeft}
      />

      <button
        type="button"
        className={`${MOUSE_BTN_CLASS} w-[44px] shrink-0 rounded-md`}
        aria-label="Middle mouse button"
        onClick={onMiddle}
      />

      <button
        type="button"
        className={`${MOUSE_BTN_CLASS} flex-1 rounded-l-md rounded-r-2xl`}
        aria-label="Right mouse button"
        onClick={onRight}
      />
    </div>
  );
}
