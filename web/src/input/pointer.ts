// Pointer event normalization. Unifies mouse, pen, and touch via Pointer
// Events. Distinguishes "tap" from "drag" by movement threshold.

interface Handlers {
  onHover(screenX: number, screenY: number): void;
  onTap(screenX: number, screenY: number): void;
  onDrag(dxScreen: number, dyScreen: number): void;
  onWheel(screenX: number, screenY: number, deltaY: number): void;
}

const DRAG_THRESHOLD_PX = 4;

export function attachPointer(target: HTMLCanvasElement, h: Handlers): () => void {
  let down = false;
  let dragged = false;
  let lastX = 0;
  let lastY = 0;
  let downX = 0;
  let downY = 0;

  const onDown = (e: PointerEvent) => {
    target.setPointerCapture(e.pointerId);
    down = true;
    dragged = false;
    lastX = downX = e.clientX;
    lastY = downY = e.clientY;
  };

  const onMove = (e: PointerEvent) => {
    if (down) {
      const dx = e.clientX - lastX;
      const dy = e.clientY - lastY;
      lastX = e.clientX;
      lastY = e.clientY;
      if (!dragged && Math.hypot(e.clientX - downX, e.clientY - downY) > DRAG_THRESHOLD_PX) {
        dragged = true;
      }
      if (dragged) h.onDrag(dx, dy);
    } else {
      h.onHover(e.clientX, e.clientY);
    }
  };

  const onUp = (e: PointerEvent) => {
    if (down && !dragged) h.onTap(e.clientX, e.clientY);
    down = false;
    dragged = false;
    target.releasePointerCapture(e.pointerId);
  };

  const onWheel = (e: WheelEvent) => {
    e.preventDefault();
    h.onWheel(e.clientX, e.clientY, e.deltaY);
  };

  target.addEventListener("pointerdown", onDown);
  target.addEventListener("pointermove", onMove);
  target.addEventListener("pointerup", onUp);
  target.addEventListener("pointercancel", onUp);
  target.addEventListener("wheel", onWheel, { passive: false });

  return () => {
    target.removeEventListener("pointerdown", onDown);
    target.removeEventListener("pointermove", onMove);
    target.removeEventListener("pointerup", onUp);
    target.removeEventListener("pointercancel", onUp);
    target.removeEventListener("wheel", onWheel);
  };
}
