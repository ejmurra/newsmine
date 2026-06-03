// 2D camera / viewport.
//
// Owns the world->screen transform. The render layer reads `world` and
// applies its position/scale to the world container; the input layer reads
// `screenToWorld` to translate raw pointer events into world-space tiles.

import { Container } from "pixi.js";
import type { PixiApp } from "./pixi";

export interface Camera {
  /** Container that holds all world-space (zoomable, pannable) graphics. */
  world: Container;
  pan(dxScreen: number, dyScreen: number): void;
  zoomAt(screenX: number, screenY: number, factor: number): void;
  screenToWorld(screenX: number, screenY: number): { x: number; y: number };
}

export function createCamera(pixi: PixiApp): Camera {
  const world = new Container();
  world.label = "world";
  pixi.app.stage.addChild(world);

  return {
    world,
    pan(dx, dy) {
      world.x += dx;
      world.y += dy;
    },
    zoomAt(sx, sy, factor) {
      const before = { x: (sx - world.x) / world.scale.x, y: (sy - world.y) / world.scale.y };
      const next = Math.max(0.25, Math.min(4, world.scale.x * factor));
      world.scale.set(next);
      world.x = sx - before.x * next;
      world.y = sy - before.y * next;
    },
    screenToWorld(sx, sy) {
      return {
        x: (sx - world.x) / world.scale.x,
        y: (sy - world.y) / world.scale.y,
      };
    },
  };
}
