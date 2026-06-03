#!/usr/bin/env bash
# Build newsmine-wasm with Rayon parallelism enabled.
#
# Requires:
#   rustup toolchain nightly with rust-src component
#   wasm-pack
#
# Usage: ./scripts/build-wasm-parallel.sh
#
# The resulting wasm/js files are identical in location to the standard build
# (web/wasm/) so the dev server picks them up without any extra config.
# The dev server must serve Cross-Origin-Opener-Policy + Cross-Origin-Embedder-Policy
# headers (already set in vite.config.ts) for SharedArrayBuffer to be available.

set -euo pipefail

RUSTUP_TOOLCHAIN=nightly \
RUSTFLAGS="-C target-feature=+atomics,+bulk-memory,+mutable-globals" \
  wasm-pack build crates/newsmine-wasm \
    --target web \
    --out-dir ../../web/wasm \
    -- --features parallel -Z build-std=std,panic_abort

echo "Done. Parallel WASM written to web/wasm/"
