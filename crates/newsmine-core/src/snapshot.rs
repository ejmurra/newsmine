//! Render snapshot — the read-only view the renderer consumes each frame.
//!
//! Cold data (buildings, belts) is serialized to JS objects via serde.
//! Hot data (item positions) is written into a pre-allocated Vec<f32> owned
//! by Game and exposed to JS as a typed-array view over WASM linear memory —
//! zero-copy, zero allocation per frame.
//!
//! Items buffer layout (4 f32s per item):
//!   [x, y, kind_f32, credibility_normalized, ...]
//! where kind_f32 is the ItemKind discriminant cast to f32, and
//! credibility_normalized is credibility / 100.0.

use serde::{Deserialize, Serialize};

use crate::components::SLOTS_PER_BELT;
use crate::grid::{chunk_local_to_tile, TileGrid, TileKind};
use crate::time::SimClock;
use crate::world::SimWorld;

/// Full per-frame snapshot (kept for benchmark compatibility).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FrameSnapshot {
    pub tick: u64,
    /// Sub-step alpha for render-side interpolation, [0, 1).
    pub alpha: f32,
    pub camera_hint: Option<CameraHint>,
    pub buildings: Vec<BuildingView>,
    pub belts: Vec<BeltView>,
    pub hud: HudView,
    // Items are NOT in this struct — they are in the Game::items_buf typed array.
}

/// Hot snapshot — rebuilt every render frame. Fills `items_buf` and returns
/// lightweight per-frame state plus building dynamic state (cheap: few buildings).
/// Belt layout is NOT here — belt layout is static and lives in ColdSnapshot,
/// keyed by grid_version so serde runs only when the layout actually changes.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HotSnapshot {
    pub tick: u64,
    pub alpha: f32,
    pub hud: HudView,
    /// Monotonically incremented whenever belt/building layout changes (load,
    /// place, demolish). Used by the JS bridge to decide when to call snapshotCold.
    pub grid_version: u64,
    /// Building dynamic state (has_item changes per tick — few buildings, cheap).
    pub buildings: Vec<BuildingView>,
}

/// Cold snapshot — rebuilt only when `grid_version` changes (not every tick).
/// Belt layout is static during simulation; no need to re-serialize on each tick.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ColdSnapshot {
    pub camera_hint: Option<CameraHint>,
    pub belts: Vec<BeltView>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CameraHint {
    pub focus_x: f32,
    pub focus_y: f32,
}


/// Building tile view. Keyed by (tile_x, tile_y) in the renderer.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct BuildingView {
    pub tile_x: i32,
    pub tile_y: i32,
    pub kind: u8,       // BuildingKind discriminant
    pub direction: u8,  // Direction discriminant
    pub has_item: bool, // transformer buffer occupied
}

/// Belt tile view. Keyed by (tile_x, tile_y) in the renderer — no id needed.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct BeltView {
    pub tile_x: i32,
    pub tile_y: i32,
    pub direction: u8, // Direction discriminant: N=0 E=1 S=2 W=3
    pub tier: u8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HudView {
    pub reach: u64,
}

/// Velocity-preserving lerp target for an item arriving at a building.
///
/// Instead of lerping to the building center (which is ~20px away from belt
/// slot 3 at 8px/slot spacing — a 2.5× speed jump), compute the virtual
/// "next slot" position the item would have reached at its belt speed.
/// T2/T1: 1 slot forward (8px). T3: 2 slots forward (16px).
fn arriving_target(world: &SimWorld, building_tile: glam::IVec2, direction: crate::components::Direction) -> glam::Vec2 {
    let in_tile = building_tile + direction.opposite().to_tile_delta();
    let belt_tier = world.grid.get_belt(in_tile).map_or(1, |b| b.tier);
    let slot_advance = if belt_tier == 3 { 2 } else { 1 };
    TileGrid::slot_world_pos(in_tile, direction, SLOTS_PER_BELT - 1 + slot_advance)
}

/// Hot path — fills `items_buf` with interpolated positions and returns
/// lightweight per-frame state. Called every render frame (up to 60 Hz).
/// Includes building dynamic state (has_item) — few buildings, cheap to serde.
pub fn build_hot(world: &SimWorld, clock: &SimClock, items_buf: &mut Vec<f32>, grid_version: u64) -> HotSnapshot {
    items_buf.clear();
    let alpha = clock.alpha();

    let buildings: Vec<BuildingView> = world.grid.iter_building_tiles()
        .map(|(tile, b)| {
            if let Some(item) = b.arriving {
                let curr = arriving_target(world, tile, b.arriving_from);
                let pos = item.prev_pos.lerp(curr, alpha);
                items_buf.push(pos.x);
                items_buf.push(pos.y);
                items_buf.push(item.kind as u8 as f32);
                items_buf.push(item.credibility as f32 / 100.0);
            }
            BuildingView {
                tile_x: tile.x,
                tile_y: tile.y,
                kind: b.kind as u8,
                direction: b.direction as u8,
                has_item: b.buffer.is_some(),
            }
        })
        .collect();

    // Belt items: read SlotCell (kind/cred) from tiles and prev_pos from
    // belt_prev. Iterating chunks directly avoids a second HashMap traversal.
    for (coord, chunk) in &world.grid.chunks {
        let coord = *coord;
        for (i, tile) in chunk.tiles.iter().enumerate() {
            if let Some(TileKind::Belt(belt)) = tile {
                let pos = chunk_local_to_tile(coord, i);
                for (slot_idx, slot) in belt.slots.iter().enumerate() {
                    if slot.is_occupied() {
                        let prev = chunk.belt_prev[i][slot_idx];
                        let curr = TileGrid::slot_world_pos(pos, belt.direction, slot_idx);
                        let lerped = prev.lerp(curr, alpha);
                        items_buf.push(lerped.x);
                        items_buf.push(lerped.y);
                        items_buf.push(slot.kind as f32);
                        items_buf.push(slot.cred as f32 / 100.0);
                    }
                }
            }
        }
    }

    HotSnapshot { tick: clock.fixed_steps, alpha, hud: HudView::default(), grid_version, buildings }
}

/// Cold path — rebuilds belt layout. Call only when `grid_version` changes
/// (scenario load or tile placement/demolish). Belt positions/tiers are static
/// during simulation — no need to re-serialize on every tick.
pub fn build_cold(world: &SimWorld) -> ColdSnapshot {
    let belts = world.grid.iter_belt_tiles()
        .map(|(tile, belt)| BeltView {
            tile_x: tile.x,
            tile_y: tile.y,
            direction: belt.direction as u8,
            tier: belt.tier,
        })
        .collect();

    ColdSnapshot { camera_hint: None, belts }
}

/// Full snapshot — kept for benchmark compatibility.
pub fn build(world: &SimWorld, clock: &SimClock, items_buf: &mut Vec<f32>) -> FrameSnapshot {
    items_buf.clear();
    let alpha = clock.alpha();

    let buildings: Vec<BuildingView> = world.grid.iter_building_tiles()
        .map(|(tile, b)| {
            // Emit arriving item (lerps from belt slot → building center).
            if let Some(item) = b.arriving {
                let curr = arriving_target(world, tile, b.arriving_from);
                let pos = item.prev_pos.lerp(curr, alpha);
                items_buf.push(pos.x);
                items_buf.push(pos.y);
                items_buf.push(item.kind as u8 as f32);
                items_buf.push(item.credibility as f32 / 100.0);
            }
            BuildingView {
                tile_x: tile.x,
                tile_y: tile.y,
                kind: b.kind as u8,
                direction: b.direction as u8,
                has_item: b.buffer.is_some(),
            }
        })
        .collect();

    let mut belts = Vec::new();
    for (coord, chunk) in &world.grid.chunks {
        let coord = *coord;
        for (i, tile) in chunk.tiles.iter().enumerate() {
            if let Some(TileKind::Belt(belt)) = tile {
                let pos = chunk_local_to_tile(coord, i);
                belts.push(BeltView {
                    tile_x: pos.x,
                    tile_y: pos.y,
                    direction: belt.direction as u8,
                    tier: belt.tier,
                });
                for (slot_idx, slot) in belt.slots.iter().enumerate() {
                    if slot.is_occupied() {
                        let prev = chunk.belt_prev[i][slot_idx];
                        let curr = TileGrid::slot_world_pos(pos, belt.direction, slot_idx);
                        let lerped = prev.lerp(curr, alpha);
                        items_buf.push(lerped.x);
                        items_buf.push(lerped.y);
                        items_buf.push(slot.kind as f32);
                        items_buf.push(slot.cred as f32 / 100.0);
                    }
                }
            }
        }
    }

    FrameSnapshot {
        tick: clock.fixed_steps,
        alpha: clock.alpha(),
        camera_hint: None,
        buildings,
        belts,
        hud: HudView::default(),
    }
}
