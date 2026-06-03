// Top-level world renderer. Orchestrates sublayers in z-order:
//   tiles       background grid + beat tiles
//   belts       belt graphics + items on belts
//   buildings   building sprites
//   overlay     hover, selection, throughput

import { Container } from "pixi.js";
import type { PixiApp } from "@/engine/pixi";
import type { Camera } from "@/engine/camera";
import type { FrameSnapshot } from "@/wasm/types";
import { createTilesLayer, type TilesLayer } from "./tiles";
import { createBeltsLayer, type BeltsLayer } from "./belts";
import { createBuildingsLayer, type BuildingsLayer } from "./buildings";
import { createOverlayLayer, type OverlayLayer } from "./overlay";

export interface RenderTimings {
  beltSyncMs: number;
  itemSyncMs: number;
  buildingsMs: number;
}

export interface WorldRenderer {
  draw(snap: FrameSnapshot, items: Float32Array): RenderTimings;
}

export function createWorldRenderer(pixi: PixiApp, camera: Camera): WorldRenderer {
  const layers: { name: string; container: Container }[] = [
    { name: "tiles", container: new Container() },
    { name: "belts", container: new Container() },
    { name: "buildings", container: new Container() },
    { name: "overlay", container: new Container() },
  ];
  for (const { name, container } of layers) {
    container.label = name;
    camera.world.addChild(container);
  }

  const tiles: TilesLayer = createTilesLayer(layers[0]!.container);
  const belts: BeltsLayer = createBeltsLayer(layers[1]!.container, pixi);
  const buildings: BuildingsLayer = createBuildingsLayer(layers[2]!.container);
  const overlay: OverlayLayer = createOverlayLayer(layers[3]!.container);

  return {
    draw(snap, items) {
      tiles.draw(snap);
      const { beltSyncMs, itemSyncMs } = belts.draw(snap, items);
      const buildingsMs = buildings.draw(snap);
      overlay.draw(snap);
      return { beltSyncMs, itemSyncMs, buildingsMs };
    },
  };
}
