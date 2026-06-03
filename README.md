# NewsMine

Browser factory game. Game logic in Rust → WebAssembly; rendering in PixiJS / WebGL.

See `GAME_DESIGN.md` for the design.

## Architecture

```
┌──────────────────────────────────────────────────────────────────────┐
│                         web/  (TypeScript)                           │
│                                                                      │
│   input/ ──► input intents ──┐                                       │
│                              ▼                                       │
│                       wasm/bridge.ts ◄── frame snapshot ──► render/  │
│                              ▲                              │  ui/   │
│                              │                              ▼        │
│                       engine/ (Pixi v8, frame loop, camera, assets)  │
└──────────────────────────────│───────────────────────────────────────┘
                               │ wasm-bindgen
┌──────────────────────────────▼───────────────────────────────────────┐
│                  crates/newsmine-wasm                                │
│   thin wasm-bindgen wrapper: NewsMine { tick, applyInput, snapshot } │
└──────────────────────────────│───────────────────────────────────────┘
                               │
┌──────────────────────────────▼───────────────────────────────────────┐
│                  crates/newsmine-core                                │
│   pure deterministic sim. hecs ECS, fixed-timestep clock,            │
│   input intents in, frame snapshot out. No browser/wasm deps.        │
└──────────────────────────────────────────────────────────────────────┘
```

### Why this shape

- **One source of truth.** All game state lives in `newsmine-core`. The renderer is read-only against frame snapshots; the input controller is write-only via typed intents. JS never holds gameplay state of its own.
- **Pure sim, testable natively.** `newsmine-core` doesn't depend on wasm-bindgen, so `cargo test` runs the full simulation without a browser.
- **Determinism by design.** A fixed-timestep `SimClock` decouples sim rate (30 Hz) from display rate. Input is queued, time is stepped, snapshots are read — that order, every frame.
- **Swap-friendly bridge.** `web/src/wasm/bridge.ts` is the only file that imports the wasm package directly. Moving the sim into a Web Worker (and posting intents/snapshots over `postMessage`) is a one-file change.
- **Render layer composition.** `render/world.ts` orchestrates four sublayers (tiles, belts, buildings, overlay), each in its own Container, drawn under the camera world. UI chrome (HUD, toolbar, codex) is plain DOM mounted on top — accessibility, copy-paste, and crisp text for free.

### Directory map

```
crates/
  newsmine-core/      pure simulation
    src/
      lib.rs          Game struct: tick / apply_input / snapshot
      world.rs        SimWorld (hecs World + grid + seed)
      grid.rs         tile-grid spatial index (stub)
      components.rs   ECS components (Building, Belt, Item, ...)
      systems.rs      run_fixed / run_variable schedulers
      time.rs         fixed-timestep SimClock
      input.rs        InputIntent enum
      snapshot.rs     FrameSnapshot for the renderer
  newsmine-wasm/      wasm-bindgen bridge crate
    src/lib.rs        NewsMine { new, tick, applyInput, snapshot }

web/
  index.html
  vite.config.ts
  tsconfig.json
  package.json
  src/
    main.ts           entry point
    app.ts            composition root, wires all subsystems
    engine/
      pixi.ts         Application bootstrap (WebGL, DPR, resize)
      loop.ts         requestAnimationFrame driver
      assets.ts       Pixi v8 Assets bundles
      camera.ts       2D camera / world container / screenToWorld
    wasm/
      bridge.ts       sole importer of the wasm package
      types.ts        TS mirrors of serde-shaped Rust types
    render/
      world.ts        orchestrates render sublayers
      tiles.ts        tile / beat-tile background
      belts.ts        belts + items-on-belts
      buildings.ts    building sprites
      overlay.ts      hover, preview, throughput debug
    input/
      controller.ts   tool mode + intent dispatch
      pointer.ts      pointer event normalization
      keyboard.ts     key bindings
      intents.ts      re-export of wire types
    ui/
      hud.ts          DOM HUD
      toolbar.ts      DOM build toolbar
      codex.ts        recipe browser
```

## Prerequisites

- Rust (stable) with `wasm32-unknown-unknown`. The `rust-toolchain.toml` in the repo root pins this; running any cargo command will install it automatically.
- [`wasm-pack`](https://rustwasm.github.io/wasm-pack/) — `cargo install wasm-pack`.
- Node.js 20+.

## Develop

```bash
cd web
npm install
npm run dev          # builds wasm in debug, serves at http://localhost:5173
```

`npm run dev` builds the wasm package first, then starts Vite. Edit Rust → re-run `npm run wasm:build` (or restart `npm run dev`).

## Build

```bash
cd web
npm run build        # wasm release build, tsc --noEmit, vite build
```

## Test the sim natively

```bash
cargo test -p newsmine-core
```

## Adding a new feature, end-to-end

1. **Components / systems** in `crates/newsmine-core` (`components.rs`, `systems.rs`).
2. **Snapshot** field in `crates/newsmine-core/src/snapshot.rs` if the renderer needs to see it.
3. **Mirror** the type in `web/src/wasm/types.ts`.
4. **Render** it in the appropriate `web/src/render/*.ts` sublayer.
5. **Input intent** in `crates/newsmine-core/src/input.rs` (and the TS mirror) if the player can trigger it.
6. **Dispatch** from `web/src/input/controller.ts`.

## Open architecture questions

- **Worker offload.** Sim on the main thread is fine until belt/item counts climb. When we hit a render-blocking sim cost, move `NewsMine` into a Worker and switch `bridge.ts` to `postMessage`. Snapshots become transferable `ArrayBuffer`s; intents become serialized messages.
- **Snapshot format at scale.** `serde-wasm-bindgen` is convenient but allocates per-frame. For hot fields (item positions when there are 10k+ items), expose a pointer + length on the `NewsMine` instance and read directly into a `Float32Array` view of wasm memory.
- **WebGPU.** Pixi v8 supports WebGPU; we've pinned `preference: "webgl"` in `engine/pixi.ts` for compatibility. Flip to `"webgpu"` once browser support meets our floor.
