//! Fixed-timestep clock.
//!
//! Decouples sim tick rate from render rate. The browser will call
//! `Game::tick(dt)` from a `requestAnimationFrame` loop with whatever dt
//! the display gave us; this clock soaks variable dt and emits a steady
//! stream of fixed sim steps.

/// Sim runs at 30 Hz. Cheap, plenty for a factory game, and an integer
/// divisor of common refresh rates so visuals look stable.
pub const FIXED_DT: f32 = 1.0 / 30.0;

/// Cap on accumulated dt to avoid the spiral-of-death after a tab pause.
const MAX_ACCUM: f32 = 0.25;

#[derive(Default)]
pub struct SimClock {
    accumulator: f32,
    pub elapsed: f64,
    pub fixed_steps: u64,
}

impl SimClock {
    /// Drains accumulated time into fixed-size sim steps.
    pub fn advance<F: FnMut(f32)>(&mut self, dt: f32, mut step: F) {
        let dt = dt.clamp(0.0, MAX_ACCUM);
        self.accumulator += dt;
        while self.accumulator >= FIXED_DT {
            step(FIXED_DT);
            self.accumulator -= FIXED_DT;
            self.elapsed += FIXED_DT as f64;
            self.fixed_steps += 1;
        }
    }

    /// Sub-step alpha in [0, 1) for render-side interpolation.
    pub fn alpha(&self) -> f32 {
        self.accumulator / FIXED_DT
    }
}
