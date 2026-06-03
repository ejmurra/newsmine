// Single typed wrapper around the wasm-pack output. Everything else imports
// `Sim` from here — never the raw `@wasm/...` path.

import init, { NewsMine } from "@wasm/newsmine_wasm";
import type { InputIntent, FrameSnapshot, BeltView, BuildingView, ScenarioInfo } from "./types";

export interface SnapshotTimings { hotMs: number; coldMs: number }

export interface Sim {
  tick(dtSeconds: number): void;
  applyInput(intent: InputIntent): void;
  /**
   * Merged per-frame snapshot. Internally calls snapshotHot() every frame
   * and snapshotCold() only when the tick advances. Returns FrameSnapshot
   * augmented with `hotMs`/`coldMs` so callers can observe serde costs
   * without a separate measurement call.
   */
  snapshot(): FrameSnapshot & SnapshotTimings;
  /**
   * Zero-copy view into WASM linear memory for item positions.
   * Call immediately after snapshot() — before any call that could grow
   * the buffer. Layout per item (ITEM_STRIDE f32s): [x, y, kind, cred_norm].
   */
  itemsView(): Float32Array;
  /** Reset world and load a named scenario. Throws if id is unknown. */
  loadScenario(id: string): void;
  /** All registered scenarios. */
  listScenarios(): ScenarioInfo[];
}

// Internal shapes returned by the split WASM calls.
interface HotSnap  {
  tick: number;
  alpha: number;
  hud: { reach: number };
  grid_version: number;
  buildings: BuildingView[];
}
interface ColdSnap { camera_hint: null; belts: BeltView[] }

interface BridgeOpts {
  seed: bigint;
}

export async function createWasmBridge(opts: BridgeOpts): Promise<Sim> {
  const wasmOut = await init();
  const game = new NewsMine(opts.seed);

  // Cache the cold (belt layout) snapshot. Only rebuilds when grid_version
  // changes — i.e. on scenario load or tile placement, not on every tick.
  let cold: ColdSnap = { camera_hint: null, belts: [] };
  let lastColdVersion = -1;

  return {
    tick: (dt) => game.tick(dt),
    applyInput: (intent) => game.applyInput(intent as unknown as object),

    snapshot() {
      const t0 = performance.now();
      const hot = game.snapshotHot() as HotSnap;
      const t1 = performance.now();
      if (hot.grid_version !== lastColdVersion) {
        lastColdVersion = hot.grid_version;
        cold = game.snapshotCold() as ColdSnap;
      }
      const t2 = performance.now();
      return { ...hot, ...cold, hotMs: t1 - t0, coldMs: t2 - t1 } as FrameSnapshot & SnapshotTimings;
    },

    itemsView() {
      const ptr = game.itemsPtr();
      const len = game.itemsLen();
      return new Float32Array(wasmOut.memory.buffer, ptr, len);
    },

    loadScenario(id) {
      lastColdVersion = -1; // Rust already bumps grid_version; this is belt-and-suspenders
      game.loadScenario(id);
    },

    listScenarios: () => game.listScenarios() as ScenarioInfo[],
  };
}
