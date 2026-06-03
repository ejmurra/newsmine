//! wasm-bindgen surface for the NewsMine simulation.
//!
//! This crate is the *only* place we name browser-facing types. The core
//! sim crate stays platform-agnostic; everything web-shaped lives here.
//!
//! Built with `wasm-pack build crates/newsmine-wasm --target web --out-dir
//! ../../web/wasm`.

use newsmine_core::{ColdSnapshot, Game, HotSnapshot, InputIntent};
use wasm_bindgen::prelude::*;

// Re-export the Rayon thread-pool initialiser. JS calls this once at startup:
//   await init_thread_pool(navigator.hardwareConcurrency)
// Only present in parallel builds; non-parallel builds omit this export.
#[cfg(feature = "parallel")]
pub use wasm_bindgen_rayon::init_thread_pool;

#[wasm_bindgen(start)]
pub fn _start() {
    console_error_panic_hook::set_once();
}

#[wasm_bindgen]
pub struct NewsMine {
    inner: Game,
}

#[wasm_bindgen]
impl NewsMine {
    #[wasm_bindgen(constructor)]
    pub fn new(seed: u64) -> Self {
        Self {
            inner: Game::new(seed),
        }
    }

    #[wasm_bindgen]
    pub fn tick(&mut self, dt_seconds: f32) {
        self.inner.tick(dt_seconds);
    }

    #[wasm_bindgen(js_name = applyInput)]
    pub fn apply_input(&mut self, intent: JsValue) -> Result<(), JsValue> {
        let parsed: InputIntent = serde_wasm_bindgen::from_value(intent)
            .map_err(|e| JsValue::from_str(&format!("bad InputIntent: {e}")))?;
        self.inner.apply_input(parsed);
        Ok(())
    }

    /// Hot path: fills the items typed-array buffer and returns lightweight
    /// per-frame state (tick, alpha, hud). Call every render frame.
    /// Read item data via `items_ptr` / `items_len` immediately after.
    #[wasm_bindgen(js_name = snapshotHot)]
    pub fn snapshot_hot(&mut self) -> Result<JsValue, JsValue> {
        let hot: HotSnapshot = self.inner.snapshot_hot();
        serde_wasm_bindgen::to_value(&hot)
            .map_err(|e| JsValue::from_str(&format!("snapshot_hot: {e}")))
    }

    /// Cold path: returns belt and building arrays. Expensive at scale —
    /// call only when the tick has advanced and cache the result.
    #[wasm_bindgen(js_name = snapshotCold)]
    pub fn snapshot_cold(&self) -> Result<JsValue, JsValue> {
        let cold: ColdSnapshot = self.inner.snapshot_cold();
        serde_wasm_bindgen::to_value(&cold)
            .map_err(|e| JsValue::from_str(&format!("snapshot_cold: {e}")))
    }

    /// Byte offset into WASM linear memory for the items buffer.
    /// Layout: [x, y, kind_f32, credibility_norm, ...] × item_count.
    /// Read via: new Float32Array(wasm.memory.buffer, items_ptr(), items_len())
    #[wasm_bindgen(js_name = itemsPtr)]
    pub fn items_ptr(&self) -> u32 {
        self.inner.items_ptr() as u32
    }

    /// Number of f32 elements in the items buffer (item_count × 4).
    #[wasm_bindgen(js_name = itemsLen)]
    pub fn items_len(&self) -> usize {
        self.inner.items_len()
    }

    /// Reset the world and load the named scenario. Throws if id is unknown.
    #[wasm_bindgen(js_name = loadScenario)]
    pub fn load_scenario(&mut self, id: &str) -> Result<(), JsValue> {
        self.inner
            .load_scenario(id)
            .map_err(|e| JsValue::from_str(&e))
    }

    /// Returns a JS array of `{id, name, description}` objects for all
    /// registered scenarios.
    #[wasm_bindgen(js_name = listScenarios)]
    pub fn list_scenarios(&self) -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(Game::list_scenarios())
            .map_err(|e| JsValue::from_str(&format!("list_scenarios: {e}")))
    }
}
