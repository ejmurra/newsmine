// Asset loading. Use Pixi v8's Assets system; group by bundle so we can
// load core sprites at boot and lazy-load codex art on demand.

import { Assets } from "pixi.js";
import type { PixiApp } from "./pixi";

export async function loadAssets(_pixi: PixiApp): Promise<void> {
  // Example bundle wiring — replace paths once art exists.
  Assets.addBundle("core", {
    // tilesheet: "/assets/tiles/world.json",
    // belts: "/assets/sprites/belts.json",
    // items: "/assets/sprites/items.json",
  });

  // await Assets.loadBundle("core");
}
