//! Integration tests for the simulation core.
//!
//! Each test builds a minimal world, runs fixed ticks, and asserts on the
//! resulting state. No rendering, no WASM — pure sim logic.

use glam::IVec2;
use newsmine_core::components::{
    Belt, BuildingKind, BuildingState, Direction, ItemKind, SlotItem, SLOTS_PER_BELT,
};
use newsmine_core::grid::TileGrid;
use newsmine_core::systems;
use newsmine_core::world::SimWorld;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn make_world() -> SimWorld {
    SimWorld::new(0)
}

fn tick(world: &mut SimWorld) {
    systems::run_fixed(world, 1.0 / 30.0);
}

fn tick_n(world: &mut SimWorld, n: u32) {
    for _ in 0..n {
        tick(world);
    }
}

fn item(kind: ItemKind) -> SlotItem {
    SlotItem { kind, credibility: 80, prev_pos: glam::Vec2::ZERO }
}

// ---------------------------------------------------------------------------
// Belt advance
// ---------------------------------------------------------------------------

#[test]
fn item_advances_one_slot_per_tick() {
    let mut w = make_world();
    let pos = IVec2::new(0, 0);
    let mut belt = Belt::new(1, Direction::East);
    belt.slots[0] = Some(item(ItemKind::Tip));
    w.grid.place_belt(pos, belt);

    tick(&mut w);

    let b = w.grid.get_belt(pos).unwrap();
    assert!(b.slots[0].is_none(), "slot 0 should be empty after advance");
    assert!(b.slots[1].is_some(), "item should be in slot 1");
}

#[test]
fn item_reaches_front_after_three_ticks() {
    let mut w = make_world();
    let pos = IVec2::new(0, 0);
    let mut belt = Belt::new(1, Direction::East);
    belt.slots[0] = Some(item(ItemKind::Tip));
    w.grid.place_belt(pos, belt);

    tick_n(&mut w, SLOTS_PER_BELT as u32 - 1);

    let b = w.grid.get_belt(pos).unwrap();
    assert!(b.slots[SLOTS_PER_BELT - 1].is_some(), "item should be at front slot");
    assert!(b.slots[0].is_none());
}

#[test]
fn item_transfers_to_next_tile() {
    let mut w = make_world();
    let a = IVec2::new(0, 0);
    let b_pos = IVec2::new(1, 0);

    let mut belt_a = Belt::new(1, Direction::East);
    belt_a.slots[SLOTS_PER_BELT - 1] = Some(item(ItemKind::PressRelease));
    w.grid.place_belt(a, belt_a);
    w.grid.place_belt(b_pos, Belt::new(1, Direction::East));

    tick(&mut w);

    let a_belt = w.grid.get_belt(a).unwrap();
    let b_belt = w.grid.get_belt(b_pos).unwrap();
    assert!(a_belt.slots[SLOTS_PER_BELT - 1].is_none(), "item should have left tile A");
    assert!(b_belt.slots[0].is_some(), "item should have arrived at tile B slot 0");
}

#[test]
fn full_belt_blocks_transfer() {
    let mut w = make_world();
    let a = IVec2::new(0, 0);
    let b_pos = IVec2::new(1, 0);

    let mut belt_a = Belt::new(1, Direction::East);
    belt_a.slots[SLOTS_PER_BELT - 1] = Some(item(ItemKind::Tip));
    w.grid.place_belt(a, belt_a);

    // Tile B is full — every slot occupied
    let mut belt_b = Belt::new(1, Direction::East);
    for s in belt_b.slots.iter_mut() {
        *s = Some(item(ItemKind::Quote));
    }
    w.grid.place_belt(b_pos, belt_b);

    tick(&mut w);

    // Item must stay at tile A's front slot
    let a_belt = w.grid.get_belt(a).unwrap();
    assert!(
        a_belt.slots[SLOTS_PER_BELT - 1].is_some(),
        "item should be blocked at tile A"
    );
}

// ---------------------------------------------------------------------------
// Buildings — producer
// ---------------------------------------------------------------------------

#[test]
fn tipline_produces_after_period_ticks() {
    let mut w = make_world();
    let building_pos = IVec2::new(0, 0);
    let belt_pos = IVec2::new(1, 0);

    w.grid.place_building(
        building_pos,
        BuildingState::new(BuildingKind::TipLine, Direction::East),
    );
    w.grid.place_belt(belt_pos, Belt::new(1, Direction::East));

    let period = BuildingState::new(BuildingKind::TipLine, Direction::East).period;
    tick_n(&mut w, period);

    let belt = w.grid.get_belt(belt_pos).unwrap();
    assert!(
        belt.slots.iter().any(|s| s.is_some()),
        "belt should have received an item after {period} ticks"
    );
}

#[test]
fn tipline_produces_tip_kind() {
    let mut w = make_world();
    w.grid.place_building(
        IVec2::new(0, 0),
        BuildingState::new(BuildingKind::TipLine, Direction::East),
    );
    w.grid.place_belt(IVec2::new(1, 0), Belt::new(1, Direction::East));

    let period = BuildingState::new(BuildingKind::TipLine, Direction::East).period;
    tick_n(&mut w, period);

    let belt = w.grid.get_belt(IVec2::new(1, 0)).unwrap();
    let item = belt.slots.iter().find_map(|s| s.as_ref()).unwrap();
    assert_eq!(item.kind, ItemKind::Tip);
}

#[test]
fn tipline_does_not_produce_when_belt_full() {
    let mut w = make_world();
    w.grid.place_building(
        IVec2::new(0, 0),
        BuildingState::new(BuildingKind::TipLine, Direction::East),
    );

    // Fill every slot — belt can't advance (slot 3 blocked, no next tile), so
    // slot 0 stays occupied when the building fires.
    let mut belt = Belt::new(1, Direction::East);
    for s in belt.slots.iter_mut() {
        *s = Some(item(ItemKind::Document));
    }
    w.grid.place_belt(IVec2::new(1, 0), belt);

    let period = BuildingState::new(BuildingKind::TipLine, Direction::East).period;
    tick_n(&mut w, period);

    // All slots should still be Documents; no Tip should appear.
    let b = w.grid.get_belt(IVec2::new(1, 0)).unwrap();
    assert!(
        b.slots.iter().all(|s| s.map(|i| i.kind) == Some(ItemKind::Document)),
        "fully occupied belt should block production — all slots should still be Document"
    );
}

// ---------------------------------------------------------------------------
// Buildings — transformer (FactChecker)
// ---------------------------------------------------------------------------

#[test]
fn factchecker_pulls_from_input_belt() {
    let mut w = make_world();
    let checker_pos = IVec2::new(2, 0);

    // Input belt with item already at front slot
    let mut in_belt = Belt::new(1, Direction::East);
    in_belt.slots[SLOTS_PER_BELT - 1] = Some(item(ItemKind::Tip));
    w.grid.place_belt(IVec2::new(1, 0), in_belt);

    w.grid.place_building(
        checker_pos,
        BuildingState::new(BuildingKind::FactChecker, Direction::East),
    );
    w.grid.place_belt(IVec2::new(3, 0), Belt::new(1, Direction::East));

    tick(&mut w);

    let b = w.grid.get_building(checker_pos).unwrap();
    assert!(b.buffer.is_some(), "FactChecker should have pulled the item into its buffer");

    let in_b = w.grid.get_belt(IVec2::new(1, 0)).unwrap();
    assert!(
        in_b.slots[SLOTS_PER_BELT - 1].is_none(),
        "input belt front slot should be empty after pull"
    );
}

#[test]
fn factchecker_outputs_newsitem_after_period() {
    let mut w = make_world();
    let checker_pos = IVec2::new(2, 0);

    let mut in_belt = Belt::new(1, Direction::East);
    in_belt.slots[SLOTS_PER_BELT - 1] = Some(item(ItemKind::Tip));
    w.grid.place_belt(IVec2::new(1, 0), in_belt);

    w.grid.place_building(
        checker_pos,
        BuildingState::new(BuildingKind::FactChecker, Direction::East),
    );
    w.grid.place_belt(IVec2::new(3, 0), Belt::new(1, Direction::East));

    // 1 tick to pull + period ticks to process
    let period = BuildingState::new(BuildingKind::FactChecker, Direction::East).period;
    tick_n(&mut w, 1 + period);

    let out_belt = w.grid.get_belt(IVec2::new(3, 0)).unwrap();
    let out_item = out_belt.slots.iter().find_map(|s| s.as_ref());
    assert!(out_item.is_some(), "output belt should have an item");
    assert_eq!(out_item.unwrap().kind, ItemKind::NewsItem, "transformed item should be NewsItem");
}

// ---------------------------------------------------------------------------
// Buildings — consumer (Newsstand)
// ---------------------------------------------------------------------------

#[test]
fn newsstand_consumes_item() {
    let mut w = make_world();
    let stand_pos = IVec2::new(2, 0);

    let mut in_belt = Belt::new(1, Direction::East);
    in_belt.slots[SLOTS_PER_BELT - 1] = Some(item(ItemKind::NewsItem));
    w.grid.place_belt(IVec2::new(1, 0), in_belt);

    w.grid.place_building(
        stand_pos,
        BuildingState::new(BuildingKind::Newsstand, Direction::East),
    );

    tick(&mut w);

    let stand = w.grid.get_building(stand_pos).unwrap();
    assert_eq!(stand.consumed, 1, "Newsstand should have consumed 1 item");

    let in_b = w.grid.get_belt(IVec2::new(1, 0)).unwrap();
    assert!(
        in_b.slots[SLOTS_PER_BELT - 1].is_none(),
        "consumed item should be removed from belt"
    );
}

// ---------------------------------------------------------------------------
// End-to-end assembly line
// ---------------------------------------------------------------------------

#[test]
fn assembly_line_produces_and_consumes() {
    let mut w = make_world();

    // TipLine at (0,0) facing East
    w.grid.place_building(IVec2::new(0, 0), BuildingState::new(BuildingKind::TipLine, Direction::East));
    // 3 belt tiles
    for x in 1..=3 {
        w.grid.place_belt(IVec2::new(x, 0), Belt::new(1, Direction::East));
    }
    // FactChecker at (4,0)
    w.grid.place_building(IVec2::new(4, 0), BuildingState::new(BuildingKind::FactChecker, Direction::East));
    // 3 more belt tiles
    for x in 5..=7 {
        w.grid.place_belt(IVec2::new(x, 0), Belt::new(1, Direction::East));
    }
    // Newsstand at (8,0)
    w.grid.place_building(IVec2::new(8, 0), BuildingState::new(BuildingKind::Newsstand, Direction::East));

    // Run long enough for one full cycle:
    // TipLine period (30) + belt transit (few ticks) + FactChecker period (60) + belt transit
    tick_n(&mut w, 120);

    let stand = w.grid.get_building(IVec2::new(8, 0)).unwrap();
    assert!(stand.consumed >= 1, "Newsstand should have consumed at least 1 item after 120 ticks");
}
