//! The filters the aether shimmer is made with (`creature_sounds::aether`).

use std::f32::consts::{PI, TAU};

use super::RATE;

const SR: f32 = RATE as f32;

/// Chamberlin state-variable filter, its band-pass.
pub(crate) struct Svf {
    f: f32,
    damping: f32,
    low: f32,
    band: f32,
}

impl Svf {
    pub(crate) fn new(center: f32, q: f32) -> Self {
        let mut svf = Self { f: 0.0, damping: 1.0 / q, low: 0.0, band: 0.0 };
        svf.tune(center);
        svf
    }

    /// Kept well below the frequencies where this filter turns unstable.
    pub(crate) fn tune(&mut self, center: f32) {
        self.f = 2.0 * (PI * center.clamp(10.0, 7000.0) / SR).sin();
    }

    pub(crate) fn band(&mut self, x: f32) -> f32 {
        self.low += self.f * self.band;
        let high = x - self.low - self.damping * self.band;
        self.band += self.f * high;
        self.band
    }
}

/// One-pole low-pass (and the high-pass left over), for gentle slopes.
pub(crate) struct OnePole {
    a: f32,
    y: f32,
}

impl OnePole {
    pub(crate) fn new(cutoff: f32) -> Self {
        Self { a: 1.0 - (-TAU * cutoff / SR).exp(), y: 0.0 }
    }

    pub(crate) fn low(&mut self, x: f32) -> f32 {
        self.y += self.a * (x - self.y);
        self.y
    }

    pub(crate) fn high(&mut self, x: f32) -> f32 {
        x - self.low(x)
    }
}
