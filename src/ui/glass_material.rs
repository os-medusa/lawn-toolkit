// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Compositor glass settings from ui/window.h; this is data, not a renderer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassMaterial {
    pub blur_sigma: f64,
    pub bevel: f64,
    pub depth: f64,
    pub ior: f64,
    pub profile: f64,
    pub displacement: f64,
    pub chroma: f64,
    pub light_angle: f64,
    pub specular_intensity: f64,
    pub shininess: f64,
    pub sheen: f64,
    pub ambient_occlusion: f64,
    pub ambient_occlusion_radius: f64,
    pub saturation: f64,
    pub tint_red: f64,
    pub tint_green: f64,
    pub tint_blue: f64,
    pub tint_alpha: f64,
    pub rim: f64,
}
impl Default for GlassMaterial {
    fn default() -> Self {
        Self {
            blur_sigma: 1.2,
            bevel: 14.,
            depth: 16.,
            ior: 1.7,
            profile: 2.5,
            displacement: 36.,
            chroma: 0.05,
            light_angle: 50.,
            specular_intensity: 0.,
            shininess: 42.,
            sheen: 0.,
            ambient_occlusion: 0.,
            ambient_occlusion_radius: 4.,
            saturation: 1.,
            tint_red: 1.,
            tint_green: 1.,
            tint_blue: 1.,
            tint_alpha: 0.12,
            rim: 0.,
        }
    }
}
