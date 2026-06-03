// Buildings render layer.
//
// Each building is a colored rectangle with a directional chevron and a
// small dot when the transformer buffer is occupied. Pool is keyed by
// "tile_x,tile_y" and rebuilt only on tick change (same guard as belts).

import { Container, Graphics } from "pixi.js";
import type { BuildingView, FrameSnapshot } from "@/wasm/types";
import { BuildingKind } from "@/wasm/types";

export interface BuildingsLayer {
  draw(snap: FrameSnapshot): number; // ms
}

const TILE = 32;

// Fill color per BuildingKind discriminant
const KIND_COLOR: Record<number, number> = {
  [BuildingKind.TipLine]:     0xfbbf24, // amber  — producer
  [BuildingKind.FactChecker]: 0x60a5fa, // blue   — transformer
  [BuildingKind.Newsstand]:   0x34d399, // green  — consumer
};

const DIR_ANGLE = [
  -Math.PI / 2, // North
  0,            // East
  Math.PI / 2,  // South
  Math.PI,      // West
];

function buildingKey(b: BuildingView): string {
  return `${b.tile_x},${b.tile_y}`;
}

function drawBuilding(g: Graphics, b: BuildingView): void {
  const wx = b.tile_x * TILE;
  const wy = b.tile_y * TILE;
  const color = KIND_COLOR[b.kind] ?? 0xaaaaaa;

  // Filled rounded rectangle body
  g.roundRect(wx + 2, wy + 2, TILE - 4, TILE - 4, 4).fill({ color, alpha: 0.9 });
  g.roundRect(wx + 2, wy + 2, TILE - 4, TILE - 4, 4).stroke({ color: 0xffffff, alpha: 0.25, width: 1 });

  // Directional chevron
  const cx = wx + TILE / 2;
  const cy = wy + TILE / 2;
  const angle = DIR_ANGLE[b.direction] ?? 0;
  const aw = 5;
  const ah = 7;
  g.moveTo(cx + Math.cos(angle) * ah, cy + Math.sin(angle) * ah)
    .lineTo(cx + Math.cos(angle + Math.PI * 0.75) * aw, cy + Math.sin(angle + Math.PI * 0.75) * aw)
    .lineTo(cx + Math.cos(angle - Math.PI * 0.75) * aw, cy + Math.sin(angle - Math.PI * 0.75) * aw)
    .fill({ color: 0x000000, alpha: 0.5 });

  // Buffer dot — visible when transformer holds an item
  if (b.has_item) {
    g.circle(cx, cy, 4).fill({ color: 0xffffff, alpha: 0.85 });
  }
}

export function createBuildingsLayer(root: Container): BuildingsLayer {
  const container = new Container();
  container.label = "buildings-graphics";
  root.addChild(container);

  const pool = new Map<string, Graphics>();
  let lastTick = -1;

  return {
    draw(snap) {
      const t0 = performance.now();
      if (snap.tick === lastTick) return t0 - t0; // 0 ms — nothing to do
      lastTick = snap.tick;

      const seen = new Set<string>();

      for (const b of snap.buildings) {
        const key = buildingKey(b);
        seen.add(key);

        let g = pool.get(key);
        if (!g) {
          g = new Graphics();
          pool.set(key, g);
          container.addChild(g);
        } else {
          g.clear();
        }

        drawBuilding(g, b);
      }

      // Remove buildings no longer in the snapshot
      for (const [key, g] of pool) {
        if (!seen.has(key)) {
          container.removeChild(g);
          g.destroy();
          pool.delete(key);
        }
      }
      return performance.now() - t0;
    },
  };
}
