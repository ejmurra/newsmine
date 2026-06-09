// App composition root.
//
// Owns the lifetimes of every subsystem and threads them together. Nothing
// here implements game logic — it just wires:
//
//   sim (wasm)  ←  input intents  ←  input controller  ←  DOM events
//                  ↓
//              render snapshot  →  render layer  →  Pixi stage
//
// Render and input never talk to each other directly: both sides go through
// the wasm bridge. That keeps the contract explicit and the sim authoritative.

import { createPixiApp } from "./engine/pixi";
import { startFrameLoop } from "./engine/loop";
import { createCamera } from "./engine/camera";
import { loadAssets } from "./engine/assets";
import { PerfSampler } from "./engine/perf";
import { createWasmBridge } from "./wasm/bridge";
import { createInputController } from "./input/controller";
import { createWorldRenderer } from "./render/world";
import { createMenu } from "./ui/menu";
import { createConsole, type FrameTimings } from "./ui/console";
import { createBuildBadge } from "./ui/build-badge";

interface AppHosts {
  appHost: HTMLElement;
  uiHost: HTMLElement;
}

export async function startApp({ appHost, uiHost }: AppHosts): Promise<void> {
  const perf = new PerfSampler();
  const sim = await createWasmBridge({ seed: 1n });

  const savedScenario = localStorage.getItem("newsmine-scenario");
  if (savedScenario) {
    try { sim.loadScenario(savedScenario); } catch { /* unknown id, ignore */ }
  }

  const pixi = await createPixiApp(appHost);
  await loadAssets(pixi);

  const camera = createCamera(pixi);
  const renderer = createWorldRenderer(pixi, camera);

  const input = createInputController({
    target: pixi.canvas,
    camera,
    sim,
  });

  const menu = createMenu(uiHost, sim);
  const devConsole = createConsole(uiHost, perf);
  createBuildBadge(uiHost, sim.buildInfo);

  let timeScale = 1;

  devConsole.register("timescale", (args) => {
    if (!args[0]) return `timescale: ${timeScale}`;
    const v = parseFloat(args[0]);
    if (isNaN(v) || v < 0) return "usage: timescale <number ≥ 0>  (0 = pause)";
    timeScale = v;
    return `timescale: ${v}`;
  });

  devConsole.register("pause",  () => { timeScale = 0; return "paused  (timescale 0)"; });
  devConsole.register("resume", () => { timeScale = 1; return "resumed (timescale 1)"; });

  devConsole.register("scenario", (args) => {
    if (!args[0]) {
      const list = sim.listScenarios();
      return list.map((s) => `  ${s.id.padEnd(18)} ${s.name}`).join("\n");
    }
    try {
      sim.loadScenario(args[0]);
      return `loaded: ${args[0]}`;
    } catch (e) {
      return `error: ${e}`;
    }
  });

  startFrameLoop((dt) => {
    input.updateCamera(dt);
    perf.record(dt * 1000);

    performance.mark("sim-start");
    sim.tick(dt * timeScale);
    performance.mark("sim-end");
    performance.measure("sim", "sim-start", "sim-end");

    const snap = sim.snapshot();
    const items = sim.itemsView(); // zero-copy view; read before next tick

    performance.mark("render-start");
    const renderTimings = renderer.draw(snap, items);
    performance.mark("render-end");
    performance.measure("render", "render-start", "render-end");

    const timings: FrameTimings = {
      simMs:       performance.getEntriesByName("sim", "measure").at(-1)?.duration ?? 0,
      hotMs:       snap.hotMs,
      coldMs:      snap.coldMs,
      beltSyncMs:  renderTimings.beltSyncMs,
      itemSyncMs:  renderTimings.itemSyncMs,
      buildingsMs: renderTimings.buildingsMs,
      timeScale,
    };

    menu.draw(snap);
    devConsole.onFrame(snap, items, timings);
  });

  // Keep references alive against GC.
  void input;
  void menu;
  void devConsole;
}
