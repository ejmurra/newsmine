// Single typed wrapper around the wasm-pack output. Everything else imports
// `Sim` from here — never the raw `@wasm/...` path.
//
// Build variant is selected via localStorage('newsmine-build') and survives
// page refreshes. Vite bundles both wasm/newsmine_wasm and wasm-seq/newsmine_wasm
// as separate lazy chunks; only the active variant is loaded at runtime.

import type { InputIntent, FrameSnapshot, BeltView, BuildingView, ScenarioInfo } from "./types";

export interface BuildInfo {
  variant: "parallel" | "sequential";
  /** Threads passed to initThreadPool; 0 for sequential builds. */
  threads: number;
}

export interface SnapshotTimings { hotMs: number; coldMs: number }

export interface Sim {
  buildInfo: BuildInfo;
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

const STORAGE_KEY = "newsmine-build";

export function getStoredVariant(): "parallel" | "sequential" {
  return (localStorage.getItem(STORAGE_KEY) as "parallel" | "sequential") ?? "parallel";
}

/** Store choice and reload. Call from the build-switcher UI. */
export function switchBuild(v: "parallel" | "sequential"): void {
  localStorage.setItem(STORAGE_KEY, v);
  location.reload();
}

export async function createWasmBridge(opts: BridgeOpts): Promise<Sim> {
  const variant = getStoredVariant();

  // Dynamic import so Vite bundles both as separate lazy chunks and only the
  // active variant is fetched at runtime.
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const wasmMod: any = variant === "parallel"
    ? await import("@wasm/newsmine_wasm")
    : await import("@wasm-seq/newsmine_wasm");

  const wasmOut = await wasmMod.default();

  let threads = 0;
  if (typeof wasmMod.initThreadPool === "function") {
    threads = Math.min(navigator.hardwareConcurrency ?? 4, 8);
    await wasmMod.initThreadPool(threads);
  }

  const buildInfo: BuildInfo = { variant, threads };
  const game = new wasmMod.NewsMine(opts.seed);

  // Cache the cold (belt layout) snapshot. Only rebuilds when grid_version
  // changes — i.e. on scenario load or tile placement, not on every tick.
  let cold: ColdSnap = { camera_hint: null, belts: [] };
  let lastColdVersion = -1;

  return {
    buildInfo,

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
      localStorage.setItem("newsmine-scenario", id);
      lastColdVersion = -1;
      game.loadScenario(id);
    },

    listScenarios: () => game.listScenarios() as ScenarioInfo[],
  };
}
