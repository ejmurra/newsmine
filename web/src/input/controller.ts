// Input controller. The single owner of DOM event listeners and the only
// thing that pushes intents into the sim.
//
// Translation strategy:
//   1. raw DOM events → device-level state (pointer.ts, keyboard.ts)
//   2. device state + camera + current tool mode → high-level InputIntents
//   3. push intents into sim.applyInput
//
// "Tool mode" (place-belt, place-building, demolish, select) is owned here.
// The toolbar UI dispatches `setTool(kind)` to flip the mode.

import type { Camera } from "@/engine/camera";
import type { Sim } from "@/wasm/bridge";
import type { BuildingKind, InputIntent } from "./intents";
import { attachPointer } from "./pointer";
import { attachKeyboard, type Keyboard } from "./keyboard";

export type Tool =
  | { kind: "select" }
  | { kind: "demolish" }
  | { kind: "place-building"; building: BuildingKind }
  | { kind: "place-belt"; tier: number };

export interface InputController {
  setTool(tool: Tool): void;
  /** Apply WASD camera pan for this frame. Call once per frame before rendering. */
  updateCamera(dtSeconds: number): void;
  destroy(): void;
}

interface Opts {
  target: HTMLCanvasElement;
  camera: Camera;
  sim: Sim;
}

const TILE_SIZE = 32;

export function createInputController({ target, camera, sim }: Opts): InputController {
  let tool: Tool = { kind: "select" };

  const send = (intent: InputIntent) => sim.applyInput(intent);

  const detachPointer = attachPointer(target, {
    onHover: (sx, sy) => {
      const w = camera.screenToWorld(sx, sy);
      send({ Hover: { tile: { x: Math.floor(w.x / TILE_SIZE), y: Math.floor(w.y / TILE_SIZE) } } });
    },
    onTap: (sx, sy) => {
      const w = camera.screenToWorld(sx, sy);
      const tile = { x: Math.floor(w.x / TILE_SIZE), y: Math.floor(w.y / TILE_SIZE) };
      switch (tool.kind) {
        case "place-building":
          send({ PlaceBuilding: { kind: tool.building, tile, rotation: "North" } });
          break;
        case "demolish":
          send({ Demolish: { tile } });
          break;
        case "place-belt":
          // Drag handling promotes single-tap to a 1-cell segment for now.
          send({ PlaceBeltSegment: { from: tile, to: tile, tier: tool.tier } });
          break;
        case "select":
          // TODO: selection intent.
          break;
      }
    },
    onDrag: (dxScreen, dyScreen) => {
      camera.pan(dxScreen, dyScreen);
    },
    onWheel: (sx, sy, dy) => {
      camera.zoomAt(sx, sy, dy < 0 ? 1.1 : 1 / 1.1);
    },
  });

  const kb: Keyboard = attachKeyboard({
    onSpeed: (mult) => send({ SetSimSpeed: { multiplier: mult } }),
  });

  return {
    setTool(next) {
      tool = next;
    },
    updateCamera(dt) {
      const { dx, dy } = kb.cameraVelocity(dt);
      if (dx !== 0 || dy !== 0) camera.pan(dx, dy);
    },
    destroy() {
      detachPointer();
      kb.destroy();
    },
  };
}
