// Tile / beat-tile background. Implementation strategy:
//   - chunk the visible area, only redraw chunks that scroll into view,
//   - render via a single TilingSprite or batched Sprites (pixi handles the batch).

import type { Container } from "pixi.js";
import type { FrameSnapshot } from "@/wasm/types";

export interface TilesLayer {
  draw(snap: FrameSnapshot): void;
}

export function createTilesLayer(_root: Container): TilesLayer {
  return {
    draw(_snap) {
      // TODO: render tile chunks intersecting the camera viewport.
    },
  };
}
