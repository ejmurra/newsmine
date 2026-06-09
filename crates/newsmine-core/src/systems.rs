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
    world.tick += 1;
    belts::advance(world);
    buildings::tick(world);
}

pub fn run_variable(_world: &mut SimWorld, _dt: f32) {
    // cursor::update(world, dt);
    // preview::update(world, dt);
}

mod buildings {
    use glam::{IVec2, Vec2};

    use crate::components::{BuildingKind, BuildingState, Direction, ItemKind, MAX_UNDERGROUND_DISTANCE, SlotCell, SlotItem, SLOTS_PER_BELT};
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
        let tick = world.tick;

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
                            let cell = belt.slots[SLOTS_PER_BELT - 1];
                            if cell.is_occupied() {
                                let prev_pos = world.grid.get_belt_prev_pos(in_tile, SLOTS_PER_BELT - 1);
                                let item = cell.to_slot_item(prev_pos);
                                b.arriving      = Some(item);
                                b.arriving_from = b.direction;
                                b.buffer        = Some(item);
                                b.timer         = b.period;
                                pull            = Some(in_tile);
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
                        let cell = belt.slots[SLOTS_PER_BELT - 1];
                        if cell.is_occupied() {
                            let prev_pos = world.grid.get_belt_prev_pos(in_tile, SLOTS_PER_BELT - 1);
                            b.arriving      = Some(cell.to_slot_item(prev_pos));
                            b.arriving_from = b.direction;
                            b.consumed     += 1;
                            pull            = Some(in_tile);
                        }
                    }
                }

                BuildingKind::UndergroundIn => {
                    if b.pipe_len > 0 {
                        let len = b.pipe_len as usize;
                        // Advance items toward the output end (slot 0) at tier speed.
                        let passes: usize = match b.tier {
                            1 => if tick % 2 == 0 { 1 } else { 0 },
                            3 => 2,
                            _ => 1,
                        };
                        for _ in 0..passes {
                            for j in 0..(len - 1) {
                                if b.pipe[j].is_empty() && b.pipe[j + 1].is_occupied() {
                                    b.pipe[j]     = b.pipe[j + 1];
                                    b.pipe[j + 1] = SlotCell::EMPTY;
                                }
                            }
                        }
                        // Pull from input belt's output end (slot 3) into the pipe input.
                        if b.pipe[len - 1].is_empty() {
                            if let Some(belt) = world.grid.get_belt(in_tile) {
                                let cell = belt.slots[SLOTS_PER_BELT - 1];
                                if cell.is_occupied() {
                                    let prev_pos = world.grid.get_belt_prev_pos(in_tile, SLOTS_PER_BELT - 1);
                                    b.arriving      = Some(cell.to_slot_item(prev_pos));
                                    b.arriving_from = b.direction;
                                    b.pipe[len - 1] = cell;
                                    pull            = Some(in_tile);
                                }
                            }
                        }
                    }
                }

                BuildingKind::UndergroundOut => {
                    // Emit buffered item onto the output belt.
                    if let Some(item) = b.buffer {
                        let can_push = world.grid.get_belt(out_tile)
                            .map_or(false, |belt| belt.slots[0].is_empty());
                        if can_push {
                            push = Some((out_tile, SlotItem {
                                kind:        item.kind,
                                credibility: item.credibility,
                                prev_pos:    TileGrid::tile_center(pos),
                            }));
                            b.buffer = None;
                        }
                    }
                }

                BuildingKind::Splitter => {
                    // Gate on tier speed: T1 acts every 2 ticks, T2+ every tick.
                    let active = b.tier != 1 || tick % 2 == 0;
                    if active {
                        let side_tile = pos + b.direction.turn_left().to_tile_delta();

                        // Step 1: push buffered item to preferred output, then toggle.
                        // If preferred is blocked but other is open, use it without toggling
                        // so the preferred side still gets the next item.
                        if let Some(item) = b.buffer {
                            let prefer_side = b.timer == 1;
                            let (pref_tile, other_tile) = if prefer_side {
                                (side_tile, out_tile)
                            } else {
                                (out_tile, side_tile)
                            };
                            let pref_open  = world.grid.get_belt(pref_tile) .map_or(false, |b| b.slots[0].is_empty());
                            let other_open = world.grid.get_belt(other_tile).map_or(false, |b| b.slots[0].is_empty());
                            if pref_open {
                                push = Some((pref_tile, SlotItem { prev_pos: TileGrid::tile_center(pos), ..item }));
                                b.buffer = None;
                                b.timer ^= 1;
                            } else if other_open {
                                push = Some((other_tile, SlotItem { prev_pos: TileGrid::tile_center(pos), ..item }));
                                b.buffer = None;
                                // don't toggle — preferred side still owed a turn
                            }
                        }

                        // Step 2: pull next item from input belt into buffer.
                        if b.buffer.is_none() {
                            if let Some(belt) = world.grid.get_belt(in_tile) {
                                let cell = belt.slots[SLOTS_PER_BELT - 1];
                                if cell.is_occupied() {
                                    let prev_pos = world.grid.get_belt_prev_pos(in_tile, SLOTS_PER_BELT - 1);
                                    let item = cell.to_slot_item(prev_pos);
                                    b.arriving      = Some(item);
                                    b.arriving_from = b.direction;
                                    b.buffer        = Some(item);
                                    pull            = Some(in_tile);
                                }
                            }
                        }
                    }
                }

                BuildingKind::Merger => {
                    // Gate on tier speed: T1 acts every 2 ticks, T2+ every tick.
                    let active = b.tier != 1 || tick % 2 == 0;
                    if active {
                        let side_tile = pos + b.direction.turn_right().to_tile_delta();

                        // Step 1: push buffered item to the output belt.
                        if let Some(item) = b.buffer {
                            let can_push = world.grid.get_belt(out_tile).map_or(false, |b| b.slots[0].is_empty());
                            if can_push {
                                push = Some((out_tile, SlotItem { prev_pos: TileGrid::tile_center(pos), ..item }));
                                b.buffer = None;
                            }
                        }

                        // Step 2: pull from preferred input into buffer.
                        // If preferred is empty but other has an item, use it without toggling.
                        if b.buffer.is_none() {
                            let behind_cell = world.grid.get_belt(in_tile)
                                .map(|b| b.slots[SLOTS_PER_BELT - 1])
                                .filter(|c| c.is_occupied());
                            let behind_prev = behind_cell.map(|_|
                                world.grid.get_belt_prev_pos(in_tile, SLOTS_PER_BELT - 1));

                            let side_cell = world.grid.get_belt(side_tile)
                                .map(|b| b.slots[SLOTS_PER_BELT - 1])
                                .filter(|c| c.is_occupied());
                            let side_prev = side_cell.map(|_|
                                world.grid.get_belt_prev_pos(side_tile, SLOTS_PER_BELT - 1));

                            let prefer_side = b.timer == 1;
                            let (chosen_cell, chosen_prev, chosen_tile, do_toggle): (Option<SlotCell>, Vec2, IVec2, bool) =
                                if prefer_side {
                                    if let (Some(c), Some(p)) = (side_cell, side_prev) {
                                        (Some(c), p, side_tile, true)
                                    } else if let (Some(c), Some(p)) = (behind_cell, behind_prev) {
                                        (Some(c), p, in_tile, false)
                                    } else {
                                        (None, Vec2::ZERO, in_tile, false)
                                    }
                                } else {
                                    if let (Some(c), Some(p)) = (behind_cell, behind_prev) {
                                        (Some(c), p, in_tile, true)
                                    } else if let (Some(c), Some(p)) = (side_cell, side_prev) {
                                        (Some(c), p, side_tile, false)
                                    } else {
                                        (None, Vec2::ZERO, in_tile, false)
                                    }
                                };

                            if let Some(cell) = chosen_cell {
                                let item = cell.to_slot_item(chosen_prev);
                                b.arriving = Some(item);
                                // Items from side_tile flow in turn_left direction (turn_right.opposite());
                                // items from in_tile flow in b.direction (the building's own direction).
                                b.arriving_from = if chosen_tile == side_tile {
                                    b.direction.turn_left()
                                } else {
                                    b.direction
                                };
                                b.buffer = Some(item);
                                pull     = Some(chosen_tile);
                                if do_toggle { b.timer ^= 1; }
                            }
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
                    // Animate from virtual slot 3 of the building tile → slot 0 on the
                    // output belt (8px in the belt's direction, matching normal belt velocity).
                    // Using tile_center was 20px = 2.5× belt speed.
                    let push_dir = world.grid.get_belt(belt_tile)
                        .map_or(u.new_state.direction, |b| b.direction);
                    world.grid.set_belt_prev_pos(belt_tile, 0,
                        TileGrid::slot_world_pos(u.pos, push_dir, SLOTS_PER_BELT - 1));
                }
            }
            if let Some(belt_tile) = u.pull {
                if let Some(belt) = world.grid.get_belt_mut(belt_tile) {
                    belt.slots[SLOTS_PER_BELT - 1] = SlotCell::EMPTY;
                }
            }
        }

        // Phase 4: when the output end of the underground pipe (slot 0) is
        // occupied and the paired UndergroundOut has an empty buffer, transfer.
        for &pos in &positions {
            let (cell, dir) = {
                let Some(b) = world.grid.get_building(pos) else { continue };
                if b.kind != BuildingKind::UndergroundIn { continue }
                if b.pipe_len == 0 || b.pipe[0].is_empty() { continue }
                (b.pipe[0], b.direction)
            };
            let Some((partner_pos, _)) = find_underground_exit(&world.grid, pos, dir) else { continue };
            if !world.grid.get_building(partner_pos).map_or(false, |b| b.buffer.is_none()) { continue }
            if let Some(b) = world.grid.get_building_mut(pos) { b.pipe[0] = SlotCell::EMPTY; }
            if let Some(b) = world.grid.get_building_mut(partner_pos) {
                let prev_pos = TileGrid::tile_center(pos);
                let item = cell.to_slot_item(prev_pos);
                b.buffer        = Some(item);
                b.arriving      = Some(item);
                b.arriving_from = b.direction;
            }
        }
    }

    /// Scan forward for the paired UndergroundOut. Returns its position and tile
    /// distance so callers can compute pipe capacity.
    fn find_underground_exit(
        grid: &crate::grid::TileGrid,
        pos: IVec2,
        dir: Direction,
    ) -> Option<(IVec2, u32)> {
        let delta = dir.to_tile_delta();
        for i in 1..=MAX_UNDERGROUND_DISTANCE {
            let candidate = pos + delta * i;
            if let Some(b) = grid.get_building(candidate) {
                if b.kind == BuildingKind::UndergroundOut && b.direction == dir {
                    return Some((candidate, i as u32));
                }
                // Another entrance in the same direction intercepts — stop scanning.
                if b.kind == BuildingKind::UndergroundIn && b.direction == dir {
                    return None;
                }
            }
        }
        None
    }
}

mod belts {
    use super::*;
    use crate::components::SlotCell;
    use crate::grid::{chunk_local_to_tile, ChunkCoord, TileGrid, TileKind};

    /// Slot-shifts per tick for each tier.
    ///   T1: 1 shift every 2 ticks  → transit 5 ticks → ~6/sec
    ///   T2: 1 shift every tick      → transit 3 ticks → 10/sec
    ///   T3: 2 shifts every tick     → transit 2 ticks → 15/sec
    fn tier_passes(tier: u8, tick: u64) -> usize {
        match tier {
            1 => if tick % 2 == 0 { 1 } else { 0 },
            3 => 2,
            _ => 1, // T2
        }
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
        // Also sets belt_prev for the destination slot to the source-belt
        // exit position so Stage C doesn't overwrite it and the render
        // lerps from the true origin rather than jumping to dest position.
        // -------------------------------------------------------------------
        for &(from, to, target) in &world.belt_transfers {
            let (cell, from_dir) = {
                let Some(belt) = world.grid.get_belt_mut(from) else { continue };
                let c = belt.slots[SLOTS_PER_BELT - 1];
                if c.is_empty() { continue }
                belt.slots[SLOTS_PER_BELT - 1] = SlotCell::EMPTY;
                (c, belt.direction)
            };
            if let Some(belt) = world.grid.get_belt_mut(to) {
                belt.slots[target] = cell;
                belt.just_arrived |= 1 << target;
            }
            // Lerp origin = exit of source belt. Stage C will leave this
            // untouched (just_arrived guard) so the render sees prev ≠ curr.
            let src_exit = TileGrid::slot_world_pos(from, from_dir, SLOTS_PER_BELT - 1);
            world.grid.set_belt_prev_pos(to, target, src_exit);
        }

        // -------------------------------------------------------------------
        // Stage C + record_prev: shift within-tile slots, then write final
        // positions to belt_prev. Fused into one chunk scan.
        // Parallel: each chunk mutates only its own tiles and belt_prev.
        // -------------------------------------------------------------------
        let tick = world.tick;
        #[cfg(feature = "parallel")]
        {
            use rayon::prelude::*;
            world.grid.chunks.par_iter_mut().for_each(|(coord, chunk)| {
                stage_c_and_record_prev(*coord, chunk, tick);
            });
        }
        #[cfg(not(feature = "parallel"))]
        {
            for (coord, chunk) in world.grid.chunks.iter_mut() {
                stage_c_and_record_prev(*coord, chunk, tick);
            }
        }
    }

    fn stage_c_and_record_prev(coord: ChunkCoord, chunk: &mut crate::grid::Chunk, tick: u64) {
        for (i, tile) in chunk.tiles.iter_mut().enumerate() {
            if let Some(TileKind::Belt(belt)) = tile.as_mut() {
                let passes = tier_passes(belt.tier, tick);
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
                // Preserve just_arrived before clearing — Stage B wrote the
                // source-belt exit pos into belt_prev for those slots and we
                // must not overwrite it here or the crossing lerp is lost.
                let prev_just_arrived = belt.just_arrived;
                belt.just_arrived = 0;
                let pos = chunk_local_to_tile(coord, i);
                for (slot_idx, slot) in belt.slots.iter().enumerate() {
                    if slot.is_occupied() && prev_just_arrived & (1 << slot_idx) == 0 {
                        chunk.belt_prev[i][slot_idx] =
                            TileGrid::slot_world_pos(pos, belt.direction, slot_idx);
                    }
                }
            }
        }
    }
}
