// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Cluster geometry and whole-device placement from ui/glyph_run.cpp.
//! Shaping, font fallback, the glyph atlas and colour emoji belong to GPUI.
#[derive(Clone, Debug, PartialEq)]
pub struct FontSpec {
    pub family: String,
    pub point_size: f64,
    pub bold: bool,
    pub italic: bool,
}
impl Default for FontSpec {
    fn default() -> Self {
        Self {
            family: String::new(),
            point_size: 10.,
            bold: false,
            italic: false,
        }
    }
}
pub fn pixel_size_for_points(points: f64) -> f64 {
    let size = (points * 96. / 72. * 100. + 0.5).floor() / 100.;
    (size + 0.5).floor().max(1.)
}
#[derive(Clone, Copy, Debug)]
pub struct GlyphCluster<'a> {
    pub text: &'a str,
    pub x: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct FontMetrics {
    pub pixel_size: f64,
    pub ascent_f: f64,
    pub descent_f: f64,
}
impl FontMetrics {
    pub fn ascent(self) -> i32 {
        self.ascent_f.round() as i32
    }
    pub fn descent(self) -> i32 {
        self.descent_f.round() as i32
    }
    pub fn height_f(self) -> f64 {
        self.ascent_f + self.descent_f
    }
    pub fn height(self) -> i32 {
        self.ascent() + self.descent()
    }
    pub fn strike_out_pos_f(self) -> f64 {
        self.ascent_f / 3.
    }
    pub fn strike_out_pos(self) -> i32 {
        (self.ascent() / 3).max(1)
    }
    pub fn overline_pos_f(self) -> f64 {
        self.ascent_f + 1.
    }
    pub fn overline_pos(self) -> i32 {
        self.ascent() + 1
    }
}
#[cfg(feature = "gpui-fast")]
pub use native::{GlyphRenderer, fill_device_rect, font_families};
#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::{
        geometry::{Color, PointF, Rect},
        painter::{Painter, Unsupported},
    };
    use gpui::{
        Font, FontFeatureTag, FontFeatures, ShapedLine, TextRun, Window, WindowTextSystem, px,
    };
    use std::collections::HashMap;
    impl FontSpec {
        pub fn native_font(&self) -> Font {
            let mut f = if self.family.is_empty() {
                Font::default()
            } else {
                gpui::font(self.family.clone())
            };
            if self.bold {
                f = f.bold()
            }
            if self.italic {
                f = f.italic()
            }
            f.features = FontFeatures::new([(FontFeatureTag::expect_valid(*b"kern"), 0)]);
            f
        }
    }
    impl FontMetrics {
        pub fn new(spec: &FontSpec, window: &Window) -> Self {
            let sys = window.text_system();
            let id = sys.resolve_font(&spec.native_font());
            let pixel_size = pixel_size_for_points(spec.point_size);
            let size = px(pixel_size as f32);
            Self {
                pixel_size,
                ascent_f: f64::from(sys.ascent(id, size)).abs(),
                descent_f: f64::from(sys.descent(id, size)).abs(),
            }
        }
    }
    pub struct GlyphRenderer {
        font: FontSpec,
        native: Font,
        scale: f64,
        device_size: f64,
        singles: HashMap<char, ShapedLine>,
        clusters: HashMap<String, ShapedLine>,
    }
    impl GlyphRenderer {
        pub fn new(font: FontSpec, scale: f64) -> Self {
            assert!(scale > 0. && scale.is_finite());
            Self {
                device_size: pixel_size_for_points(font.point_size) * scale,
                native: font.native_font(),
                font,
                scale,
                singles: Default::default(),
                clusters: Default::default(),
            }
        }
        pub fn font(&self) -> &FontSpec {
            &self.font
        }
        pub fn scale(&self) -> f64 {
            self.scale
        }
        pub fn cached_clusters(&self) -> usize {
            self.singles.len() + self.clusters.len()
        }
        pub fn clear_cache(&mut self) {
            self.singles.clear();
            self.clusters.clear();
        }
        fn shape<'a>(
            &'a mut self,
            text: &str,
            sys: &WindowTextSystem,
        ) -> Result<&'a ShapedLine, Unsupported> {
            if text.contains('\n') {
                return Err(Unsupported("multi-line glyph cluster"));
            }
            let make = || {
                sys.shape_line(
                    text.to_owned().into(),
                    px(self.device_size as f32),
                    &[TextRun {
                        font: self.native.clone(),
                        len: text.len(),
                        ..Default::default()
                    }],
                    None,
                )
            };
            let mut it = text.chars();
            if let (Some(ch), None) = (it.next(), it.next()) {
                if self.singles.len() >= 65536 && !self.singles.contains_key(&ch) {
                    self.singles.clear()
                }
                return Ok(self.singles.entry(ch).or_insert_with(make));
            }
            if self.clusters.len() >= 8192 && !self.clusters.contains_key(text) {
                self.clusters.clear()
            }
            Ok(self.clusters.entry(text.to_owned()).or_insert_with(make))
        }
        pub fn advance(&mut self, cluster: &str, w: &Window) -> Result<f64, Unsupported> {
            if cluster.is_empty() {
                return Ok(0.);
            }
            Ok(self.shape(cluster, w.text_system())?.width().into())
        }
        /// Device x/baseline from the painter origin. Glyph colour is not part of the cache key.
        pub fn draw(
            &mut self,
            p: &mut Painter<'_>,
            color: Color,
            baseline: f64,
            clusters: &[GlyphCluster<'_>],
        ) -> gpui::Result<()> {
            let [a, b, c, d, _, _] = p.transform().as_coeffs();
            if [a, b, c, d] != [1., 0., 0., 1.] {
                return Err(Unsupported("rotated glyph runs").into());
            }
            let offset = p.offset();
            let scale = p.scale();
            let ox = p.to_device(offset.x) as f64;
            let oy = p.to_device(offset.y) as f64 + baseline.round();
            let size = px((self.device_size / scale) as f32);
            let ink = p.ink(color);
            let sys = p.window.text_system().clone();
            // Check before emitting any glyph, including one in an earlier cluster.
            for cluster in clusters.iter().filter(|c| !c.text.is_empty()) {
                let line = self.shape(cluster.text, &sys)?;
                if p.opacity() != 1.
                    && line
                        .runs
                        .iter()
                        .any(|run| run.glyphs.iter().any(|g| g.is_emoji))
                {
                    return Err(Unsupported("per-emoji Painter opacity").into());
                }
            }
            p.masked(|w| {
                for cluster in clusters.iter().filter(|c| !c.text.is_empty()) {
                    let line = self.shape(cluster.text, &sys)?;
                    let x = ox + cluster.x.round();
                    for run in &line.runs {
                        for glyph in run.glyphs.iter() {
                            let at = PointF {
                                x: (x + f64::from(glyph.position.x)) / scale,
                                y: (oy + f64::from(glyph.position.y)) / scale,
                            }
                            .into();
                            if glyph.is_emoji {
                                w.paint_emoji(at, run.font_id, glyph.id, size)?
                            } else {
                                w.paint_glyph(at, run.font_id, glyph.id, size, ink.into())?
                            }
                        }
                    }
                }
                Ok(())
            })
        }
    }
    pub fn font_families(w: &Window) -> Vec<String> {
        let mut names = w.text_system().all_font_names();
        names.sort_by_key(|s| s.to_lowercase());
        names
    }
    /// Unlike Painter::fill_device_rect, glyph-run coordinates are relative to the painter origin.
    pub fn fill_device_rect(p: &mut Painter<'_>, r: Rect, c: Color) -> gpui::Result<()> {
        let o = p.offset();
        p.fill_device_rect(
            Rect {
                x: r.x + p.to_device(o.x),
                y: r.y + p.to_device(o.y),
                ..r
            },
            c,
        )
    }
}

#[cfg(target_os = "linux")]
pub use super::font_file::FontFamily;
#[cfg(target_os = "linux")]
pub use super::font_metrics_file::{FaceMetrics, FileFontMetrics};
