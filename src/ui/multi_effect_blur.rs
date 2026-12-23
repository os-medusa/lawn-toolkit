// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Original effect parameters, not a replacement sampler or compositor.
pub fn texture_length(logical: f64, scale: f64) -> i32 {
    (((logical - 1e-6).ceil() * scale).round() as i32).max(1)
}
pub fn multi_effect_blur_weights(blur_max: f64, blur: f64) -> [f64; 6] {
    let lod = (blur * blur_max / 64.).sqrt() * 1.2 - 0.2;
    let mut weights =
        std::array::from_fn(|i| (1. - (lod - (0.1 + 0.2 * i as f64)).abs() * 2.).clamp(0., 1.));
    let sum: f64 = weights.iter().sum();
    for w in &mut weights {
        *w /= sum;
    }
    weights
}
pub fn multi_effect_blur_levels(blur_max: f64) -> usize {
    if blur_max > 32. {
        5
    } else if blur_max > 16. {
        4
    } else if blur_max > 8. {
        3
    } else if blur_max > 2. {
        2
    } else {
        1
    }
}
