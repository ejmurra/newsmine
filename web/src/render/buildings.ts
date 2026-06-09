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
  [BuildingKind.TipLine]:        0xfbbf24, // amber  — producer
  [BuildingKind.FactChecker]:    0x60a5fa, // blue   — transformer
  [BuildingKind.Newsstand]:      0x34d399, // green  — consumer
  [BuildingKind.UndergroundIn]:  0x7c3aed, // violet — underground entrance
  [BuildingKind.UndergroundOut]: 0x6d28d9, // violet — underground exit
  [BuildingKind.Splitter]:       0xf97316, // orange — splitter
  [BuildingKind.Merger]:         0x06b6d4, // cyan   — merger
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

function drawChevron(g: Graphics, cx: number, cy: number, angle: number, fill: number, alpha: number): void {
  const aw = 5, ah = 7;
  g.moveTo(cx + Math.cos(angle) * ah,                    cy + Math.sin(angle) * ah)
   .lineTo(cx + Math.cos(angle + Math.PI * 0.75) * aw,  cy + Math.sin(angle + Math.PI * 0.75) * aw)
   .lineTo(cx + Math.cos(angle - Math.PI * 0.75) * aw,  cy + Math.sin(angle - Math.PI * 0.75) * aw)
   .fill({ color: fill, alpha });
}

// DIR_ANGLE index: N=0 E=1 S=2 W=3
// turn_left:  (dir + 3) % 4
// turn_right: (dir + 1) % 4

function drawBuilding(g: Graphics, b: BuildingView): void {
  const wx = b.tile_x * TILE;
  const wy = b.tile_y * TILE;
  const cx = wx + TILE / 2;
  const cy = wy + TILE / 2;
  const angle = DIR_ANGLE[b.direction] ?? 0;

  if (b.kind === BuildingKind.Splitter || b.kind === BuildingKind.Merger) {
    const color = KIND_COLOR[b.kind]!;
    const isSplitter = b.kind === BuildingKind.Splitter;

    g.roundRect(wx + 2, wy + 2, TILE - 4, TILE - 4, 4).fill({ color, alpha: 0.9 });
    g.roundRect(wx + 2, wy + 2, TILE - 4, TILE - 4, 4).stroke({ color: 0xffffff, alpha: 0.25, width: 1 });

    // Main direction chevron (forward output for splitter, forward output for merger)
    drawChevron(g, cx, cy, angle, 0x000000, 0.5);

    // Side port chevron — smaller, offset toward the side edge.
    // Splitter side = turn_left (output, pointing away). Merger side = turn_right (input, pointing inward).
    const sideDir = isSplitter ? (b.direction + 3) % 4 : (b.direction + 1) % 4;
    const sideAngle = DIR_ANGLE[sideDir] ?? 0;
    const offset = 7;
    const sx = cx + Math.cos(sideAngle) * offset;
    const sy = cy + Math.sin(sideAngle) * offset;
    // Splitter side is output (points out = sideAngle), merger side is input (points in = sideAngle + π)
    const arrowAngle = isSplitter ? sideAngle : sideAngle + Math.PI;
    const aw = 3, ah = 5;
    g.moveTo(sx + Math.cos(arrowAngle) * ah,                    sy + Math.sin(arrowAngle) * ah)
     .lineTo(sx + Math.cos(arrowAngle + Math.PI * 0.75) * aw,  sy + Math.sin(arrowAngle + Math.PI * 0.75) * aw)
     .lineTo(sx + Math.cos(arrowAngle - Math.PI * 0.75) * aw,  sy + Math.sin(arrowAngle - Math.PI * 0.75) * aw)
     .fill({ color: 0x000000, alpha: 0.4 });

    if (b.has_item) {
      g.circle(cx, cy, 4).fill({ color: 0xffffff, alpha: 0.85 });
    }
    return;
  }

  if (b.kind === BuildingKind.UndergroundIn || b.kind === BuildingKind.UndergroundOut) {
    const isIn = b.kind === BuildingKind.UndergroundIn;
    const body = isIn ? 0x7c3aed : 0x6d28d9;

    // Body with violet border
    g.roundRect(wx + 2, wy + 2, TILE - 4, TILE - 4, 4).fill({ color: body, alpha: 0.88 });
    g.roundRect(wx + 2, wy + 2, TILE - 4, TILE - 4, 4).stroke({ color: 0xa78bfa, alpha: 0.7, width: 1.5 });

    // Direction chevron in accent
    drawChevron(g, cx, cy, angle, 0xa78bfa, 0.95);

    // Small indicator dot: bottom of tile for In (going under), top for Out (coming up)
    const dotY = isIn ? wy + TILE - 7 : wy + 7;
    g.circle(cx, dotY, 2.5).fill({ color: 0xe9d5ff, alpha: 0.9 });

    if (b.has_item) {
      g.circle(cx, cy, 4).fill({ color: 0xffffff, alpha: 0.85 });
    }
    return;
  }

  const color = KIND_COLOR[b.kind] ?? 0xaaaaaa;

  // Filled rounded rectangle body
  g.roundRect(wx + 2, wy + 2, TILE - 4, TILE - 4, 4).fill({ color, alpha: 0.9 });
  g.roundRect(wx + 2, wy + 2, TILE - 4, TILE - 4, 4).stroke({ color: 0xffffff, alpha: 0.25, width: 1 });

  // Directional chevron
  drawChevron(g, cx, cy, angle, 0x000000, 0.5);

  // Buffer dot — visible when transformer holds an item
  if (b.has_item) {
    g.circle(cx, cy, 4).fill({ color: 0xffffff, alpha: 0.85 });
  }
}

const MAX_UNDERGROUND_DISTANCE = 6;
const DIR_DELTA = [
  [0, -1], // North
  [1,  0], // East
  [0,  1], // South
  [-1, 0], // West
] as const;

/** Draw semi-transparent tunnel channels between paired underground buildings. */
function drawTunnels(g: Graphics, buildings: BuildingView[]): void {
  g.clear();
  const byPos = new Map<string, BuildingView>();
  for (const b of buildings) byPos.set(`${b.tile_x},${b.tile_y}`, b);

  for (const b of buildings) {
    if (b.kind !== BuildingKind.UndergroundIn) continue;
    const [dx, dy] = DIR_DELTA[b.direction] ?? [0, 0];
    for (let i = 1; i <= MAX_UNDERGROUND_DISTANCE; i++) {
      const nx = b.tile_x + dx * i;
      const ny = b.tile_y + dy * i;
      const candidate = byPos.get(`${nx},${ny}`);
      if (candidate?.kind === BuildingKind.UndergroundOut && candidate.direction === b.direction) {
        // Draw tunnel channel
        const x1 = (b.tile_x + 0.5) * TILE;
        const y1 = (b.tile_y + 0.5) * TILE;
        const x2 = (nx + 0.5) * TILE;
        const y2 = (ny + 0.5) * TILE;
        g.moveTo(x1, y1).lineTo(x2, y2)
         .stroke({ color: 0xa78bfa, alpha: 0.25, width: TILE * 0.5 });
        g.moveTo(x1, y1).lineTo(x2, y2)
         .stroke({ color: 0xa78bfa, alpha: 0.55, width: 2 });
        break;
      }
      if (candidate?.kind === BuildingKind.UndergroundIn && candidate.direction === b.direction) break;
    }
  }
}

export function createBuildingsLayer(root: Container): BuildingsLayer {
  const container = new Container();
  container.label = "buildings-graphics";
  root.addChild(container);

  // Tunnel channels sit behind individual building tiles.
  const tunnelG = new Graphics();
  container.addChild(tunnelG);

  const pool = new Map<string, Graphics>();
  let lastTick = -1;

  return {
    draw(snap) {
      const t0 = performance.now();
      if (snap.tick === lastTick) return t0 - t0;
      lastTick = snap.tick;

      // Redraw tunnel connectors whenever layout changes (grid_version guards
      // the cold snapshot, but buildings already only redraw on tick change).
      drawTunnels(tunnelG, snap.buildings);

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
