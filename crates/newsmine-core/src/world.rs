//! Owned ECS world plus simulation-wide resources.
//!
//! We use `hecs` as a lightweight archetypal ECS. Entity types like
//! belts, buildings, and items live as components defined in
//! [`crate::components`]; logic lives in [`crate::systems`].

use hecs::World as Ecs;

use crate::grid::TileGrid;

/// Aggregate of all simulation state. Single owner: [`crate::Game`].
pub struct SimWorld {
    pub ecs: Ecs,
    pub grid: TileGrid,
    pub seed: u64,
    /// Monotonically increasing fixed-step counter. Used by belt Stage C to
    /// gate T1 belt advances to every other tick (half-speed ~6/sec).
    pub tick: u64,
    /// Scratch buffer for tile-boundary item transfers, reused across ticks
    /// to avoid per-tick allocation. Cleared at the start of each advance().
    pub belt_transfers: Vec<(glam::IVec2, glam::IVec2, usize)>,
}

impl SimWorld {
    pub fn new(seed: u64) -> Self {
        Self {
            ecs: Ecs::new(),
            grid: TileGrid::empty(),
            seed,
            tick: 0,
            belt_transfers: Vec::new(),
        }
    }
}
