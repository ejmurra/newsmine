// Heads-up display.
//
// Implementation note: HUD lives in plain DOM (above the Pixi canvas) rather
// than as Pixi text. DOM gets us free accessibility, copy-paste, system fonts,
// crisp text at any DPR, and no font atlas headaches.

import type { FrameSnapshot } from "@/wasm/types";

export interface Hud {
  draw(snap: FrameSnapshot): void;
}

export function createHud(host: HTMLElement): Hud {
  const root = document.createElement("div");
  root.id = "hud";
  Object.assign(root.style, {
    position: "absolute",
    top: "8px",
    left: "8px",
    padding: "8px 12px",
    background: "rgba(0,0,0,0.55)",
    borderRadius: "6px",
    fontVariantNumeric: "tabular-nums",
    fontSize: "13px",
  } satisfies Partial<CSSStyleDeclaration>);
  root.textContent = "NewsMine";
  host.appendChild(root);

  return {
    draw(snap) {
      root.textContent = `Reach ${snap.hud.reach}`;
    },
  };
}
