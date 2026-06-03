// PixiJS v8 application bootstrap.
//
// One Application instance for the whole game. Layers are added as Containers
// onto `app.stage` by the render layer; this module only handles construction,
// resize, and DPR.

import { Application } from "pixi.js";

export interface PixiApp {
  app: Application;
  canvas: HTMLCanvasElement;
}

export async function createPixiApp(host: HTMLElement): Promise<PixiApp> {
  const app = new Application();

  await app.init({
    background: "#0d0d12",
    antialias: false, // pixel-art-friendly; flip later if we go vector.
    resolution: window.devicePixelRatio || 1,
    autoDensity: true,
    resizeTo: host,
    preference: "webgpu", // PixiJS v8 prefers webgpu by default; pin to webgl
                         // until WebGPU support is universal in target browsers.
  });

  host.appendChild(app.canvas);

  // Resize handled by `resizeTo`; if we later need bespoke layout, replace.
  return { app, canvas: app.canvas as HTMLCanvasElement };
}
