// Frame loop. Pixi has its own Ticker, but driving the sim from a plain
// requestAnimationFrame callback keeps the contract dead simple: we own
// dt, and we decide when to call into wasm.

export type FrameCallback = (dtSeconds: number) => void;

const MAX_DT = 1 / 15; // clamp big stalls (tab switch, GC) to 15fps minimum.

export function startFrameLoop(onFrame: FrameCallback): () => void {
  let last = performance.now();
  let raf = 0;
  let stopped = false;

  const step = (now: number) => {
    if (stopped) return;
    const dt = Math.min(MAX_DT, (now - last) / 1000);
    last = now;
    onFrame(dt);
    raf = requestAnimationFrame(step);
  };
  raf = requestAnimationFrame(step);

  return () => {
    stopped = true;
    cancelAnimationFrame(raf);
  };
}
