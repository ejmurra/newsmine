// TypeScript mirrors of the serde-serialized Rust types. Keep in lockstep
// with crates/newsmine-core/src/{input,snapshot,components}.rs.

export type Direction = "North" | "East" | "South" | "West";

export type BuildingKind =
  | "TipLine"
  | "PrWire"
  | "Stringer"
  | "FoiaOffice"
  | "Photographer"
  | "FactChecker"
  | "Editor"
  | "Newsroom"
  | "Newsstand"
  | "WebCms"
  | "UndergroundIn"
  | "UndergroundOut"
  | "Splitter"
  | "Merger";

export type IVec2 = { x: number; y: number };

export type InputIntent =
  | { Hover: { tile: IVec2 } }
  | { PlaceBuilding: { kind: BuildingKind; tile: IVec2; rotation: Direction } }
  | { PlaceBeltSegment: { from: IVec2; to: IVec2; tier: number } }
  | { Demolish: { tile: IVec2 } }
  | { SetSimSpeed: { multiplier: number } };

export interface BuildingView {
  tile_x: number;
  tile_y: number;
  kind: number;       // BuildingKind discriminant
  direction: number;  // Direction discriminant
  has_item: boolean;  // transformer buffer occupied
}

export const BuildingKind = {
  TipLine:        0,
  PrWire:         1,
  Stringer:       2,
  FoiaOffice:     3,
  Photographer:   4,
  FactChecker:    5,
  Editor:         6,
  Newsroom:       7,
  Newsstand:      8,
  WebCms:         9,
  UndergroundIn:  10,
  UndergroundOut: 11,
  Splitter:       12,
  Merger:         13,
} as const;

// Keyed in the renderer by (tile_x, tile_y) — no entity id needed.
export interface BeltView {
  tile_x: number;
  tile_y: number;
  direction: number; // Direction discriminant: North=0 East=1 South=2 West=3
  tier: number;
}

export interface HudView {
  reach: number;
}

export interface FrameSnapshot {
  tick: number;
  alpha: number;
  grid_version: number;
  camera_hint: { focus_x: number; focus_y: number } | null;
  buildings: BuildingView[];
  belts: BeltView[];
  hud: HudView;
  // Items are NOT here — read via sim.itemsView() (typed-array over WASM memory).
}

// Items typed-array layout constants (mirrors snapshot.rs)
export const ITEM_STRIDE = 4; // f32s per item: [x, y, kind, credibility_norm]
export const ITEM_X = 0;
export const ITEM_Y = 1;
export const ITEM_KIND = 2;
export const ITEM_CRED = 3;

export interface ScenarioInfo {
  id: string;
  name: string;
  description: string;
}

export const ItemKind = {
  Tip: 0,
  PressRelease: 1,
  Quote: 2,
  Document: 3,
  Photo: 4,
  Interview: 5,
  DataSet: 6,
  ExpertTake: 7,
  Brief: 8,
  NewsItem: 9,
  Feature: 10,
} as const;
