// Overlay layer: hover highlight, selection box, throughput debug, build preview.
// Drawn last so it sits on top of belts/buildings.

import type { Container } from "pixi.js";
import type { FrameSnapshot } from "@/wasm/types";

export interface OverlayLayer {
  draw(snap: FrameSnapshot): void;
}

export function createOverlayLayer(_root: Container): OverlayLayer {
  return {
    draw(_snap) {
      // TODO: render hover tile, build preview ghost, throughput ring on hovered building.
    },
  };
}
