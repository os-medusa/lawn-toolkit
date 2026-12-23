// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! The six original FastBlur weights; GPUI has no public sampled-element
//! effect that can use this pyramid. No fabricated GPU result.
pub fn fast_blur_weights(radius: f64) -> [f64; 6] {
    let lod = (radius / 64.).sqrt() * 1.2 - 0.2;
    let mut weights = std::array::from_fn(|i| {
        let d = (lod - (0.1 + 0.2 * i as f64)).abs();
        if d >= 0.5 { 0. } else { 1. - 2. * d }
    });
    let sum: f64 = weights.iter().sum();
    for w in &mut weights {
        *w /= sum;
    }
    weights
}
