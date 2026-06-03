//! Tile grid: chunked spatial index for belt segments and buildings.
//!
//! Layout: 16×16 tile chunks stored in a HashMap. O(1) tile lookup by
//! coordinate; only chunks that contain tiles are allocated. Enables
//! viewport culling at the chunk level.

use std::collections::HashMap;

use glam::{IVec2, Vec2};

use crate::components::{Belt, BuildingState, Direction, SLOTS_PER_BELT};

pub const CHUNK_SIZE: i32 = 16;
pub const CHUNK_AREA: usize = (CHUNK_SIZE * CHUNK_SIZE) as usize;

/// World-space size of one tile in sim units (pixels at 1:1 zoom).
pub const TILE_SIZE: f32 = 32.0;

// ---------------------------------------------------------------------------
// Coordinate helpers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChunkCoord {
    pub x: i32,
    pub y: i32,
}

fn tile_to_chunk(tile: IVec2) -> (ChunkCoord, usize) {
    // Floor-divide to chunk, then compute local index.
    let cx = tile.x.div_euclid(CHUNK_SIZE);
    let cy = tile.y.div_euclid(CHUNK_SIZE);
    let lx = tile.x.rem_euclid(CHUNK_SIZE) as usize;
    let ly = tile.y.rem_euclid(CHUNK_SIZE) as usize;
    (ChunkCoord { x: cx, y: cy }, ly * CHUNK_SIZE as usize + lx)
}

pub(crate) fn chunk_local_to_tile(coord: ChunkCoord, local_idx: usize) -> IVec2 {
    let lx = (local_idx % CHUNK_SIZE as usize) as i32;
    let ly = (local_idx / CHUNK_SIZE as usize) as i32;
    IVec2::new(coord.x * CHUNK_SIZE + lx, coord.y * CHUNK_SIZE + ly)
}

// ---------------------------------------------------------------------------
// Tile contents
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub enum TileKind {
    Belt(Belt),
    Building(BuildingState),
}

// ---------------------------------------------------------------------------
// Chunk
// ---------------------------------------------------------------------------

pub struct Chunk {
    pub(crate) tiles: Vec<Option<TileKind>>,
    /// World-space prev-positions for belt slots. Indexed by [tile_local_idx][slot_idx].
    /// Written each tick by `record_prev_positions` before the advance runs.
    /// Read by `build_hot` for lerp interpolation.
    /// Kept separate from `tiles` so the advance hot path (which only reads
    /// `tiles`) sees a ~1.2 MB working set instead of the old ~7.2 MB.
    pub(crate) belt_prev: Vec<[Vec2; SLOTS_PER_BELT]>,
}

impl Chunk {
    fn new() -> Self {
        Self {
            tiles: vec![None; CHUNK_AREA],
            belt_prev: vec![[Vec2::ZERO; SLOTS_PER_BELT]; CHUNK_AREA],
        }
    }
}

// ---------------------------------------------------------------------------
// TileGrid
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct TileGrid {
    pub(crate) chunks: HashMap<ChunkCoord, Chunk>,
}

impl TileGrid {
    pub fn empty() -> Self {
        Self::default()
    }

    // --- Mutation ---

    pub fn place_belt(&mut self, tile: IVec2, belt: Belt) {
        let (coord, idx) = tile_to_chunk(tile);
        self.chunks
            .entry(coord)
            .or_insert_with(Chunk::new)
            .tiles[idx] = Some(TileKind::Belt(belt));
    }

    pub fn place_building(&mut self, tile: IVec2, state: BuildingState) {
        let (coord, idx) = tile_to_chunk(tile);
        self.chunks
            .entry(coord)
            .or_insert_with(Chunk::new)
            .tiles[idx] = Some(TileKind::Building(state));
    }

    pub fn remove(&mut self, tile: IVec2) {
        let (coord, idx) = tile_to_chunk(tile);
        if let Some(chunk) = self.chunks.get_mut(&coord) {
            chunk.tiles[idx] = None;
        }
    }

    // --- Read access ---

    pub fn get(&self, tile: IVec2) -> Option<&TileKind> {
        let (coord, idx) = tile_to_chunk(tile);
        self.chunks.get(&coord)?.tiles[idx].as_ref()
    }

    pub fn get_belt(&self, tile: IVec2) -> Option<&Belt> {
        if let Some(TileKind::Belt(b)) = self.get(tile) {
            Some(b)
        } else {
            None
        }
    }

    pub fn get_belt_mut(&mut self, tile: IVec2) -> Option<&mut Belt> {
        let (coord, idx) = tile_to_chunk(tile);
        if let Some(chunk) = self.chunks.get_mut(&coord) {
            if let Some(TileKind::Belt(b)) = chunk.tiles[idx].as_mut() {
                return Some(b);
            }
        }
        None
    }

    pub fn get_building(&self, tile: IVec2) -> Option<&BuildingState> {
        if let Some(TileKind::Building(b)) = self.get(tile) { Some(b) } else { None }
    }

    pub fn get_building_mut(&mut self, tile: IVec2) -> Option<&mut BuildingState> {
        let (coord, idx) = tile_to_chunk(tile);
        if let Some(chunk) = self.chunks.get_mut(&coord) {
            if let Some(TileKind::Building(b)) = chunk.tiles[idx].as_mut() {
                return Some(b);
            }
        }
        None
    }

    // --- Iteration ---

    /// Iterate all building tiles. Used by the snapshot builder and building system.
    pub fn iter_building_tiles(&self) -> impl Iterator<Item = (IVec2, &BuildingState)> {
        self.chunks.iter().flat_map(|(coord, chunk)| {
            let coord = *coord;
            chunk.tiles.iter().enumerate().filter_map(move |(i, tile)| {
                if let Some(TileKind::Building(b)) = tile {
                    Some((chunk_local_to_tile(coord, i), b))
                } else {
                    None
                }
            })
        })
    }

    /// Collect all building tile positions (avoids borrow conflicts during mutation).
    pub fn building_tile_positions(&self) -> Vec<IVec2> {
        self.iter_building_tiles().map(|(pos, _)| pos).collect()
    }

    /// Iterate all belt tiles. Used by the snapshot builder and advance system.
    pub fn iter_belt_tiles(&self) -> impl Iterator<Item = (IVec2, &Belt)> {
        self.chunks.iter().flat_map(|(coord, chunk)| {
            let coord = *coord;
            chunk
                .tiles
                .iter()
                .enumerate()
                .filter_map(move |(i, tile)| {
                    if let Some(TileKind::Belt(belt)) = tile {
                        Some((chunk_local_to_tile(coord, i), belt))
                    } else {
                        None
                    }
                })
        })
    }

    /// Collect all belt tile positions (avoids borrow conflicts during mutation).
    pub fn belt_tile_positions(&self) -> Vec<IVec2> {
        self.iter_belt_tiles().map(|(pos, _)| pos).collect()
    }

    /// Mutable belt tile iterator — yields each belt directly without a
    /// separate position-collect + get_belt_mut round-trip. Each chunk is
    /// visited once and all its belt tiles are yielded in local-index order,
    /// making the access pattern cache-friendly.
    pub fn iter_belt_tiles_mut(&mut self) -> impl Iterator<Item = (IVec2, &mut Belt)> {
        self.chunks.iter_mut().flat_map(|(coord, chunk)| {
            let coord = *coord;
            chunk.tiles.iter_mut().enumerate().filter_map(move |(i, tile)| {
                if let Some(TileKind::Belt(belt)) = tile.as_mut() {
                    Some((chunk_local_to_tile(coord, i), belt))
                } else {
                    None
                }
            })
        })
    }

    /// Initialise `belt_prev` for every occupied slot to its current world
    /// position. Call once after bulk placement so the first frame lerps
    /// from a sane position rather than Vec2::ZERO.
    pub fn init_item_prev_positions(&mut self) {
        for (coord, chunk) in self.chunks.iter_mut() {
            let coord = *coord;
            let tiles = &chunk.tiles;
            let belt_prev = &mut chunk.belt_prev;
            for (i, tile) in tiles.iter().enumerate() {
                if let Some(TileKind::Belt(belt)) = tile {
                    let pos = chunk_local_to_tile(coord, i);
                    let dir = belt.direction;
                    for (slot_idx, slot) in belt.slots.iter().enumerate() {
                        if slot.is_occupied() {
                            belt_prev[i][slot_idx] = Self::slot_world_pos(pos, dir, slot_idx);
                        }
                    }
                }
            }
        }
    }

    /// Read the stored prev-position for a specific belt slot.
    /// Returns `Vec2::ZERO` if the tile or chunk does not exist.
    pub fn get_belt_prev_pos(&self, tile: IVec2, slot_idx: usize) -> Vec2 {
        let (coord, idx) = tile_to_chunk(tile);
        self.chunks.get(&coord)
            .map(|c| c.belt_prev[idx][slot_idx])
            .unwrap_or(Vec2::ZERO)
    }

    /// Write a prev-position for a specific belt slot. Used by the building
    /// system when pushing an item onto a belt so the first frame animates
    /// from the building center rather than from Vec2::ZERO.
    pub fn set_belt_prev_pos(&mut self, tile: IVec2, slot_idx: usize, pos: Vec2) {
        let (coord, idx) = tile_to_chunk(tile);
        if let Some(chunk) = self.chunks.get_mut(&coord) {
            chunk.belt_prev[idx][slot_idx] = pos;
        }
    }

    // --- Coordinate utilities ---

    pub fn world_to_tile(world: Vec2) -> IVec2 {
        IVec2::new(
            (world.x / TILE_SIZE).floor() as i32,
            (world.y / TILE_SIZE).floor() as i32,
        )
    }

    /// World-space center of a tile.
    pub fn tile_center(tile: IVec2) -> Vec2 {
        Vec2::new(
            tile.x as f32 * TILE_SIZE + TILE_SIZE * 0.5,
            tile.y as f32 * TILE_SIZE + TILE_SIZE * 0.5,
        )
    }

    /// World-space position of a specific slot within a belt tile.
    ///
    /// Slot 0 is at the input end, slot 3 at the output end.
    /// Items are spaced evenly across the tile in the belt's direction.
    pub fn slot_world_pos(tile: IVec2, direction: Direction, slot_idx: usize) -> Vec2 {
        let center = Self::tile_center(tile);
        // Distribute SLOTS_PER_BELT items symmetrically across TILE_SIZE.
        // offset: -12, -4, +4, +12 for slots 0..3
        let spacing = TILE_SIZE / SLOTS_PER_BELT as f32;
        let offset = (slot_idx as f32 - (SLOTS_PER_BELT as f32 / 2.0 - 0.5)) * spacing;
        match direction {
            Direction::East => Vec2::new(center.x + offset, center.y),
            Direction::West => Vec2::new(center.x - offset, center.y),
            Direction::South => Vec2::new(center.x, center.y + offset),
            Direction::North => Vec2::new(center.x, center.y - offset),
        }
    }
}
