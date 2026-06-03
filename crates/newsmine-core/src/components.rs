//! ECS components.
//!
//! Each struct is a small, copyable bundle of data. Behavior lives in
//! [`crate::systems`]. Components are intentionally narrow — prefer many
//! small components over one fat one so systems can query precisely.
//!
//! Note: `Belt` is stored in [`crate::grid::TileGrid`], not in the ECS.
//! Buildings remain ECS entities because they have complex, heterogeneous
//! behavior. Belts don't.

use glam::{IVec2, Vec2};
use serde::{Deserialize, Serialize};

/// Position in world-space (pixels or sim units, decided at the renderer).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Position(pub Vec2);

/// Position snapped to the tile grid.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct TilePos(pub IVec2);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuildingKind {
    TipLine     = 0,
    PrWire      = 1,
    Stringer    = 2,
    FoiaOffice  = 3,
    Photographer = 4,
    FactChecker = 5,
    Editor      = 6,
    Newsroom    = 7,
    Newsstand   = 8,
    WebCms      = 9,
}

/// Full runtime state of a placed building. `Copy` so it can live inline in
/// `TileGrid` chunks with zero heap allocation.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct BuildingState {
    pub kind: BuildingKind,
    pub direction: Direction,
    /// Countdown ticks until the next production / consumption action.
    pub timer: u32,
    /// Ticks between actions (reset target for `timer`).
    pub period: u32,
    /// Internal item slot. Used by the transformer to hold an item while
    /// processing; always `None` for producer/consumer.
    pub buffer: Option<SlotItem>,
    /// Transient arrival animation slot. Set when an item is pulled from an
    /// adjacent belt; cleared at the start of the next tick. The snapshot
    /// renders this item lerping from its `prev_pos` (belt slot) toward the
    /// building center, giving a smooth "flowing in" visual.
    pub arriving: Option<SlotItem>,
    /// Lifetime items consumed (Newsstand display counter).
    pub consumed: u64,
}

impl BuildingState {
    pub fn new(kind: BuildingKind, direction: Direction) -> Self {
        let period: u32 = match kind {
            BuildingKind::TipLine     => 30, // 1 item/sec at 30 Hz
            BuildingKind::FactChecker => 60, // 2 sec transform
            _                         => 1,  // consumers act every tick
        };
        Self { kind, direction, timer: period, period, buffer: None, arriving: None, consumed: 0 }
    }
}

/// Number of item slots per belt tile. Tier affects advance speed, not count.
pub const SLOTS_PER_BELT: usize = 4;

/// Compact belt slot — kind + credibility only, 2 bytes.
/// `prev_pos` lives in `Chunk::belt_prev` so the advance hot path never
/// touches it, keeping the working set small (~1.2 MB at monster scale vs
/// the old ~7.2 MB with `prev_pos` inline).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotCell {
    /// `ItemKind` discriminant. `0xFF` is the empty sentinel.
    pub kind: u8,
    pub cred: u8, // 0..=100
}

impl SlotCell {
    pub const EMPTY: Self = Self { kind: 0xFF, cred: 0 };

    #[inline] pub fn is_empty(self) -> bool { self.kind == 0xFF }
    #[inline] pub fn is_occupied(self) -> bool { self.kind != 0xFF }

    pub fn from_item(item: SlotItem) -> Self {
        Self { kind: item.kind as u8, cred: item.credibility }
    }

    pub fn item_kind(self) -> ItemKind {
        debug_assert!(self.is_occupied(), "item_kind called on empty SlotCell");
        ItemKind::from_u8(self.kind)
    }

    pub fn to_slot_item(self, prev_pos: Vec2) -> SlotItem {
        SlotItem { kind: self.item_kind(), credibility: self.cred, prev_pos }
    }
}

/// Full item view used by buildings and animations. Belt slots use `SlotCell`;
/// this type is only constructed when something needs `prev_pos` (building
/// pull animation, building buffer).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SlotItem {
    pub kind: ItemKind,
    pub credibility: u8, // 0..=100
    pub prev_pos: Vec2,
}

/// A belt segment tile. Stored in [`crate::grid::TileGrid`], not the ECS.
///
/// Slots are ordered back-to-front: slot 0 is the input end, slot 3 is the
/// output end. Items advance toward slot 3 each tick.
///
/// `prev_pos` for each slot lives in `Chunk::belt_prev` so this struct stays
/// small (~12 bytes) and the advance loop keeps its working set in cache.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Belt {
    pub tier: u8,
    pub direction: Direction,
    pub slots: [SlotCell; SLOTS_PER_BELT],
    /// Bitmask: bit N set when slot N received a cross-tile transfer this tick.
    /// Stage C skips those slots to avoid double-advancing. Cleared end of C.
    #[serde(skip)]
    pub just_arrived: u8,
}

impl Belt {
    pub fn new(tier: u8, direction: Direction) -> Self {
        Self {
            tier,
            direction,
            slots: [SlotCell::EMPTY; SLOTS_PER_BELT],
            just_arrived: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    North = 0,
    East = 1,
    South = 2,
    West = 3,
}

impl Direction {
    pub fn to_tile_delta(self) -> IVec2 {
        match self {
            Direction::North => IVec2::new(0, -1),
            Direction::East  => IVec2::new(1, 0),
            Direction::South => IVec2::new(0, 1),
            Direction::West  => IVec2::new(-1, 0),
        }
    }

    pub fn opposite(self) -> Direction {
        match self {
            Direction::North => Direction::South,
            Direction::East  => Direction::West,
            Direction::South => Direction::North,
            Direction::West  => Direction::East,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum ItemKind {
    Tip = 0,
    PressRelease = 1,
    Quote = 2,
    Document = 3,
    Photo = 4,
    Interview = 5,
    DataSet = 6,
    ExpertTake = 7,
    // Story tier
    Brief = 8,
    NewsItem = 9,
    Feature = 10,
}

impl ItemKind {
    /// Convert a raw `u8` discriminant to `ItemKind`. Any value outside
    /// 0..=10 maps to `Feature` as a safe fallback.
    pub fn from_u8(n: u8) -> Self {
        match n {
            0 => Self::Tip,
            1 => Self::PressRelease,
            2 => Self::Quote,
            3 => Self::Document,
            4 => Self::Photo,
            5 => Self::Interview,
            6 => Self::DataSet,
            7 => Self::ExpertTake,
            8 => Self::Brief,
            9 => Self::NewsItem,
            _ => Self::Feature,
        }
    }
}
