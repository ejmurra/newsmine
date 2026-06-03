# NewsMine — Architecture

This document describes the technical architecture of NewsMine. It records *why* decisions were made, not just what they are.

---

## Stack

| Layer | Technology |
|---|---|
| Simulation | Rust (no ECS framework — custom `TileGrid` + `SimWorld`) |
| WASM bridge | wasm-bindgen, serde-wasm-bindgen |
| Rendering | TypeScript, Pixi.js v8 (WebGPU primary, WebGL fallback) |
| Build | wasm-pack, Vite |

---

## Simulation Loop

The game runs a **fixed-step simulation at 30 Hz**, decoupled from the render framerate via an accumulator in `SimClock`. The simulation is deterministic regardless of display refresh rate.

- `run_fixed()` — called at 30 Hz; belt advance and building tick live here
- `run_variable(dt)` — called once per frame; reserved for visual-only state
- `alpha` — a [0, 1) interpolation factor exposed in the snapshot; the renderer lerps item positions between ticks for smooth 60fps motion at 30Hz sim rate

The accumulator caps at 0.25s to prevent spiral-of-death after tab pause.

**Files:** `crates/newsmine-core/src/time.rs`, `crates/newsmine-core/src/systems.rs`

---

## Entity Model

`SimWorld` holds a `TileGrid` and a (currently sparse) `hecs::World` for future ECS use. All active game objects — both belts and buildings — live in `TileGrid` chunks, not as ECS entities.

**Buildings** are stored as `BuildingState` values in `TileGrid` tiles. They are few in count, accessed by tile position, and have complex heterogeneous state (timers, recipe slots, input/output buffers).

**Belt tiles** are stored as `Belt` values in `TileGrid` tiles. Items are not separate entities — they live inline as compact `SlotCell` arrays on the belt:

```rust
pub struct Belt {
    pub tier: u8,
    pub direction: Direction,
    pub slots: [SlotCell; SLOTS_PER_BELT],  // 4 × 2 bytes = 8 bytes
    #[serde(skip)]
    pub just_arrived: u8,   // bitmask: bit N set when slot N received a cross-tile transfer this tick
}

pub struct SlotCell {
    pub kind: u8,   // ItemKind discriminant; 0xFF = empty sentinel
    pub cred: u8,   // credibility 0–100
}
```

`prev_pos` (world-space position at last tick, used for lerp) is **not** stored in `SlotCell`. It lives in a parallel `Chunk::belt_prev: Vec<[Vec2; SLOTS_PER_BELT]>`, indexed by `[tile_local_idx][slot_idx]`. This keeps `Belt` at ~12 bytes (down from ~72 bytes when `prev_pos: Vec2` was inline in `Option<SlotItem>`). At monster scale (100k tiles), the advance loop's working set drops from ~7.2 MB to ~1.2 MB — the difference between DRAM misses and L3 residency.

`SlotItem` (with `prev_pos`) is only constructed when something actually needs it: the building pull animation and the `FactChecker` buffer. It is never allocated during the belt advance hot path.

**Files:** `crates/newsmine-core/src/components.rs`, `crates/newsmine-core/src/world.rs`

---

## Grid and Spatial Index

`TileGrid` uses **16×16 tile chunks** stored in a `HashMap<ChunkCoord, Chunk>`:

```
TileGrid: HashMap<ChunkCoord, Chunk>
Chunk: {
    tiles:     Vec<Option<TileKind>>        // 256 slots, flat 16×16
    belt_prev: Vec<[Vec2; SLOTS_PER_BELT]>  // prev-positions, same indexing
}
TileKind: Belt(Belt) | Building(BuildingState)
```

`belt_prev` is stored as a parallel `Vec` alongside `tiles` so the advance hot path (which only touches `tiles`) never loads `prev_pos` data into cache. The two fields are accessed together only in `record_prev_positions` (fused into Stage C — see Belt Advancement) and `build_hot`. Keeping them separate also enables safe split borrows, which is required for `par_iter_mut` parallelism (see Rayon section below).

**Files:** `crates/newsmine-core/src/grid.rs`

---

## Belt Advancement

`belts::advance()` runs once per fixed tick in three stages to avoid ordering artifacts:

**Stage A — collect pending tile-boundary transfers (read-only, parallel)**
Iterates all chunks/tiles. For each tile where `slots[SLOTS_PER_BELT-1]` is occupied, checks if the next tile has a free receiving slot. Appends `(from_tile, to_tile, target_slot)` tuples to `SimWorld::belt_transfers` (a reused `Vec` to avoid per-tick allocation). Parallelized with `par_iter` in the `parallel` feature build; sequential path uses `std::mem::take` to borrow `belt_transfers` while iterating `grid.chunks`.

**Stage B — apply cross-tile transfers; mark `just_arrived` (sequential)**
For each transfer tuple, moves the `SlotCell` from the source front slot to the target slot on the receiving tile. Sets the corresponding bit in `belt.just_arrived`. Sequential because this is the only stage with cross-chunk writes.

**Stage C + record_prev — shift within-tile slots; write prev-positions (parallel)**
Handled by `stage_c_and_record_prev(coord, chunk)`. For each belt tile:
1. Runs `tier_speed(tier)` shift passes (T2 = 2, T3 = 4). Skips any slot where `just_arrived` bit is set to prevent double-advance. Clears `just_arrived`.
2. Records each occupied slot's final world position into `chunk.belt_prev[i][slot_idx]`.

Fusing Stage C and `record_prev` into one chunk scan saves one full iteration over all tiles per tick (previously a separate `record_prev_positions()` pass ran before `advance()`). Parallelized with `par_iter_mut` in the `parallel` feature build — safe because each chunk owns its `tiles` and `belt_prev` exclusively.

### Why this design

The previous implementation used `belt_tile_positions()` twice per tick plus a `received: HashMap<IVec2, usize>` (~524 KB at titan scale) rebuilt each tick. On titan (30,240 tiles) this produced ~65ms/tick. Three iterations of optimization:

1. Replace `belt_tile_positions()` + received HashMap with `iter_belt_tiles_mut()` + `just_arrived` bitmask → titan sim 65ms → ~3ms
2. Split `prev_pos` out of `Belt.slots` into `Chunk::belt_prev` (SlotCell 2 bytes vs Option\<SlotItem\> 16 bytes) → monster sim 80ms → ~70ms (cache pressure reduction)
3. Fuse `record_prev_positions` into Stage C (3 chunk scans → 2 per tick) → monster sim 70ms → ~68ms

**Files:** `crates/newsmine-core/src/systems.rs`, `crates/newsmine-core/src/grid.rs`

---

## Rayon Parallelism

Belt stages A and C+record_prev are parallelized using Rayon behind a compile-time feature flag:

```toml
# crates/newsmine-core/Cargo.toml
[features]
parallel = ["dep:rayon"]
```

Both parallel and sequential paths compile cleanly. The `parallel` feature is wired through to `newsmine-wasm` (see Build section). Stage B remains sequential — it has cross-chunk write dependencies that cannot be safely parallelized without locking.

**Why per-chunk parallelism is safe:** Each `Chunk` owns its `tiles` and `belt_prev` as separate `Vec` fields. `par_iter_mut()` over the chunk `HashMap` gives each Rayon thread exclusive ownership of one chunk at a time. No chunk reads or writes another chunk's data during Stage C. Stage A uses `par_iter` (read-only) across chunks, with each thread accumulating into a local `Vec` that is then merged via `flat_map(...).collect()`.

**Why raw-pointer parallelism would not work:** Casting `&Belt` to `*mut Belt` and mutating through it violates Rust's aliasing rules (UB even if correct in practice) and produces a `!Send` type, blocking Rayon's `Send` bounds. The chunk-level split borrow is the correct approach.

**Files:** `crates/newsmine-core/src/systems.rs`, `crates/newsmine-core/Cargo.toml`

---

## WASM Bridge

Each frame the simulation produces a snapshot the renderer consumes. The snapshot is **split into hot and cold paths** based on how frequently the data changes.

### Hot snapshot — every frame

`snapshot_hot()` is called every render frame (~60 Hz). It:
1. Fills a pre-allocated `Vec<f32>` (`items_buf`) with interpolated item positions for all belt slots and arriving building items
2. Returns a lightweight `HotSnapshot` (tick, alpha, hud, `grid_version`, building dynamic state)

Items buffer layout (4 f32s per item): `[x, y, kind_f32, credibility_norm, ...]`

The JS side reads this as a zero-copy typed-array view into WASM linear memory:
```typescript
const ptr = game.itemsPtr();
const len = game.itemsLen();
const items = new Float32Array(wasmOut.memory.buffer, ptr, len);
```

### Cold snapshot — on layout change only

`snapshot_cold()` is called only when `hot.grid_version !== lastColdVersion`. It serializes belt tile positions, directions, and tiers. `grid_version` is a monotone `u64` on `Game`, incremented on scenario load or tile mutation. Included in every `HotSnapshot` so the JS bridge can compare cheaply.

### Dual WASM builds

Two compiled variants are maintained:

| Variant | Toolchain | Feature | Output dir | Rayon |
|---|---|---|---|---|
| `parallel` | nightly + `-Z build-std` | `parallel` | `web/wasm/` | yes (SharedArrayBuffer required) |
| `sequential` | stable | *(none)* | `web/wasm-seq/` | no |

Both produce the same JS/WASM interface. The parallel build requires COOP/COEP headers for `SharedArrayBuffer` access — these are set in `vite.config.ts` for dev.

`bridge.ts` reads the active variant from `localStorage('newsmine-build')` at init time and dynamically imports the appropriate module:
```typescript
const wasmMod: any = variant === "parallel"
  ? await import("@wasm/newsmine_wasm")
  : await import("@wasm-seq/newsmine_wasm");
```

`initThreadPool` (wasm-bindgen-rayon) is re-exported from `newsmine-wasm` only in the `parallel` feature build. The bridge detects it at runtime: `if (typeof wasmMod.initThreadPool === "function")`.

**Files:** `crates/newsmine-core/src/snapshot.rs`, `crates/newsmine-wasm/src/lib.rs`, `web/src/wasm/bridge.ts`

---

## Build System

```
npm run wasm:build:parallel    # nightly, +atomics, --features parallel → web/wasm/
npm run wasm:build:sequential  # stable → web/wasm-seq/
npm run wasm:build:all         # both in sequence
npm run dev                    # wasm:build:parallel + vite
```

The parallel build requires:
- `rustup toolchain nightly` with `rust-src` component
- `RUSTFLAGS="-C target-feature=+atomics,+bulk-memory,+mutable-globals"`
- `-Z build-std=std,panic_abort`
- `wasm-opt = ["-O3", "--enable-threads", "--enable-bulk-memory"]` (set in `newsmine-wasm/Cargo.toml` metadata)

`npm run dev` rebuilds both variants before starting Vite.

**Files:** `web/package.json`, `crates/newsmine-wasm/Cargo.toml`, `scripts/build-wasm-parallel.sh`

---

## Rendering

Pixi.js v8 with a layered container hierarchy. The camera is a `world: Container` whose `x`, `y`, and `scale` are modified for pan/zoom. All layer containers are children of `camera.world`.

| Layer | Contents | Pixi type |
|---|---|---|
| Tiles | Background grid | `Container` |
| Belts | Belt segment sprites | `Container` (Sprite pool) |
| Items | All moving items | Single instanced `Mesh` |
| Buildings | Building sprites | `Container` (pooled by tile) |
| Overlay | Hover, selection | `Container` |

### Belt sprites

12 `RenderTexture`s are baked at startup (3 tiers × 4 directions) using `Graphics`. Belt sprites are reconciled with `snap.belts` in a pool keyed by `"tileX,tileY"`. Sync only runs when `snap.grid_version` changes.

### Instanced items renderer

All items are rendered with a **single draw call** using a Pixi v8 `Mesh` with instanced geometry.

**Setup (one-time):**
- Base geometry: 8-triangle fan circle (24 vertices × 2 floats), static `Buffer`
- Instance data: pre-allocated `Float32Array(250_000 × 3)` backed by a `VERTEX | COPY_DST` `Buffer`
- Instance attributes: `aOffset` (x, y — `float32x2`, `instance: true`) and `aKind` (kind — `float32`, `instance: true`)
- Shader: custom WGSL (WebGPU) + GLSL (WebGL) with `kindColor()` mapping 11 item kinds to RGB constants

**Per-frame update:**
```typescript
for (let i = 0; i < count; i++) {
  instanceData[i*3]   = items[i*ITEM_STRIDE + ITEM_X];
  instanceData[i*3+1] = items[i*ITEM_STRIDE + ITEM_Y];
  instanceData[i*3+2] = items[i*ITEM_STRIDE + ITEM_KIND];
}
instanceBuf.update(count * 3 * 4);
geometry.instanceCount = count;
```

At titan scale (60,480 items) this dropped items render from ~6.5ms JS + ~14ms GPU to ~0.1–0.2ms.

### Camera transform in custom shaders

Pixi v8 provides two uniform groups to custom mesh shaders:
- `@group(0) @binding(0)` — `GlobalUniforms`: projection matrix, render-group world transform
- `@group(1) @binding(0)` — `LocalUniforms`: the mesh's own accumulated scene-graph transform

`LocalUniforms.uTransformMatrix` carries the camera pan/zoom because `itemMesh` is a child of `camera.world`. The vertex transform multiplies all three:
```wgsl
let clip = globalUniforms.uProjectionMatrix
         * globalUniforms.uWorldTransformMatrix
         * localUniforms.uTransformMatrix
         * vec3f(worldPos, 1.0);
```

`autoAssignLocalUniforms` only fires if the WGSL declares `@group(1) @binding(0) var<uniform> localUniforms`. Omitting this causes items to render at fixed screen positions regardless of camera.

**Files:** `web/src/render/world.ts`, `web/src/render/belts.ts`

---

## UI and Session Persistence

The `#ui` overlay sits above the Pixi canvas (`pointer-events: none` on the container; re-enabled per child).

| Component | File | Description |
|---|---|---|
| Dev console | `ui/console.ts` | Toggle with `` ` ``; `stats` command shows perf overlay |
| Scenario menu | `ui/menu.ts` | Scenario selector |
| Build badge | `ui/build-badge.ts` | Bottom-right; shows active WASM variant + thread count; click to switch |

Three values persist across page loads via `localStorage`:

| Key | Written by | Read by |
|---|---|---|
| `newsmine-build` | build-badge switcher | `bridge.ts` at init |
| `newsmine-scenario` | `bridge.ts` on every `loadScenario` | `app.ts` after bridge init |
| `newsmine-stats` | `stats` command toggle | `console.ts` at init |

Switching builds stores the variant, then `location.reload()`. On reload, the bridge loads the correct WASM module, then `app.ts` restores the last scenario. Stats panel visibility is applied immediately on console init without requiring a command.

**Files:** `web/src/ui/build-badge.ts`, `web/src/ui/console.ts`, `web/src/wasm/bridge.ts`, `web/src/app.ts`

---

## Performance Profiles

### Titan (~30,240 tiles, ~60,480 items, sequential build)

| Metric | Value |
|---|---|
| Frame time | ~9.5ms (~105fps) |
| Sim (fixed tick) | ~2.5–3ms |
| Snap hot | ~0.8ms |
| Items render | ~0.1–0.2ms |

### Monster (~100,000 tiles, ~200,000 items, sequential build)

| Metric | Value |
|---|---|
| Frame time | ~66ms (~15fps) |
| Sim (fixed tick) | ~68–70ms |
| Snap hot | ~2.9ms |
| Items render | ~0.5ms |

Monster is sim-bound. The dominant cost is three full chunk-scan passes (Stage A, Stage B, Stage C+record_prev) over ~391 chunks × 256 tiles at WASM JIT speeds. The parallel build is expected to reduce sim proportionally to available threads on stages A and C+record_prev.

---

## Coordinate Systems

- **World space** — continuous `f32` coordinates; `(tile.x * 32.0, tile.y * 32.0)` is top-left of a tile
- **Tile space** — integer `IVec2`; `TileGrid::world_to_tile()` converts
- **Screen space** — pixels; handled entirely by Pixi's camera transform on `camera.world`

Slot world positions are computed by `TileGrid::slot_world_pos(tile, direction, slot_idx)`, distributing 4 slots symmetrically across the 32px tile in the belt's direction.

**Files:** `crates/newsmine-core/src/grid.rs`
