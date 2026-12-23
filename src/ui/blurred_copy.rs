// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! BlurredCopy's auto-padding/size and blend parameters (no pixel effect).
use super::{
    geometry::RectF,
    multi_effect_blur::{multi_effect_blur_levels, multi_effect_blur_weights, texture_length},
};
#[derive(Clone, Copy, Debug)]
pub struct BlurredCopy {
    pub blur_max: f64,
    pub blur: f64,
}
impl Default for BlurredCopy {
    fn default() -> Self {
        Self {
            blur_max: 6.,
            blur: 0.5,
        }
    }
}
impl BlurredCopy {
    pub fn new(blur_max: f64, blur: f64) -> Self {
        Self { blur_max, blur }
    }
    pub fn visual_rect(&self, r: RectF) -> RectF {
        RectF {
            x: r.x - self.blur_max,
            y: r.y - self.blur_max,
            width: r.width + 2. * self.blur_max,
            height: r.height + 2. * self.blur_max,
        }
    }
    pub fn weights(&self) -> [f64; 6] {
        multi_effect_blur_weights(self.blur_max, self.blur)
    }
    pub fn level_sizes(&self, width: f64, height: f64, scale: f64) -> Vec<(i32, i32)> {
        let w = (width - 1e-6).ceil() + 2. * self.blur_max;
        let h = (height - 1e-6).ceil() + 2. * self.blur_max;
        let (mut iw, mut ih) = ((w / 16.).ceil() * 8., (h / 16.).ceil() * 8.);
        let mut out = vec![(texture_length(w, scale), texture_length(h, scale))];
        for _ in 0..multi_effect_blur_levels(self.blur_max) {
            out.push((texture_length(iw, scale), texture_length(ih, scale)));
            iw /= 2.;
            ih /= 2.;
        }
        out
    }
}
