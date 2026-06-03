//! NewsMine simulation core.
//!
//! Platform-agnostic; no wasm/browser/render imports. Interact via:
//!   1. [`Game::new`]
//!   2. [`Game::apply_input`]   — push input intents in
//!   3. [`Game::tick`]          — advance time
//!   4. [`Game::snapshot`]      — read cold frame data (buildings, belts, hud)
//!   5. [`Game::items_ptr`] / [`Game::items_len`] — read hot item data via
//!      typed-array view into WASM linear memory (zero-copy)

pub mod components;
pub mod grid;
pub mod input;
pub mod scenarios;
pub mod snapshot;
pub mod systems;
pub mod time;
pub mod world;

pub use input::InputIntent;
pub use scenarios::ScenarioInfo;
pub use snapshot::{ColdSnapshot, FrameSnapshot, HotSnapshot};
pub use time::SimClock;

use crate::world::SimWorld;

pub struct Game {
    world: SimWorld,
    clock: SimClock,
    /// Pre-allocated flat buffer for item positions. Populated each call to
    /// `snapshot()`. Layout: [x, y, kind_f32, credibility_norm, ...] × items.
    items_buf: Vec<f32>,
    /// Incremented on every layout change (load, place, demolish).
    /// JS uses this to decide when to call the expensive snapshotCold.
    grid_version: u64,
}

impl Game {
    pub fn new(seed: u64) -> Self {
        let mut game = Self {
            world: SimWorld::new(seed),
            clock: SimClock::default(),
            items_buf: Vec::new(),
            grid_version: 0,
        };
        game.load_scenario("assembly_line").expect("default scenario must exist");
        game
    }

    /// Reset world and clock, then populate with the named scenario.
    pub fn load_scenario(&mut self, id: &str) -> Result<(), String> {
        self.world = SimWorld::new(self.world.seed);
        self.clock = SimClock::default();
        self.items_buf.clear();
        self.grid_version += 1;
        scenarios::load(&mut self.world.grid, id)
    }

    /// All registered scenarios, ordered as defined in `scenarios::ALL`.
    pub fn list_scenarios() -> &'static [ScenarioInfo] {
        scenarios::ALL
    }

    pub fn tick(&mut self, dt_seconds: f32) {
        self.clock.advance(dt_seconds, |fixed_dt| {
            systems::run_fixed(&mut self.world, fixed_dt);
        });
        systems::run_variable(&mut self.world, dt_seconds);
    }

    pub fn apply_input(&mut self, intent: InputIntent) {
        match &intent {
            InputIntent::PlaceBuilding { .. }
            | InputIntent::PlaceBeltSegment { .. }
            | InputIntent::Demolish { .. } => self.grid_version += 1,
            _ => {}
        }
        input::apply(&mut self.world, intent);
    }

    /// Hot path: fill items_buf and return lightweight per-frame state.
    /// Call every render frame.
    pub fn snapshot_hot(&mut self) -> HotSnapshot {
        snapshot::build_hot(&self.world, &self.clock, &mut self.items_buf, self.grid_version)
    }

    /// Cold path: build belt and building arrays. Expensive at scale —
    /// call only when the tick has advanced, and cache the result.
    pub fn snapshot_cold(&self) -> ColdSnapshot {
        snapshot::build_cold(&self.world)
    }

    /// Full snapshot — kept for benchmark compatibility.
    pub fn snapshot(&mut self) -> FrameSnapshot {
        snapshot::build(&self.world, &self.clock, &mut self.items_buf)
    }

    /// Byte offset into WASM linear memory for the items typed-array buffer.
    /// Valid until the next call that may grow `items_buf`.
    pub fn items_ptr(&self) -> *const f32 {
        self.items_buf.as_ptr()
    }

    pub fn items_len(&self) -> usize {
        self.items_buf.len()
    }
}

