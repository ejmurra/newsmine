// Belt + items-on-belts render layer.
//
// Belts: Sprite pool backed by 12 baked RenderTextures (3 tiers × 4 directions).
// syncBelts only runs on grid_version changes (layout is static during simulation).
//
// Items: single instanced Mesh — one draw call for all items regardless of count.
// Instance buffer written from the WASM Float32Array each frame; no Sprite objects.
// Both WebGPU (WGSL) and WebGL (GLSL) backends are covered.

import {
  Buffer,
  BufferUsage,
  Container,
  Geometry,
  GlProgram,
  Graphics,
  GpuProgram,
  Mesh,
  Rectangle,
  Shader,
  Sprite,
  type Texture,
} from "pixi.js";
import type { PixiApp } from "@/engine/pixi";
import type { BeltView, FrameSnapshot } from "@/wasm/types";
import { ITEM_STRIDE, ITEM_X, ITEM_Y, ITEM_KIND } from "@/wasm/types";

export interface BeltTimings { beltSyncMs: number; itemSyncMs: number }

export interface BeltsLayer {
  draw(snap: FrameSnapshot, items: Float32Array): BeltTimings;
}

const TILE = 32;
const BELT_INSET = 6;
const ITEM_RADIUS = 5;

const TIER_BG    = [0x78350f, 0x7f1d1d, 0x1e3a5f] as const;
const TIER_ARROW = [0xfbbf24, 0xef4444, 0x3b82f6] as const;

const DIR_ANGLE = [
  -Math.PI / 2, // North
  0,            // East
  Math.PI / 2,  // South
  Math.PI,      // West
];

function tileKey(b: BeltView): string {
  return `${b.tile_x},${b.tile_y}`;
}

function bakeBeltTextures(pixi: PixiApp): Texture[][] {
  return [0, 1, 2].map((ti) =>
    DIR_ANGLE.map((angle) => {
      const g = new Graphics();
      g.rect(BELT_INSET, BELT_INSET, TILE - BELT_INSET * 2, TILE - BELT_INSET * 2)
        .fill({ color: TIER_BG[ti]! });

      const cx = TILE / 2, cy = TILE / 2, aw = 6, ah = 8;
      g.moveTo(cx + Math.cos(angle) * ah,                      cy + Math.sin(angle) * ah)
        .lineTo(cx + Math.cos(angle + Math.PI * 0.75) * aw,   cy + Math.sin(angle + Math.PI * 0.75) * aw)
        .lineTo(cx + Math.cos(angle - Math.PI * 0.75) * aw,   cy + Math.sin(angle - Math.PI * 0.75) * aw)
        .fill({ color: TIER_ARROW[ti]!, alpha: 0.9 });

      // Explicit frame forces a 32×32 texture so the BELT_INSET margin is
      // preserved. Without this, generateTexture trims to the drawn content
      // bounds and the sprite renders with no left/top margin.
      const tex = pixi.app.renderer.generateTexture({
        target: g,
        frame: new Rectangle(0, 0, TILE, TILE),
      });
      g.destroy();
      return tex;
    }),
  );
}

// ---------------------------------------------------------------------------
// Instanced items shaders
// ---------------------------------------------------------------------------

// RGB float values matching KIND_COLORS in the original sprite renderer.
// 11 item kinds: Tip, PressRelease, Quote, Document, Photo, Interview,
//                DataSet, ExpertTake, Brief, NewsItem, Feature.
const WGSL_SRC = /* wgsl */`
struct GlobalUniforms {
    uProjectionMatrix:     mat3x3<f32>,
    uWorldTransformMatrix: mat3x3<f32>,
    uWorldColorAlpha:      vec4<f32>,
    uResolution:           vec2<f32>,
}
@group(0) @binding(0) var<uniform> globalUniforms : GlobalUniforms;

struct LocalUniforms {
    uTransformMatrix: mat3x3<f32>,
    uColor:           vec4<f32>,
    uRound:           f32,
}
@group(1) @binding(0) var<uniform> localUniforms : LocalUniforms;

struct VSIn {
    @location(0) aPosition : vec2f,
    @location(1) aOffset   : vec2f,
    @location(2) aKind     : f32,
}
struct VSOut {
    @builtin(position) position : vec4f,
    @location(0)       vKind    : f32,
}

@vertex
fn vsMain(in: VSIn) -> VSOut {
    var out: VSOut;
    out.vKind = in.aKind;
    let worldPos = in.aOffset + in.aPosition;
    let clip = globalUniforms.uProjectionMatrix
             * globalUniforms.uWorldTransformMatrix
             * localUniforms.uTransformMatrix
             * vec3f(worldPos, 1.0);
    out.position = vec4f(clip.xy, 0.0, 1.0);
    return out;
}

fn kindColor(k: i32) -> vec3f {
    switch k {
        case 0:  { return vec3f(0.961, 0.620, 0.043); }
        case 1:  { return vec3f(0.376, 0.647, 0.980); }
        case 2:  { return vec3f(0.204, 0.827, 0.600); }
        case 3:  { return vec3f(0.655, 0.545, 0.980); }
        case 4:  { return vec3f(0.984, 0.443, 0.522); }
        case 5:  { return vec3f(0.976, 0.451, 0.086); }
        case 6:  { return vec3f(0.220, 0.741, 0.973); }
        case 7:  { return vec3f(0.753, 0.518, 0.988); }
        case 8:  { return vec3f(0.988, 0.827, 0.302); }
        case 9:  { return vec3f(0.290, 0.867, 0.502); }
        default: { return vec3f(0.910, 0.475, 0.976); }
    }
}

@fragment
fn fsMain(@location(0) vKind: f32) -> @location(0) vec4f {
    return vec4f(kindColor(i32(vKind + 0.5)), 1.0);
}
`;

const GLSL_VERT = /* glsl */`
#version 300 es
in vec2 aPosition;
in vec2 aOffset;
in float aKind;
uniform mat3 uProjectionMatrix;
uniform mat3 uWorldTransformMatrix;
uniform mat3 uTransformMatrix;
out float vKind;
void main() {
    vKind = aKind;
    vec2 worldPos = aOffset + aPosition;
    vec3 clip = uProjectionMatrix * uWorldTransformMatrix * uTransformMatrix * vec3(worldPos, 1.0);
    gl_Position = vec4(clip.xy, 0.0, 1.0);
}`;

const GLSL_FRAG = /* glsl */`
#version 300 es
precision mediump float;
in float vKind;
out vec4 fragColor;
vec3 kindColor(int k) {
    if (k == 0)  return vec3(0.961, 0.620, 0.043);
    if (k == 1)  return vec3(0.376, 0.647, 0.980);
    if (k == 2)  return vec3(0.204, 0.827, 0.600);
    if (k == 3)  return vec3(0.655, 0.545, 0.980);
    if (k == 4)  return vec3(0.984, 0.443, 0.522);
    if (k == 5)  return vec3(0.976, 0.451, 0.086);
    if (k == 6)  return vec3(0.220, 0.741, 0.973);
    if (k == 7)  return vec3(0.753, 0.518, 0.988);
    if (k == 8)  return vec3(0.988, 0.827, 0.302);
    if (k == 9)  return vec3(0.290, 0.867, 0.502);
    return vec3(0.910, 0.475, 0.976);
}
void main() {
    fragColor = vec4(kindColor(int(vKind + 0.5)), 1.0);
}`;

// 8-triangle fan circle: 24 vertices × (x, y).
function makeCircleVerts(radius: number, segments: number): Float32Array {
  const verts: number[] = [];
  for (let i = 0; i < segments; i++) {
    const a0 = (i / segments) * Math.PI * 2;
    const a1 = ((i + 1) / segments) * Math.PI * 2;
    verts.push(0, 0);
    verts.push(Math.cos(a0) * radius, Math.sin(a0) * radius);
    verts.push(Math.cos(a1) * radius, Math.sin(a1) * radius);
  }
  return new Float32Array(verts);
}

// ---------------------------------------------------------------------------
// Layer factory
// ---------------------------------------------------------------------------

const INSTANCE_STRIDE = 3; // x, y, kind (floats)
const MAX_ITEMS = 250_000;

export function createBeltsLayer(root: Container, pixi: PixiApp): BeltsLayer {
  const beltContainer = new Container();
  const itemContainer = new Container();
  root.addChild(beltContainer);
  root.addChild(itemContainer);

  // --- Belt sprites (unchanged) ---
  const beltTextures = bakeBeltTextures(pixi);
  const beltPool = new Map<string, Sprite>();
  let lastBeltVersion = -1;

  // --- Instanced items mesh ---
  const instanceData = new Float32Array(MAX_ITEMS * INSTANCE_STRIDE);
  const instanceBuf  = new Buffer({
    data:  instanceData,
    usage: BufferUsage.VERTEX | BufferUsage.COPY_DST,
    label: "items-instance-data",
  });

  const geometry = new Geometry({
    attributes: {
      aPosition: {
        buffer: new Buffer({ data: makeCircleVerts(ITEM_RADIUS, 8), usage: BufferUsage.VERTEX }),
        format: "float32x2",
        stride: 8,
        offset: 0,
      },
      aOffset: {
        buffer: instanceBuf,
        format: "float32x2",
        stride: INSTANCE_STRIDE * 4,
        offset: 0,
        instance: true,
      },
      aKind: {
        buffer: instanceBuf,
        format: "float32",
        stride: INSTANCE_STRIDE * 4,
        offset: 8,
        instance: true,
      },
    },
    topology: "triangle-list",
    instanceCount: 0,
  });

  const shader = new Shader({
    gpuProgram: GpuProgram.from({
      vertex:   { source: WGSL_SRC, entryPoint: "vsMain" },
      fragment: { source: WGSL_SRC, entryPoint: "fsMain" },
    }),
    glProgram: GlProgram.from({
      vertex:   GLSL_VERT,
      fragment: GLSL_FRAG,
    }),
    resources: {},
  });

  const itemMesh = new Mesh({ geometry, shader });
  itemContainer.addChild(itemMesh);

  // --- Belt sync (grid_version-gated) ---
  function syncBelts(belts: BeltView[], gridVersion: number) {
    if (gridVersion === lastBeltVersion) return;
    lastBeltVersion = gridVersion;

    const seen = new Set<string>();
    for (const belt of belts) {
      const key = tileKey(belt);
      seen.add(key);

      let s = beltPool.get(key);
      if (!s) {
        s = new Sprite();
        beltPool.set(key, s);
        beltContainer.addChild(s);
      }

      const ti = Math.max(0, Math.min(2, belt.tier - 1));
      const di = Math.max(0, Math.min(3, belt.direction));
      s.texture = beltTextures[ti]![di]!;
      s.position.set(belt.tile_x * TILE, belt.tile_y * TILE);
    }

    for (const [key, s] of beltPool) {
      if (!seen.has(key)) {
        beltContainer.removeChild(s);
        s.destroy();
        beltPool.delete(key);
      }
    }
  }

  // --- Items sync (every frame, tight write loop) ---
  function syncItems(items: Float32Array) {
    const count = Math.min(items.length / ITEM_STRIDE, MAX_ITEMS);
    for (let i = 0; i < count; i++) {
      const s = i * ITEM_STRIDE;
      const d = i * INSTANCE_STRIDE;
      instanceData[d]!     = items[s + ITEM_X]!;
      instanceData[d + 1]! = items[s + ITEM_Y]!;
      instanceData[d + 2]! = items[s + ITEM_KIND]!;
    }
    instanceBuf.update(count * INSTANCE_STRIDE * 4); // bytes to upload
    geometry.instanceCount = count;
  }

  return {
    draw(snap, items) {
      const t0 = performance.now();
      syncBelts(snap.belts, snap.grid_version);
      const t1 = performance.now();
      syncItems(items);
      const t2 = performance.now();
      return { beltSyncMs: t1 - t0, itemSyncMs: t2 - t1 };
    },
  };
}
