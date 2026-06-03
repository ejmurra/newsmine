//! Input intents — the *only* way platform code mutates sim state.

use glam::IVec2;
use serde::{Deserialize, Serialize};

use crate::components::{Belt, BuildingKind, BuildingState, Direction};
use crate::world::SimWorld;

/// Tile coordinate as received from JS. Serde deserializes this as a struct
/// `{x, y}`, matching what the TypeScript sends. glam::IVec2 uses sequence
/// format `[x, y]` which would mismatch.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct TileCoord {
    pub x: i32,
    pub y: i32,
}

impl From<TileCoord> for IVec2 {
    fn from(c: TileCoord) -> Self {
        IVec2::new(c.x, c.y)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum InputIntent {
    Hover { tile: TileCoord },
    PlaceBuilding { kind: BuildingKind, tile: TileCoord, rotation: Direction },
    PlaceBeltSegment { from: TileCoord, to: TileCoord, tier: u8 },
    Demolish { tile: TileCoord },
    SetSimSpeed { multiplier: f32 },
}

pub(crate) fn apply(world: &mut SimWorld, intent: InputIntent) {
    match intent {
        InputIntent::PlaceBeltSegment { from, to, tier } => {
            place_belt_run(&mut world.grid, from.into(), to.into(), tier);
        }
        InputIntent::Demolish { tile } => {
            world.grid.remove(tile.into());
        }
        InputIntent::PlaceBuilding { kind, tile, rotation } => {
            world.grid.place_building(tile.into(), BuildingState::new(kind, rotation));
        }
        InputIntent::Hover { .. } | InputIntent::SetSimSpeed { .. } => {}
    }
}

fn direction_from_delta(dx: i32, dy: i32) -> Direction {
    if dx == 0 && dy == 0 {
        return Direction::East; // single-tile placement: default
    }
    if dx.abs() >= dy.abs() {
        if dx >= 0 { Direction::East } else { Direction::West }
    } else {
        if dy >= 0 { Direction::South } else { Direction::North }
    }
}

/// Place belt tiles along the dominant axis from `from` to `to`.
fn place_belt_run(grid: &mut crate::grid::TileGrid, from: IVec2, to: IVec2, tier: u8) {
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    let dir = direction_from_delta(dx, dy);
    let step = dir.to_tile_delta();
    let steps = dx.abs().max(dy.abs());

    let mut pos = from;
    for _ in 0..=steps {
        grid.place_belt(pos, Belt::new(tier, dir));
        pos += step;
    }
}
