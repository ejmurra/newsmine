//! Built-in game scenarios. Each scenario sets up an initial world state by
//! populating a TileGrid directly. Keep them small and self-contained.

use glam::IVec2;
use serde::{Deserialize, Serialize};

use crate::components::{Belt, BuildingKind, BuildingState, Direction, ItemKind, SlotCell};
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
