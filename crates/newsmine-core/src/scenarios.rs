//! Built-in game scenarios. Each scenario sets up an initial world state by
//! populating a TileGrid directly. Keep them small and self-contained.

use glam::IVec2;
use serde::{Deserialize, Serialize};

use crate::components::{Belt, BuildingKind, BuildingState, Direction, ItemKind, MAX_UNDERGROUND_DISTANCE, SlotCell, SLOTS_PER_BELT};
use crate::grid::TileGrid;

// ---------------------------------------------------------------------------
// Registry
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScenarioInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

pub const ALL: &[ScenarioInfo] = &[
    ScenarioInfo {
        id: "assembly_line",
        name: "Assembly Line",
        description: "TipLine → belt → FactChecker → belt → Newsstand. Basic producer-transformer-consumer chain.",
    },
    ScenarioInfo {
        id: "weave",
        name: "Weave",
        description: "Rectangular loop with alternating T1/T2/T3 belt segments and blocked item pairs.",
    },
    ScenarioInfo {
        id: "loop_belt",
        name: "Loop Belt",
        description: "Clockwise 10×6 loop seeded with items — baseline throughput demo.",
    },
    ScenarioInfo {
        id: "squiggle",
        name: "Squiggle",
        description: "10-pass serpentine loop (~210 tiles, ~105 items) — throughput stress test.",
    },
    ScenarioInfo {
        id: "flood",
        name: "Flood",
        description: "30-pass × 70-wide serpentine loop (~2160 tiles, ~1080 items) — max throughput.",
    },
    ScenarioInfo {
        id: "mega",
        name: "Mega",
        description: "60-pass × 140-wide serpentine loop (~8400 tiles, ~4200 items) — headroom probe.",
    },
    ScenarioInfo {
        id: "stress",
        name: "Stress",
        description: "60-pass × 180-wide tiered serpentine (~10,860 tiles, ~21,720 items) — render limit probe.",
    },
    ScenarioInfo {
        id: "titan",
        name: "Titan",
        description: "120-pass × 250-wide tiered serpentine (~30,240 tiles, ~60,480 items) — absolute limit probe.",
    },
    ScenarioInfo {
        id: "monster",
        name: "Monster",
        description: "200-pass × 500-wide tiered serpentine (~100,200 tiles, ~200,400 items) — new ceiling probe.",
    },
    ScenarioInfo {
        id: "crossing",
        name: "Crossing",
        description: "Two belt lines cross each other using underground belts. Items on the horizontal line pass over; items on the vertical line go underground.",
    },
    ScenarioInfo {
        id: "split_merge",
        name: "Split & Merge",
        description: "Splitter routes one TipLine to two Newsstands (alternating). Merger combines two TipLines into one Newsstand.",
    },
];

/// Populate `grid` for the named scenario. Returns `Err` if `id` is unknown.
pub fn load(grid: &mut TileGrid, id: &str) -> Result<(), String> {
    match id {
        "assembly_line" => { assembly_line(grid); Ok(()) }
        "weave"         => { weave(grid);         Ok(()) }
        "loop_belt"     => { loop_belt(grid);     Ok(()) }
        "squiggle"      => { squiggle(grid);      Ok(()) }
        "flood"         => { flood(grid);         Ok(()) }
        "mega"          => { mega(grid);          Ok(()) }
        "stress"        => { stress(grid);        Ok(()) }
        "titan"         => { titan(grid);         Ok(()) }
        "monster"       => { monster(grid);       Ok(()) }
        "crossing"      => { crossing(grid);      Ok(()) }
        "split_merge"   => { split_merge(grid);   Ok(()) }
        _ => Err(format!("unknown scenario: {id}")),
    }
}

// ---------------------------------------------------------------------------
// Scenarios
// ---------------------------------------------------------------------------

/// Rectangular loop that cycles through T1/T2/T3 belt segments.
///
/// Layout: 16-wide × 8-tall loop (x=2..18, y=3..11) → 48 tiles.
/// Tiers rotate every 16 tiles: T1 (yellow), T2 (red), T3 (blue).
/// Items seeded in blocks of 4, with 4-tile gaps between blocks.
/// Two item kinds alternate per block: Tip and PressRelease.
fn weave(grid: &mut TileGrid) {
    let x0 = 2i32;
    let y0 = 3i32;
    let x1 = 18i32;
    let y1 = 11i32;

    // Build the closed rectangular circuit.
    let mut circuit: Vec<(i32, i32, Direction)> = Vec::new();

    // Top row: (x0, y0) → (x1-1, y0) East
    for x in x0..x1 {
        circuit.push((x, y0, Direction::East));
    }
    // Top-right corner + right column: (x1, y0..y1-1) South
    for y in y0..y1 {
        circuit.push((x1, y, Direction::South));
    }
    // Bottom-right corner + bottom row: (x1..x0+1, y1) West
    for x in (x0 + 1..=x1).rev() {
        circuit.push((x, y1, Direction::West));
    }
    // Bottom-left corner + left column: (x0, y1..y0+1) North
    for y in (y0 + 1..=y1).rev() {
        circuit.push((x0, y, Direction::North));
    }
    // circuit ends at (x0, y0+1) North, which feeds back into (x0, y0) East. ✓

    let n = circuit.len();
    // Tier segment length: divide the loop into thirds.
    let seg = n / 3;

    // Item block: 4 filled, 4 empty, alternating two kinds.
    let kind_a = ItemKind::Tip;
    let kind_b = ItemKind::PressRelease;

    for (i, &(x, y, dir)) in circuit.iter().enumerate() {
        let tier: u8 = if i < seg { 1 } else if i < seg * 2 { 2 } else { 3 };

        // Block pattern: 4 items, 4 gap, then repeat.
        let in_block = i % 8 < 4;
        let item: Option<SlotCell> = if in_block {
            let kind = if (i / 8) % 2 == 0 { kind_a } else { kind_b };
            Some(SlotCell { kind: kind as u8, cred: 80 })
        } else {
            None
        };

        let mut belt = Belt::new(tier, dir);
        if let Some(item) = item {
            belt.slots[2] = item;
        }
        grid.place_belt(IVec2::new(x, y), belt);
    }

    grid.init_item_prev_positions();
}

/// 10×6 clockwise rectangular belt loop, offset to tile (3,3).
/// Items seeded every 4 tiles cycling through Tip..NewsItem.
fn loop_belt(grid: &mut TileGrid) {
    let circuit: &[(i32, i32, Direction)] = &[
        // top row — East
        (3, 3, Direction::East),
        (4, 3, Direction::East),
        (5, 3, Direction::East),
        (6, 3, Direction::East),
        (7, 3, Direction::East),
        (8, 3, Direction::East),
        (9, 3, Direction::East),
        (10, 3, Direction::East),
        (11, 3, Direction::East),
        // top-right corner — South
        (12, 3, Direction::South),
        // right col — South
        (12, 4, Direction::South),
        (12, 5, Direction::South),
        (12, 6, Direction::South),
        (12, 7, Direction::South),
        // bottom-right corner — West
        (12, 8, Direction::West),
        // bottom row — West
        (11, 8, Direction::West),
        (10, 8, Direction::West),
        (9, 8, Direction::West),
        (8, 8, Direction::West),
        (7, 8, Direction::West),
        (6, 8, Direction::West),
        (5, 8, Direction::West),
        (4, 8, Direction::West),
        // bottom-left corner — North
        (3, 8, Direction::North),
        // left col — North
        (3, 7, Direction::North),
        (3, 6, Direction::North),
        (3, 5, Direction::North),
        (3, 4, Direction::North),
        // connects back to (3,3) East ✓
    ];

    let item_kinds = [
        ItemKind::Tip,
        ItemKind::PressRelease,
        ItemKind::Quote,
        ItemKind::Document,
        ItemKind::Photo,
        ItemKind::Brief,
        ItemKind::NewsItem,
    ];

    for (i, &(x, y, dir)) in circuit.iter().enumerate() {
        let mut belt = Belt::new(1, dir);
        if i % 4 == 0 {
            let kind = item_kinds[(i / 4) % item_kinds.len()];
            belt.slots[2] = SlotCell { kind: kind as u8, cred: 80 };
        }
        grid.place_belt(IVec2::new(x, y), belt);
    }

    grid.init_item_prev_positions();
}

/// Build a closed horizontal serpentine loop into `grid`.
///
/// The snake makes `n_rows` alternating East/West passes from `x_min` to
/// `x_max`, starting at `y_top`.  The last row (always West, enforced by
/// requiring `n_rows` to be even) exits to the return column at `x_min - 1`,
/// which runs North back to the start tile and closes the loop.
///
/// `item_every` controls seeding density (1 = every tile, 2 = every other, …).
fn build_serpentine(
    grid: &mut TileGrid,
    n_rows: i32,
    x_min: i32,
    x_max: i32,
    y_top: i32,
    item_every: usize,
) {
    debug_assert!(n_rows % 2 == 0, "n_rows must be even so the last row is West");

    let item_kinds = [
        ItemKind::Tip,
        ItemKind::PressRelease,
        ItemKind::Quote,
        ItemKind::Document,
        ItemKind::Photo,
        ItemKind::Interview,
        ItemKind::DataSet,
        ItemKind::ExpertTake,
        ItemKind::Brief,
        ItemKind::NewsItem,
        ItemKind::Feature,
    ];

    let mut circuit: Vec<(i32, i32, Direction)> = Vec::new();

    for row in 0..n_rows {
        let y = y_top + row;
        let is_last = row == n_rows - 1;

        if row % 2 == 0 {
            // East run: x_min..x_max-1 East, then right corner South
            for x in x_min..x_max {
                circuit.push((x, y, Direction::East));
            }
            circuit.push((x_max, y, Direction::South));
        } else if !is_last {
            // West run with left corner: x_max..x_min+1 West, then left corner South
            for x in (x_min + 1..=x_max).rev() {
                circuit.push((x, y, Direction::West));
            }
            circuit.push((x_min, y, Direction::South));
        } else {
            // Last West run: x_max..x_min West (no left corner — items exit to return col)
            for x in (x_min..=x_max).rev() {
                circuit.push((x, y, Direction::West));
            }
        }
    }

    // Return column: North from y_bottom to y_top+1, then East at y_top feeding
    // back into (x_min, y_top) — the first tile of row 0.
    let return_x = x_min - 1;
    let y_bottom = y_top + n_rows - 1;
    for y in (y_top + 1..=y_bottom).rev() {
        circuit.push((return_x, y, Direction::North));
    }
    circuit.push((return_x, y_top, Direction::East));

    for (i, &(x, y, dir)) in circuit.iter().enumerate() {
        let mut belt = Belt::new(1, dir);
        if i % item_every == 0 {
            let kind = item_kinds[i % item_kinds.len()];
            let credibility = 60 + ((i * 3) % 41) as u8;
            belt.slots[2] = SlotCell { kind: kind as u8, cred: credibility };
        }
        grid.place_belt(IVec2::new(x, y), belt);
    }

    grid.init_item_prev_positions();
}

/// Linear producer → transformer → consumer chain on a single row.
///
///   (3,5) TipLine E  →  (4-8,5) belts E  →  (9,5) FactChecker E
///                                         →  (10-14,5) belts E  →  (15,5) Newsstand E
fn assembly_line(grid: &mut TileGrid) {
    // Producer
    grid.place_building(
        IVec2::new(3, 5),
        BuildingState::new(BuildingKind::TipLine, Direction::East),
    );
    // First belt run
    for x in 4..=8 {
        grid.place_belt(IVec2::new(x, 5), Belt::new(1, Direction::East));
    }
    // Transformer
    grid.place_building(
        IVec2::new(9, 5),
        BuildingState::new(BuildingKind::FactChecker, Direction::East),
    );
    // Second belt run
    for x in 10..=14 {
        grid.place_belt(IVec2::new(x, 5), Belt::new(1, Direction::East));
    }
    // Consumer
    grid.place_building(
        IVec2::new(15, 5),
        BuildingState::new(BuildingKind::Newsstand, Direction::East),
    );
}

/// 10-pass serpentine, ~210 tiles, ~105 items.
fn squiggle(grid: &mut TileGrid) {
    build_serpentine(grid, 10, 3, 22, 3, 2);
}

/// 30-pass × 70-wide serpentine, ~2160 tiles, ~1080 items.
fn flood(grid: &mut TileGrid) {
    build_serpentine(grid, 30, 3, 72, 3, 2);
}

/// 60-pass × 140-wide serpentine, ~8400 tiles, ~4200 items — headroom probe.
fn mega(grid: &mut TileGrid) {
    build_serpentine(grid, 60, 3, 142, 3, 2);
}

/// 60-pass × 180-wide tiered serpentine — render limit probe.
///
/// ~10,860 belt tiles, ~21,720 items (slots 0 + 2 seeded per tile).
/// Tiers cycle every 20 tiles: T1 (yellow) -> T2 (red) -> T3 (blue),
/// producing diagonal colour bands across the serpentine.
fn stress(grid: &mut TileGrid) {
    const N_ROWS: i32     = 60;
    const X_MIN:  i32     = 3;
    const X_MAX:  i32     = 182;
    const Y_TOP:  i32     = 3;
    const TIER_SEG: usize = 20;

    let item_kinds = [ItemKind::Tip, ItemKind::PressRelease];

    let mut circuit: Vec<(i32, i32, Direction)> = Vec::new();

    for row in 0..N_ROWS {
        let y = Y_TOP + row;
        let is_last = row == N_ROWS - 1;

        if row % 2 == 0 {
            for x in X_MIN..X_MAX { circuit.push((x, y, Direction::East)); }
            circuit.push((X_MAX, y, Direction::South));
        } else if !is_last {
            for x in (X_MIN + 1..=X_MAX).rev() { circuit.push((x, y, Direction::West)); }
            circuit.push((X_MIN, y, Direction::South));
        } else {
            for x in (X_MIN..=X_MAX).rev() { circuit.push((x, y, Direction::West)); }
        }
    }

    let return_x = X_MIN - 1;
    let y_bottom = Y_TOP + N_ROWS - 1;
    for y in (Y_TOP + 1..=y_bottom).rev() { circuit.push((return_x, y, Direction::North)); }
    circuit.push((return_x, Y_TOP, Direction::East));

    for (i, &(x, y, dir)) in circuit.iter().enumerate() {
        let tier = ((i / TIER_SEG) % 3 + 1) as u8;

        let mut belt = Belt::new(tier, dir);
        belt.slots[0] = SlotCell { kind: item_kinds[i % 2] as u8, cred: 80 };
        belt.slots[2] = SlotCell { kind: item_kinds[(i + 1) % 2] as u8, cred: 80 };
        grid.place_belt(IVec2::new(x, y), belt);
    }

    grid.init_item_prev_positions();
}

/// 120-pass × 250-wide tiered serpentine — absolute limit probe.
///
/// ~30,240 belt tiles, ~60,480 items (slots 0 + 2 seeded per tile).
/// Tiers cycle every 20 tiles: T1 → T2 → T3, creating diagonal colour bands.
fn titan(grid: &mut TileGrid) {
    const N_ROWS: i32     = 120;
    const X_MIN:  i32     = 3;
    const X_MAX:  i32     = 252;
    const Y_TOP:  i32     = 3;
    const TIER_SEG: usize = 20;

    let item_kinds = [ItemKind::Tip, ItemKind::PressRelease];
    let mut circuit: Vec<(i32, i32, Direction)> = Vec::new();

    for row in 0..N_ROWS {
        let y = Y_TOP + row;
        let is_last = row == N_ROWS - 1;

        if row % 2 == 0 {
            for x in X_MIN..X_MAX { circuit.push((x, y, Direction::East)); }
            circuit.push((X_MAX, y, Direction::South));
        } else if !is_last {
            for x in (X_MIN + 1..=X_MAX).rev() { circuit.push((x, y, Direction::West)); }
            circuit.push((X_MIN, y, Direction::South));
        } else {
            for x in (X_MIN..=X_MAX).rev() { circuit.push((x, y, Direction::West)); }
        }
    }

    let return_x = X_MIN - 1;
    let y_bottom = Y_TOP + N_ROWS - 1;
    for y in (Y_TOP + 1..=y_bottom).rev() { circuit.push((return_x, y, Direction::North)); }
    circuit.push((return_x, Y_TOP, Direction::East));

    for (i, &(x, y, dir)) in circuit.iter().enumerate() {
        let tier = ((i / TIER_SEG) % 3 + 1) as u8;
        let mut belt = Belt::new(tier, dir);
        belt.slots[0] = SlotCell { kind: item_kinds[i % 2] as u8, cred: 80 };
        belt.slots[2] = SlotCell { kind: item_kinds[(i + 1) % 2] as u8, cred: 80 };
        grid.place_belt(IVec2::new(x, y), belt);
    }

    grid.init_item_prev_positions();
}

/// 200-pass × 500-wide tiered serpentine — new ceiling probe.
///
/// ~100,200 belt tiles, ~200,400 items (slots 0 + 2 seeded per tile).
/// Tiers cycle every 20 tiles: T1 → T2 → T3, creating diagonal colour bands.
/// 3.3× titan by tile count, 3.3× by item count.
fn monster(grid: &mut TileGrid) {
    const N_ROWS: i32     = 200;
    const X_MIN:  i32     = 3;
    const X_MAX:  i32     = 502;
    const Y_TOP:  i32     = 3;
    const TIER_SEG: usize = 20;

    let item_kinds = [ItemKind::Tip, ItemKind::PressRelease, ItemKind::Quote,
                      ItemKind::Document, ItemKind::Photo, ItemKind::Interview];
    let mut circuit: Vec<(i32, i32, Direction)> = Vec::new();

    for row in 0..N_ROWS {
        let y = Y_TOP + row;
        let is_last = row == N_ROWS - 1;

        if row % 2 == 0 {
            for x in X_MIN..X_MAX { circuit.push((x, y, Direction::East)); }
            circuit.push((X_MAX, y, Direction::South));
        } else if !is_last {
            for x in (X_MIN + 1..=X_MAX).rev() { circuit.push((x, y, Direction::West)); }
            circuit.push((X_MIN, y, Direction::South));
        } else {
            for x in (X_MIN..=X_MAX).rev() { circuit.push((x, y, Direction::West)); }
        }
    }

    let return_x = X_MIN - 1;
    let y_bottom = Y_TOP + N_ROWS - 1;
    for y in (Y_TOP + 1..=y_bottom).rev() { circuit.push((return_x, y, Direction::North)); }
    circuit.push((return_x, Y_TOP, Direction::East));

    for (i, &(x, y, dir)) in circuit.iter().enumerate() {
        let tier = ((i / TIER_SEG) % 3 + 1) as u8;
        let mut belt = Belt::new(tier, dir);
        belt.slots[0] = SlotCell { kind: item_kinds[i % item_kinds.len()] as u8, cred: 80 };
        belt.slots[2] = SlotCell { kind: item_kinds[(i + 1) % item_kinds.len()] as u8, cred: 80 };
        grid.place_belt(IVec2::new(x, y), belt);
    }

    grid.init_item_prev_positions();
}

/// Two belt lines crossing via underground belts.
///
/// Layout (tile coords):
///
///   Horizontal line (East, y=5):
///     TipLine(1,5) → belt(2..9,5) → Newsstand(10,5)
///
///   Vertical line (South, x=6):
///     TipLine(6,1) → belt(6,2..3) → UndergroundIn(6,4)
///     [underground passes under belt(6,5) — part of horizontal line]
///     UndergroundOut(6,6) → belt(6,7) → Newsstand(6,8)
///
/// Items on the East line cross over the underground tunnel at (6,5).
/// Items on the South line disappear at (6,4) and re-emerge at (6,6).
fn crossing(grid: &mut TileGrid) {
    // ── Horizontal East line ─────────────────────────────────────────────────
    grid.place_building(IVec2::new(1, 5), BuildingState::new(BuildingKind::TipLine, Direction::East));
    for x in 2..=9 {
        let mut belt = Belt::new(1, Direction::East);
        if x == 3 || x == 7 {
            belt.slots[2] = SlotCell { kind: ItemKind::Tip as u8, cred: 80 };
        }
        grid.place_belt(IVec2::new(x, 5), belt);
    }
    grid.place_building(IVec2::new(10, 5), BuildingState::new(BuildingKind::Newsstand, Direction::East));

    // ── Vertical South line ───────────────────────────────────────────────────
    grid.place_building(IVec2::new(6, 1), BuildingState::new(BuildingKind::TipLine, Direction::South));
    for y in 2..=3 {
        let mut belt = Belt::new(1, Direction::South);
        if y == 2 {
            belt.slots[2] = SlotCell { kind: ItemKind::PressRelease as u8, cred: 75 };
        }
        grid.place_belt(IVec2::new(6, y), belt);
    }
    // Underground entrance — dips under the East belt at (6,5)
    grid.place_building(IVec2::new(6, 4), BuildingState::underground(BuildingKind::UndergroundIn,  Direction::South, 1));
    // (6,5) is the East belt from the horizontal line — no South tile here
    // Underground exit
    grid.place_building(IVec2::new(6, 6), BuildingState::underground(BuildingKind::UndergroundOut, Direction::South, 1));
    grid.place_belt(IVec2::new(6, 7), Belt::new(1, Direction::South));
    grid.place_building(IVec2::new(6, 8), BuildingState::new(BuildingKind::Newsstand, Direction::South));

    finalize_underground_pairs(grid);
    grid.init_item_prev_positions();
}

/// Demonstrates splitter (1→2) and merger (2→1).
///
/// Splitter demo (y=3):
///   TipLine(2,3)E → belts(3..5,3)E → Splitter(6,3)E
///     → forward: belts(7..9,3)E → Newsstand(10,3)E
///     → side (North, turn_left of East): belts(6,2)(6,1)N → Newsstand(6,0)N
///
/// Merger demo (y=8):
///   TipLine(2,8)E  → belts(3..7,8)E  → Merger(8,8)E (behind input)
///   TipLine(8,12)N → belts(8,11)(8,10)(8,9)N → Merger(8,8)E (side/turn_right input)
///   → belts(9..11,8)E → Newsstand(12,8)E
fn split_merge(grid: &mut TileGrid) {
    // ── Splitter demo ────────────────────────────────────────────────────────
    grid.place_building(IVec2::new(2, 3), BuildingState::new(BuildingKind::TipLine, Direction::East));
    for x in 3..=5 {
        let mut belt = Belt::new(1, Direction::East);
        if x == 4 { belt.slots[2] = SlotCell { kind: ItemKind::Tip as u8, cred: 80 }; }
        grid.place_belt(IVec2::new(x, 3), belt);
    }
    grid.place_building(IVec2::new(6, 3), BuildingState::new(BuildingKind::Splitter, Direction::East));

    // Forward (East) output arm
    for x in 7..=9 {
        grid.place_belt(IVec2::new(x, 3), Belt::new(1, Direction::East));
    }
    grid.place_building(IVec2::new(10, 3), BuildingState::new(BuildingKind::Newsstand, Direction::East));

    // Side (North) output arm — turn_left of East = North
    // Splitter side_tile = (6,3) + North.to_tile_delta() = (6,2)
    for y in (1..=2).rev() {
        let mut belt = Belt::new(1, Direction::North);
        if y == 2 { belt.slots[2] = SlotCell { kind: ItemKind::PressRelease as u8, cred: 75 }; }
        grid.place_belt(IVec2::new(6, y), belt);
    }
    // Newsstand(6,0) North: in_tile = (6,0) + South.to_tile_delta() = (6,1). ✓
    grid.place_building(IVec2::new(6, 0), BuildingState::new(BuildingKind::Newsstand, Direction::North));

    // ── Merger demo ──────────────────────────────────────────────────────────
    // Behind input: TipLine → belts → Merger
    grid.place_building(IVec2::new(2, 8), BuildingState::new(BuildingKind::TipLine, Direction::East));
    for x in 3..=7 {
        let mut belt = Belt::new(1, Direction::East);
        if x == 5 { belt.slots[2] = SlotCell { kind: ItemKind::Tip as u8, cred: 80 }; }
        grid.place_belt(IVec2::new(x, 8), belt);
    }

    // Merger(8,8) East:
    //   behind in_tile  = (7,8)  — East belt feeds this
    //   side   side_tile = (8,9)  — turn_right(East)=South → (8,8)+(0,1) = (8,9)
    //   output out_tile  = (9,8)
    grid.place_building(IVec2::new(8, 8), BuildingState::new(BuildingKind::Merger, Direction::East));

    // Side input (North-facing belts flowing up from below)
    // TipLine(8,12)N feeds (8,11)(8,10)(8,9) North. Merger pulls from (8,9) slot 3.
    for y in (9..=11).rev() {
        let mut belt = Belt::new(1, Direction::North);
        if y == 10 { belt.slots[2] = SlotCell { kind: ItemKind::Quote as u8, cred: 70 }; }
        grid.place_belt(IVec2::new(8, y), belt);
    }
    grid.place_building(IVec2::new(8, 12), BuildingState::new(BuildingKind::TipLine, Direction::North));

    // Output arm (East)
    for x in 9..=11 {
        grid.place_belt(IVec2::new(x, 8), Belt::new(1, Direction::East));
    }
    grid.place_building(IVec2::new(12, 8), BuildingState::new(BuildingKind::Newsstand, Direction::East));

    grid.init_item_prev_positions();
}

/// After all underground In/Out tiles are placed, scan for pairs and set
/// pipe_len = distance × SLOTS_PER_BELT on each UndergroundIn.
/// Must be called before the first tick; pipe_len=0 leaves the building inert.
fn finalize_underground_pairs(grid: &mut TileGrid) {
    let positions = grid.building_tile_positions();
    for pos in positions {
        let dir = {
            let Some(b) = grid.get_building(pos) else { continue };
            if b.kind != BuildingKind::UndergroundIn { continue }
            b.direction
        };
        let delta = dir.to_tile_delta();
        for i in 1..=MAX_UNDERGROUND_DISTANCE {
            let candidate = pos + delta * i;
            let Some(b) = grid.get_building(candidate) else { continue };
            if b.kind == BuildingKind::UndergroundOut && b.direction == dir {
                let pipe_len = (i as usize * SLOTS_PER_BELT) as u8;
                if let Some(b) = grid.get_building_mut(pos) {
                    b.pipe_len = pipe_len;
                }
                break;
            }
            if b.kind == BuildingKind::UndergroundIn && b.direction == dir {
                break; // another entrance intercepts — no valid pair
            }
        }
    }
}
