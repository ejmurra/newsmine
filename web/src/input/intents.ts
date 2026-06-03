// Re-export the wire-format input types from the wasm bridge so the input
// layer doesn't reach across packages directly. Keeping a single import path
// here means swapping the wire format (e.g., to a binary protocol) only
// touches this file plus `wasm/types.ts`.

export type { InputIntent, BuildingKind, Direction, IVec2 } from "@/wasm/types";
