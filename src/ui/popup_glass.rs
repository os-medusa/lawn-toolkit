// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Source material for a compositor-owned popup, not a replacement shader.
//! A deferred GPUI popup has no separate configurable glass surface.
use super::glass_material::GlassMaterial;
pub fn popup_glass(dark_mode: bool) -> GlassMaterial {
    let (r, g, b) = if dark_mode {
        (0.17, 0.17, 0.19)
    } else {
        (1., 1., 1.)
    };
    GlassMaterial {
        blur_sigma: 6.,
        displacement: 20.,
        chroma: 0.03,
        saturation: 1.2,
        tint_red: r,
        tint_green: g,
        tint_blue: b,
        tint_alpha: 0.6,
        ..Default::default()
    }
}
#[derive(Default)]
pub struct PopupGlass {
    dark_mode: Option<bool>,
}
impl PopupGlass {
    /// On a host with a compositor-owned popup apply the material on a theme
    /// change. Without support the caller paints the original opaque fallback.
    pub fn update(
        &mut self,
        available: bool,
        dark_mode: bool,
        apply: impl FnOnce(GlassMaterial),
    ) -> bool {
        if !available {
            return false;
        }
        if self.dark_mode != Some(dark_mode) {
            self.dark_mode = Some(dark_mode);
            apply(popup_glass(dark_mode));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn popup_opt_in_keeps_upstream_material_defaults_and_updates_only_on_theme_change() {
        let mut material = PopupGlass::default();
        let mut applied = vec![];
        for (available, dark) in [(false, false), (true, false), (true, false), (true, true)] {
            assert_eq!(
                material.update(available, dark, |glass| applied.push(glass)),
                available
            );
        }
        assert_eq!(applied.len(), 2);
        assert_eq!((applied[0].tint_red, applied[0].tint_alpha), (1., 0.6));
        assert_eq!((applied[1].tint_red, applied[1].tint_blue), (0.17, 0.19));
        assert_eq!(
            (
                applied[0].blur_sigma,
                applied[0].displacement,
                applied[0].saturation,
                applied[0].chroma
            ),
            (6., 20., 1.2, 0.03)
        );
        assert_eq!(applied[1].ior, GlassMaterial::default().ior);
        assert_eq!(applied[1].rim, 0.);
    }
}
