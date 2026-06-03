//! ECS systems.
//!
//! Two scheduling buckets:
//!
//! - [`run_fixed`] — called at a fixed timestep by the [`crate::time::SimClock`].
//!   Deterministic logic: belt movement, recipe ticking, timers.
//! - [`run_variable`] — called once per frame with real wall-clock dt.
//!   For visual-only state that should follow the display rate.

use crate::components::{Direction, SLOTS_PER_BELT};
use crate::world::SimWorld;

pub fn run_fixed(world: &mut SimWorld, _dt: f32) {
    belts::advance(world);
    buildings::tick(world);
}

pub fn run_variable(_world: &mut SimWorld, _dt: f32) {
    // cursor::update(world, dt);
    // preview::update(world, dt);
}

mod buildings {
    use glam::IVec2;

    use crate::components::{BuildingKind, BuildingState, ItemKind, SlotCell, SlotItem};
    use crate::grid::TileGrid;
    use crate::world::SimWorld;

    struct BuildingUpdate {
        pos: IVec2,
        new_state: BuildingState,
        /// Belt tile + item to insert at that belt's slot 0.
        push: Option<(IVec2, SlotItem)>,
        /// Belt tile whose front-most occupied slot should be cleared.
        pull: Option<IVec2>,
    }

    pub fn tick(world: &mut SimWorld) {
        let positions = world.grid.building_tile_positions();
        let mut updates: Vec<BuildingUpdate> = Vec::with_capacity(positions.len());

        // Phase 1: read-only pass — compute desired state and belt interactions.
        for pos in &positions {
            let pos = *pos;
            let Some(b) = world.grid.get_building(pos) else { continue };
            let mut b = *b;
            b.arriving = None;

            let out_tile = pos + b.direction.to_tile_delta();
            let in_tile  = pos + b.direction.opposite().to_tile_delta();

            let mut push: Option<(IVec2, SlotItem)> = None;
            let mut pull: Option<IVec2> = None;

            match b.kind {
                BuildingKind::TipLine => {
                    b.timer = b.timer.saturating_sub(1);
                    if b.timer == 0 {
                        b.timer = b.period;
                        let can_push = world.grid.get_belt(out_tile)
                            .map_or(false, |belt| belt.slots[0].is_empty());
                        if can_push {
                            push = Some((out_tile, SlotItem {
                                kind: ItemKind::Tip,
                                credibility: 80,
                                prev_pos: TileGrid::tile_center(pos),
                            }));
                        }
                    }
                }

                BuildingKind::FactChecker => {
                    if b.buffer.is_none() {
                        if let Some(belt) = world.grid.get_belt(in_tile) {
                            // Find front-most occupied slot and its index for prev_pos lookup.
                            let found = belt.slots.iter().enumerate().rev()
                                .find_map(|(i, s)| if s.is_occupied() { Some((i, *s)) } else { None });
                            if let Some((slot_idx, cell)) = found {
                                let prev_pos = world.grid.get_belt_prev_pos(in_tile, slot_idx);
                                let item = cell.to_slot_item(prev_pos);
                                b.arriving = Some(item);
                                b.buffer = Some(item);
                                b.timer = b.period;
                                pull = Some(in_tile);
                            }
                        }
                    } else {
                        b.timer = b.timer.saturating_sub(1);
                        if b.timer == 0 {
                            let can_push = world.grid.get_belt(out_tile)
                                .map_or(false, |belt| belt.slots[0].is_empty());
                            if can_push {
                                if let Some(mut item) = b.buffer.take() {
                                    item.kind = ItemKind::NewsItem;
                                    push = Some((out_tile, item));
                                }
                            }
                        }
                    }
                }

                BuildingKind::Newsstand => {
                    if let Some(belt) = world.grid.get_belt(in_tile) {
                        let found = belt.slots.iter().enumerate().rev()
                            .find_map(|(i, s)| if s.is_occupied() { Some((i, *s)) } else { None });
                        if let Some((slot_idx, cell)) = found {
                            let prev_pos = world.grid.get_belt_prev_pos(in_tile, slot_idx);
                            b.arriving = Some(cell.to_slot_item(prev_pos));
                            b.consumed += 1;
                            pull = Some(in_tile);
                        }
                    }
                }

                _ => {}
            }

            updates.push(BuildingUpdate { pos, new_state: b, push, pull });
        }

        // Phase 2: write back building states.
        for u in &updates {
            if let Some(b) = world.grid.get_building_mut(u.pos) {
                *b = u.new_state;
            }
        }

        // Phase 3: apply belt interactions.
        for u in &updates {
            if let Some((belt_tile, item)) = u.push {
                // get_belt_mut borrow ends before set_belt_prev_pos borrow begins.
                let placed = if let Some(belt) = world.grid.get_belt_mut(belt_tile) {
                    if belt.slots[0].is_empty() {
                        belt.slots[0] = SlotCell::from_item(item);
                        true
                    } else { false }
                } else { false };
                if placed {
                    // Animate from building center → slot 0 on the belt.
                    world.grid.set_belt_prev_pos(belt_tile, 0, TileGrid::tile_center(u.pos));
                }
            }
            if let Some(belt_tile) = u.pull {
                if let Some(belt) = world.grid.get_belt_mut(belt_tile) {
                    for slot in belt.slots.iter_mut().rev() {
                        if slot.is_occupied() {
                            *slot = SlotCell::EMPTY;
                            break;
                        }
                    }
                }
            }
        }
    }
}

mod belts {
    use super::*;
    use crate::components::SlotCell;
    use crate::grid::{chunk_local_to_tile, ChunkCoord, TileGrid, TileKind};

    fn tier_speed(tier: u8) -> usize {
        match tier { 2 => 2, 3 => 4, _ => 1 }
    }

    fn transfer_target_slot(from_dir: Direction, to_dir: Direction) -> usize {
        if from_dir == to_dir { 0 } else { SLOTS_PER_BELT - 2 }
    }

    /// Advance all items on belts by one slot per tick.
    ///
    /// Three stages to avoid ordering artifacts:
    ///   Stage A — collect tile-boundary transfers (parallel, read-only)
    ///   Stage B — apply transfers atomically; mark just_arrived (sequential)
    ///   Stage C — shift within each tile, skipping just-filled slots (parallel)
    ///              fused with record_prev: writes final positions to belt_prev
    ///              so the next tick's snapshot lerps correctly without a
    ///              separate scan. One fewer full chunk iteration per tick.
    pub fn advance(world: &mut SimWorld) {
        // -------------------------------------------------------------------
        // Stage A: collect pending tile-boundary handoffs (read-only per chunk).
        // -------------------------------------------------------------------
        #[cfg(feature = "parallel")]
        {
            use rayon::prelude::*;
            let grid = &world.grid;
            world.belt_transfers = grid.chunks.par_iter()
                .flat_map(|(coord, chunk)| {
                    let coord = *coord;
                    let mut local: Vec<(glam::IVec2, glam::IVec2, usize)> = Vec::new();
                    for (i, tile) in chunk.tiles.iter().enumerate() {
                        if let Some(TileKind::Belt(belt)) = tile {
                            if belt.slots[SLOTS_PER_BELT - 1].is_occupied() {
                                let tile_pos = chunk_local_to_tile(coord, i);
                                let next = tile_pos + belt.direction.to_tile_delta();
                                if let Some(next_belt) = grid.get_belt(next) {
                                    let target = transfer_target_slot(belt.direction, next_belt.direction);
                                    if next_belt.slots[target].is_empty() {
                                        local.push((tile_pos, next, target));
                                    }
                                }
                            }
                        }
                    }
                    local
                })
                .collect();
        }
        #[cfg(not(feature = "parallel"))]
        {
            let mut transfers = std::mem::take(&mut world.belt_transfers);
            transfers.clear();
            for (coord, chunk) in world.grid.chunks.iter() {
                let coord = *coord;
                for (i, tile) in chunk.tiles.iter().enumerate() {
                    if let Some(TileKind::Belt(belt)) = tile {
                        if belt.slots[SLOTS_PER_BELT - 1].is_occupied() {
                            let tile_pos = chunk_local_to_tile(coord, i);
                            let next = tile_pos + belt.direction.to_tile_delta();
                            if let Some(next_belt) = world.grid.get_belt(next) {
                                let target = transfer_target_slot(belt.direction, next_belt.direction);
                                if next_belt.slots[target].is_empty() {
                                    transfers.push((tile_pos, next, target));
                                }
                            }
                        }
                    }
                }
            }
            world.belt_transfers = transfers;
        }

        // -------------------------------------------------------------------
        // Stage B: apply transfers — sequential, cross-tile writes.
        // -------------------------------------------------------------------
        for &(from, to, target) in &world.belt_transfers {
            let cell = world.grid.get_belt_mut(from)
                .map(|b| { let c = b.slots[SLOTS_PER_BELT - 1]; b.slots[SLOTS_PER_BELT - 1] = SlotCell::EMPTY; c })
                .filter(|c| c.is_occupied());
            if let Some(cell) = cell {
                if let Some(belt) = world.grid.get_belt_mut(to) {
                    belt.slots[target] = cell;
                    belt.just_arrived |= 1 << target;
                }
            }
        }

        // -------------------------------------------------------------------
        // Stage C + record_prev: shift within-tile slots, then write final
        // positions to belt_prev. Fused into one chunk scan.
        // Parallel: each chunk mutates only its own tiles and belt_prev.
        // -------------------------------------------------------------------
        #[cfg(feature = "parallel")]
        {
            use rayon::prelude::*;
            world.grid.chunks.par_iter_mut().for_each(|(coord, chunk)| {
                stage_c_and_record_prev(*coord, chunk);
            });
        }
        #[cfg(not(feature = "parallel"))]
        {
            for (coord, chunk) in world.grid.chunks.iter_mut() {
                stage_c_and_record_prev(*coord, chunk);
            }
        }
    }

    fn stage_c_and_record_prev(coord: ChunkCoord, chunk: &mut crate::grid::Chunk) {
        for (i, tile) in chunk.tiles.iter_mut().enumerate() {
            if let Some(TileKind::Belt(belt)) = tile.as_mut() {
                let passes = tier_speed(belt.tier);
                for _ in 0..passes {
                    for j in (1..SLOTS_PER_BELT).rev() {
                        let source = j - 1;
                        if belt.just_arrived & (1 << source) != 0 { continue; }
                        if belt.slots[j].is_empty() && belt.slots[source].is_occupied() {
                            belt.slots[j] = belt.slots[source];
                            belt.slots[source] = SlotCell::EMPTY;
                        }
                    }
                }
                belt.just_arrived = 0;
                // Record final slot positions as prev for the next tick's lerp.
                let pos = chunk_local_to_tile(coord, i);
                for (slot_idx, slot) in belt.slots.iter().enumerate() {
                    if slot.is_occupied() {
                        chunk.belt_prev[i][slot_idx] =
                            TileGrid::slot_world_pos(pos, belt.direction, slot_idx);
                    }
                }
            }
        }
    }
}
