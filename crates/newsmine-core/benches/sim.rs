//! Simulation throughput benchmarks.
//!
//! Run with:   cargo bench -p newsmine-core
//! HTML report: target/criterion/report/index.html
//!
//! These measure how many sim ticks/sec the pure Rust core can sustain at
//! various scales — independent of rendering or WASM overhead. The target
//! is to comfortably exceed 30 ticks/sec (real-time) at each scale.

use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion};
use glam::IVec2;
use newsmine_core::components::{Belt, BuildingKind, BuildingState, Direction, ItemKind, SlotItem};
use newsmine_core::grid::TileGrid;
use newsmine_core::systems;
use newsmine_core::world::SimWorld;

// ---------------------------------------------------------------------------
// World builders
// ---------------------------------------------------------------------------

fn item(kind: ItemKind) -> SlotItem {
    SlotItem { kind, credibility: 80, prev_pos: glam::Vec2::ZERO }
}

/// Build a closed serpentine loop — same algorithm as `scenarios::build_serpentine`.
fn build_serpentine(grid: &mut TileGrid, n_rows: i32, x_min: i32, x_max: i32, y_top: i32) {
    assert!(n_rows % 2 == 0);
    let item_kinds = [
        ItemKind::Tip, ItemKind::PressRelease, ItemKind::Quote,
        ItemKind::Document, ItemKind::Photo, ItemKind::NewsItem,
    ];
    let mut circuit: Vec<(i32, i32, Direction)> = Vec::new();

    for row in 0..n_rows {
        let y = y_top + row;
        let is_last = row == n_rows - 1;
        if row % 2 == 0 {
            for x in x_min..x_max { circuit.push((x, y, Direction::East)); }
            circuit.push((x_max, y, Direction::South));
        } else if !is_last {
            for x in (x_min + 1..=x_max).rev() { circuit.push((x, y, Direction::West)); }
            circuit.push((x_min, y, Direction::South));
        } else {
            for x in (x_min..=x_max).rev() { circuit.push((x, y, Direction::West)); }
        }
    }
    let return_x = x_min - 1;
    let y_bottom = y_top + n_rows - 1;
    for y in (y_top + 1..=y_bottom).rev() { circuit.push((return_x, y, Direction::North)); }
    circuit.push((return_x, y_top, Direction::East));

    for (i, &(x, y, dir)) in circuit.iter().enumerate() {
        let mut belt = Belt::new(1, dir);
        if i % 2 == 0 {
            let kind = item_kinds[i % item_kinds.len()];
            belt.slots[2] = Some(item(kind));
        }
        grid.place_belt(IVec2::new(x, y), belt);
    }
    grid.init_item_prev_positions();
}

/// Small loop  — ~28 tiles, ~7 items  (baseline)
fn world_small() -> SimWorld {
    let mut w = SimWorld::new(0);
    build_serpentine(&mut w.grid, 2, 3, 16, 3);
    w
}

/// Squiggle — ~210 tiles, ~105 items
fn world_squiggle() -> SimWorld {
    let mut w = SimWorld::new(0);
    build_serpentine(&mut w.grid, 10, 3, 22, 3);
    w
}

/// Flood — ~2160 tiles, ~1080 items
fn world_flood() -> SimWorld {
    let mut w = SimWorld::new(0);
    build_serpentine(&mut w.grid, 30, 3, 72, 3);
    w
}

/// Mega — ~8400 tiles, ~4200 items  (headroom probe)
fn world_mega() -> SimWorld {
    let mut w = SimWorld::new(0);
    build_serpentine(&mut w.grid, 60, 3, 142, 3);
    w
}

/// Assembly line with one producer, one transformer, one consumer.
fn world_assembly() -> SimWorld {
    let mut w = SimWorld::new(0);
    w.grid.place_building(IVec2::new(0, 0), BuildingState::new(BuildingKind::TipLine, Direction::East));
    for x in 1..=5 { w.grid.place_belt(IVec2::new(x, 0), Belt::new(1, Direction::East)); }
    w.grid.place_building(IVec2::new(6, 0), BuildingState::new(BuildingKind::FactChecker, Direction::East));
    for x in 7..=11 { w.grid.place_belt(IVec2::new(x, 0), Belt::new(1, Direction::East)); }
    w.grid.place_building(IVec2::new(12, 0), BuildingState::new(BuildingKind::Newsstand, Direction::East));
    w
}

// ---------------------------------------------------------------------------
// Benchmarks
// ---------------------------------------------------------------------------

fn bench_single_tick(c: &mut Criterion) {
    let mut group = c.benchmark_group("single_tick");

    macro_rules! bench_world {
        ($name:expr, $builder:expr) => {
            group.bench_function($name, |b| {
                let mut w = $builder;
                b.iter(|| {
                    systems::run_fixed(black_box(&mut w), 1.0 / 30.0);
                });
            });
        };
    }

    bench_world!("small_28tiles", world_small());
    bench_world!("squiggle_210tiles", world_squiggle());
    bench_world!("flood_2160tiles", world_flood());
    bench_world!("mega_8400tiles", world_mega());
    bench_world!("assembly_line", world_assembly());

    group.finish();
}

/// How many real-time ticks/sec can we sustain? Measures 1000 ticks and
/// reports throughput so the output reads as "ticks/second".
fn bench_throughput(c: &mut Criterion) {
    let mut group = c.benchmark_group("throughput_1000_ticks");

    for (label, mut world) in [
        ("small",    world_small()),
        ("squiggle", world_squiggle()),
        ("flood",    world_flood()),
        ("mega",     world_mega()),
    ] {
        group.bench_with_input(BenchmarkId::new("ticks", label), label, |b, _| {
            b.iter(|| {
                for _ in 0..1000 {
                    systems::run_fixed(black_box(&mut world), 1.0 / 30.0);
                }
            });
        });
    }

    group.finish();
}

/// Snapshot build time — measures how long `snapshot::build` takes at each
/// scale, since it runs every rendered frame (60 Hz target).
fn bench_snapshot(c: &mut Criterion) {
    use newsmine_core::time::SimClock;

    let mut group = c.benchmark_group("snapshot_build");

    for (label, mut world) in [
        ("squiggle", world_squiggle()),
        ("flood",    world_flood()),
        ("mega",     world_mega()),
    ] {
        // Warm the world up so items are distributed
        for _ in 0..300 {
            systems::run_fixed(&mut world, 1.0 / 30.0);
        }
        let clock = SimClock::default();
        let mut items_buf = Vec::new();

        group.bench_with_input(BenchmarkId::new("build", label), label, |b, _| {
            b.iter(|| {
                newsmine_core::snapshot::build(
                    black_box(&world),
                    black_box(&clock),
                    black_box(&mut items_buf),
                );
            });
        });
    }

    group.finish();
}

criterion_group!(benches, bench_single_tick, bench_throughput, bench_snapshot);
criterion_main!(benches);
