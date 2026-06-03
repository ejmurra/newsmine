import { defineConfig } from "vite";
import wasm from "vite-plugin-wasm";
import topLevelAwait from "vite-plugin-top-level-await";
import { fileURLToPath } from "node:url";

export default defineConfig({
  plugins: [wasm(), topLevelAwait()],
  resolve: {
    alias: {
      "@": fileURLToPath(new URL("./src", import.meta.url)),
      "@wasm": fileURLToPath(new URL("./wasm", import.meta.url)),
      "@wasm-seq": fileURLToPath(new URL("./wasm-seq", import.meta.url)),
    },
  },
  server: {
    port: 5173,
    fs: {
      // wasm-pack output lives at ./wasm — let Vite read it.
      allow: ["."],
    },
    // Required for SharedArrayBuffer (wasm-bindgen-rayon thread pool).
    // Without these headers the browser blocks SharedArrayBuffer and
    // Rayon worker threads cannot be spawned.
    headers: {
      "Cross-Origin-Opener-Policy": "same-origin",
      "Cross-Origin-Embedder-Policy": "require-corp",
    },
  },
  build: {
    target: "es2022",
    sourcemap: true,
  },
  worker: {
    format: "es",
  },
});
