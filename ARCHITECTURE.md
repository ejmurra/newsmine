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

- `run_fixed()` — called at 30 Hz; all game logic lives here (belt advance, building tick)
- `run_variable(dt)` — called once per frame; reserved for visual-only state
- `alpha` — a [0, 1) interpolation factor exposed in the snapshot; the renderer lerps item positions between ticks for smooth 60fps motion at 30Hz sim rate

The accumulator caps at 0.25s to prevent spiral-of-death after tab pause.

**Files:** `crates/newsmine-core/src/time.rs`, `crates/newsmine-core/src/systems.rs`

---

## Entity Model

`SimWorld` holds a `TileGrid` and a (currently sparse) `hecs::World` for future ECS use. All active game objects — both belts and buildings — live in `TileGrid` chunks, not as ECS entities.

**Buildings** are stored as `BuildingState` values in `TileGrid` tiles. They are few in count, accessed by tile position, and have complex heterogeneous state (production timers, recipe slots, input/output buffers).

**Belt tiles** are stored as `Belt` values in `TileGrid` tiles. Items are not separate entities — they live inline as slot arrays on the belt:

```rust
pub struct Belt {
    pub tier: u8,
    pub direction: Direction,
    pub slots: [Option<SlotItem>; SLOTS_PER_BELT],  // 4 slots, back→front
    #[serde(skip)]
    pub just_arrived: u8,   // bitmask: bit N set when slot N received a cross-tile transfer this tick
}

pub struct SlotItem {
    pub kind: ItemKind,
    pub credibility: u8,
    pub prev_pos: Vec2,     // world-space position at start of last tick; lerped by renderer
}
```

This gives O(belt_count) advancement, zero heap allocation per item, and collocates item state with spatial data for cache-friendly iteration.

**Files:** `crates/newsmine-core/src/components.rs`, `crates/newsmine-core/src/world.rs`

---

## Grid and Spatial Index

`TileGrid` uses **16×16 tile chunks** stored in a `HashMap<ChunkCoord, Chunk>`:

```
TileGrid: HashMap<ChunkCoord, Chunk>
Chunk: Vec<Option<TileKind>>  // 256 slots, flat 16×16
TileKind: Belt(Belt) | Building(BuildingState)
```

Both belt tiles and building tiles share the same chunk storage, keyed by `TileKind` enum. O(1) tile lookup by coordinate; only chunks containing tiles are allocated.

Key iterators:
- `iter_belt_tiles()` — immutable, used by snapshot builder and Stage A of belt advance
- `iter_belt_tiles_mut()` — mutable, single-pass over all belt tiles without a separate position-collect step (see Belt Advancement below)
- `iter_building_tiles()` — immutable, used by snapshot builder
- `building_tile_positions()` — collects positions to allow phase-split read/write in building tick

**Files:** `crates/newsmine-core/src/grid.rs`

---

## Belt Advancement

`belts::advance()` runs once per fixed tick in three stages to avoid ordering artifacts:

**Stage A — collect pending tile-boundary transfers (read-only)**
Iterates all belt tiles via `iter_belt_tiles()`. For each tile where `slots[SLOTS_PER_BELT-1]` is occupied, checks if the next tile has a free receiving slot. Appends `(from_tile, to_tile, target_slot)` tuples to a `Vec`.

**Stage B — apply cross-tile transfers; mark `just_arrived`**
For each transfer tuple, moves the item from the source tile's front slot to the target slot of the receiving tile. Sets the corresponding bit in `belt.just_arrived` on the receiving tile. No `HashMap` needed.

**Stage C — shift within-tile slots toward front (skips just-arrived slots)**
Iterates all belt tiles via `iter_belt_tiles_mut()`. For each tile, runs `tier_speed(tier)` shift passes (T2 = 2 passes/tick, T3 = 4 passes/tick). Skips any slot index where `belt.just_arrived & (1 << source)` is set, preventing double-advance of items that just arrived. Clears `just_arrived` at end of Stage C.

Before `advance()` runs, `record_prev_positions()` snapshots each item's current world-space position into `prev_pos` so the renderer can lerp between ticks.

### Why this design

The previous implementation used `belt_tile_positions()` (allocating a `Vec<IVec2>`) twice per tick, plus a `received: HashMap<IVec2, usize>` (~524 KB at titan scale) rebuilt each tick to track cross-tile arrivals. On titan (30,240 tiles), this produced super-linear scaling (~65ms/tick). Replacing the double-scan with `iter_belt_tiles_mut()` and the HashMap with a 1-byte bitmask per belt dropped titan sim to ~3ms.

**Files:** `crates/newsmine-core/src/systems.rs`, `crates/newsmine-core/src/grid.rs`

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

Building dynamic state (`has_item` flag) is included in the hot snapshot — there are very few buildings and this state changes every tick. Belt layout is not included here.

### Cold snapshot — on layout change only

`snapshot_cold()` is called only when `hot.grid_version !== lastColdVersion`. It serializes belt tile positions, directions, and tiers to JS objects via serde. This is expensive at scale (~8ms on titan) but runs only when the player loads a scenario or places/demolishes tiles — not during simulation.

`grid_version` is a `u64` on `Game`, incremented by `load_scenario`, `PlaceBuilding`, `PlaceBeltSegment`, and `Demolish`. It's included in every `HotSnapshot` so the JS bridge can compare cheaply.

### JS bridge

```typescript
snapshot() {
  const hot = game.snapshotHot() as HotSnap;          // ~0.8ms on titan
  if (hot.grid_version !== lastColdVersion) {
    lastColdVersion = hot.grid_version;
    cold = game.snapshotCold() as ColdSnap;            // ~8ms, rare
  }
  return { ...hot, ...cold, hotMs, coldMs };
}
```

**Files:** `crates/newsmine-core/src/snapshot.rs`, `crates/newsmine-core/src/lib.rs`, `web/src/wasm/bridge.ts`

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

12 `RenderTexture`s are baked at startup (3 tiers × 4 directions) using `Graphics`. Belt sprites are reconciled with `snap.belts` in a pool keyed by `"tileX,tileY"`. Sync only runs when `snap.grid_version` changes — belt layout is static during simulation.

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
instanceBuf.update(count * 3 * 4);   // upload N bytes to GPU
geometry.instanceCount = count;
```

The tight write loop + single `Buffer.update()` call replaces the previous approach of walking N individual `Sprite` objects through Pixi's display list. At titan scale (60,480 items) this dropped items render from ~6.5ms JS + ~14ms GPU to ~0.1–0.2ms.

### Camera transform in custom shaders

Pixi v8 provides two uniform groups to custom mesh shaders:
- `@group(0) @binding(0)` — `GlobalUniforms`: projection matrix, render-group world transform
- `@group(1) @binding(0)` — `LocalUniforms`: the mesh's own accumulated scene-graph transform (`uTransformMatrix`)

For the instanced items shader, `uTransformMatrix` carries the camera pan/zoom (since `itemMesh` is a child of `camera.world`). All three must be multiplied:
```wgsl
let clip = globalUniforms.uProjectionMatrix
         * globalUniforms.uWorldTransformMatrix
         * localUniforms.uTransformMatrix
         * vec3f(worldPos, 1.0);
```

Omitting `localUniforms.uTransformMatrix` causes items to ignore the camera — they render at fixed screen positions regardless of pan/zoom.

**Files:** `web/src/render/world.ts`, `web/src/render/belts.ts`, `web/src/render/buildings.ts`, `web/src/engine/camera.ts`

---

## Performance Profile (titan: ~30,240 tiles, ~60,480 items)

| Metric | Value |
|---|---|
| Frame time | ~9.5ms (~105fps) |
| Sim (fixed tick, 30Hz) | ~2.5–3ms |
| Snap hot (WASM→items_buf) | ~0.8ms |
| Snap cold (on grid change only) | ~8ms, amortized ~0ms |
| Items render (JS write loop) | ~0.1–0.2ms |
| Belt sprite sync (on change only) | ~0ms during simulation |

---

## Coordinate Systems

- **World space** — continuous `f32` coordinates; `(tile.x * 32.0, tile.y * 32.0)` is top-left of a tile
- **Tile space** — integer `IVec2`; `TileGrid::world_to_tile()` converts
- **Screen space** — pixels; handled entirely by Pixi's camera transform on `camera.world`

Slot world positions within a tile are computed by `TileGrid::slot_world_pos(tile, direction, slot_idx)`, distributing 4 slots symmetrically across the 32px tile in the belt's direction.

**Files:** `crates/newsmine-core/src/grid.rs`
