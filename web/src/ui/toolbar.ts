// Build toolbar. Lets the player switch the input controller's current tool.
//
// Like the HUD, this is plain DOM. When we want richer in-world UI
// (per-building config panels, recipe pickers), build those as Pixi
// containers; chrome-style UI stays in DOM.

import type { Sim } from "@/wasm/bridge";

interface Opts {
  sim: Sim;
}

export interface Toolbar {
  destroy(): void;
}

export function createToolbar(host: HTMLElement, _opts: Opts): Toolbar {
  const root = document.createElement("div");
  root.id = "toolbar";
  Object.assign(root.style, {
    position: "absolute",
    bottom: "8px",
    left: "50%",
    transform: "translateX(-50%)",
    padding: "6px 10px",
    background: "rgba(0,0,0,0.55)",
    borderRadius: "6px",
    display: "flex",
    gap: "6px",
    fontSize: "12px",
  } satisfies Partial<CSSStyleDeclaration>);
  // TODO: render buttons for each unlocked building/belt; bind clicks to
  // input controller `setTool`.
  host.appendChild(root);

  return {
    destroy() {
      root.remove();
    },
  };
}
