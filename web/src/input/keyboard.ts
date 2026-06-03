// Keyboard bindings. Keep the binding table here so rebinding is a
// single-file change.
//
// One-shot actions (speed changes) fire on keydown.
// Held-key camera pan is tracked via a Set and queried each frame via
// cameraVelocity(dt) — this lets the frame loop apply smooth panning
// without needing event-rate callbacks.

interface Handlers {
  onSpeed(multiplier: number): void;
}

const WASD = new Set(["KeyW", "KeyA", "KeyS", "KeyD"]);
const PAN_SPEED_PX = 480; // screen pixels per second

export interface Keyboard {
  /** Screen-space pan delta for this frame based on held WASD keys. */
  cameraVelocity(dtSeconds: number): { dx: number; dy: number };
  destroy(): void;
}

export function attachKeyboard(h: Handlers): Keyboard {
  const held = new Set<string>();

  const onDown = (e: KeyboardEvent) => {
    if (document.activeElement?.tagName === "INPUT") return;
    if (WASD.has(e.code)) { held.add(e.code); return; }
    if (e.repeat) return;
    switch (e.code) {
      case "Space":  h.onSpeed(0); break; // pause
      case "Digit1": h.onSpeed(1); break;
      case "Digit2": h.onSpeed(2); break;
      case "Digit3": h.onSpeed(4); break;
    }
  };

  const onUp = (e: KeyboardEvent) => {
    held.delete(e.code);
  };

  window.addEventListener("keydown", onDown);
  window.addEventListener("keyup", onUp);

  return {
    cameraVelocity(dt) {
      const dist = PAN_SPEED_PX * dt;
      let dx = 0, dy = 0;
      if (held.has("KeyA")) dx += dist;
      if (held.has("KeyD")) dx -= dist;
      if (held.has("KeyW")) dy += dist;
      if (held.has("KeyS")) dy -= dist;
      return { dx, dy };
    },
    destroy() {
      window.removeEventListener("keydown", onDown);
      window.removeEventListener("keyup", onUp);
    },
  };
}
