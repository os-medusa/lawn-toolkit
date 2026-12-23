// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! FastBlurredCopy's logical level and device-pixel sizing, independent of
//! rendering. Exposing the original parameters does not implement capture.
use super::{fast_blur_effect::fast_blur_weights, multi_effect_blur::texture_length};
#[derive(Clone, Copy, Default, Debug)]
pub struct FastBlurredCopy {
    radius: f64,
}
impl FastBlurredCopy {
    pub fn new(radius: f64) -> Self {
        Self { radius }
    }
    pub fn radius(&self) -> f64 {
        self.radius
    }
    pub fn set_radius(&mut self, radius: f64) {
        self.radius = radius
    }
    pub fn weights(&self) -> [f64; 6] {
        fast_blur_weights(self.radius)
    }
    pub fn level_sizes(&self, width: f64, height: f64, scale: f64) -> Vec<(i32, i32)> {
        let (mut w, mut h) = (
            (width / 32. - 1e-9).ceil() * 32.,
            (height / 32. - 1e-9).ceil() * 32.,
        );
        let levels = self.weights().iter().rposition(|v| *v > 0.).unwrap_or(0);
        let mut out = vec![(texture_length(width, scale), texture_length(height, scale))];
        for _ in 0..levels {
            w /= 2.;
            h /= 2.;
            out.push((texture_length(w, scale), texture_length(h, scale)))
        }
        out
    }
}
