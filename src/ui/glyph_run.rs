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
        geometry::{Color, PointF, Rect, SizeF},
        painter::{Painter, Unsupported},
    };
    use gpui::{
        App, Font, FontFeatureTag, FontFeatures, LineLayout, ShapedGlyphs, ShapedLine, TextAlign,
        TextRun, TransformationMatrix, Window, WindowTextSystem, point, px,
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
        /// Native outline glyph scale/rotation, using GPUI Fast's public
        /// ShapedLine::paint_transformed. Device stretch is about the requested
        /// pivot relative to Painter's rounded origin, before Painter rotation.
        /// Unit stretch and no rotation take the existing fast path.
        ///
        /// GPUI's polychrome sprites have no transformation matrix. Return an
        /// error *before* drawing anything if transformed colour glyphs occur.
        /// The native line API also requires App; no private Window access.
        pub fn draw_stretched(
            &mut self,
            p: &mut Painter<'_>,
            color: Color,
            baseline: f64,
            clusters: &[GlyphCluster<'_>],
            stretch: SizeF,
            stretch_origin: PointF,
            cx: &mut App,
        ) -> gpui::Result<()> {
            let offset = p.offset();
            let scale = p.scale();
            let ox = f64::from(p.to_device(offset.x));
            let oy = f64::from(p.to_device(offset.y));
            // p.transform includes the logical painter offset; positions below
            // include its rounded device-pixel counterpart already.
            let [a, b, c, d, e, f] = p.transform().as_coeffs();
            let turn = TransformationMatrix {
                rotation_scale: [[a as f32, c as f32], [b as f32, d as f32]],
                translation: [
                    ((e - a * offset.x - c * offset.y) * scale) as f32,
                    ((f - b * offset.x - d * offset.y) * scale) as f32,
                ],
            };
            if [
                stretch.width,
                stretch.height,
                stretch_origin.x,
                stretch_origin.y,
                baseline,
            ]
            .into_iter()
            .any(|v| !v.is_finite())
            {
                return Err(Unsupported("non-finite glyph transform").into());
            }
            // A zero-axis stretch collapses the native sprite to zero area.
            if stretch.width == 0. || stretch.height == 0. {
                return Ok(());
            }
            let pivot_x = ox + stretch_origin.x;
            let pivot_y = oy + stretch_origin.y;
            let stretched = TransformationMatrix {
                rotation_scale: [[stretch.width as f32, 0.], [0., stretch.height as f32]],
                translation: [
                    ((1. - stretch.width) * pivot_x) as f32,
                    ((1. - stretch.height) * pivot_y) as f32,
                ],
            };
            let matrix = turn.compose(stretched);
            if matrix
                .rotation_scale
                .iter()
                .flatten()
                .chain(matrix.translation.iter())
                .any(|v| !v.is_finite())
            {
                return Err(Unsupported("non-finite glyph transform").into());
            }
            if matrix == TransformationMatrix::unit() && [a, b, c, d] == [1., 0., 0., 1.] {
                return self.draw(p, color, baseline, clusters);
            }

            let sys = p.window.text_system().clone();
            let ink = p.ink(color);
            // Validate every cluster before emitting the first glyph.
            for cluster in clusters.iter().filter(|c| !c.text.is_empty()) {
                let line = self.shape(cluster.text, &sys)?;
                if line
                    .runs
                    .iter()
                    .any(|run| run.glyphs.iter().any(|glyph| glyph.is_emoji))
                {
                    return Err(Unsupported("transformed colour glyphs").into());
                }
            }
            let device_y = oy + baseline.round();
            let unit = |v: f64| px((v / scale) as f32);
            let native = self.native.clone();
            let device_size = self.device_size;
            p.masked(|w| {
                for cluster in clusters.iter().filter(|c| !c.text.is_empty()) {
                    let cached = self.shape(cluster.text, &sys)?;
                    let x = ox + cluster.x.round();
                    // Retain the cached glyph IDs and positions. GPUI owns the
                    // shaping/decoration cache; the additional shape_line
                    // obtains the requested decoration colour, not a new font
                    // renderer. Its layout is replaced by the same cached
                    // device glyph geometry converted into logical units.
                    let mut line = sys.shape_line(
                        cluster.text.to_owned().into(),
                        px(device_size as f32),
                        &[TextRun {
                            font: native.clone(),
                            len: cluster.text.len(),
                            color: ink.into(),
                            ..Default::default()
                        }],
                        None,
                    );
                    let runs = cached
                        .runs
                        .iter()
                        .map(|run| {
                            let mut run = run.clone();
                            run.glyphs = ShapedGlyphs::from_vec(
                                run.glyphs
                                    .into_vec()
                                    .into_iter()
                                    .map(|mut glyph| {
                                        glyph.position = point(
                                            unit((x + f64::from(glyph.position.x)).round() - x),
                                            unit(
                                                (device_y + f64::from(glyph.position.y)).round()
                                                    - device_y,
                                            ),
                                        );
                                        glyph
                                    })
                                    .collect(),
                            );
                            run
                        })
                        .collect();
                    *line = std::sync::Arc::new(LineLayout {
                        font_size: unit(device_size),
                        width: unit(f64::from(cached.width)),
                        ascent: unit(f64::from(cached.ascent)),
                        descent: unit(f64::from(cached.descent)),
                        runs,
                        len: cached.len,
                    });
                    // ShapedLine paints from its line box, not its baseline.
                    // Invert exactly its (possibly signed) metric formula.
                    let height = line.ascent.abs() + line.descent.abs();
                    let ascent = (height - line.ascent - line.descent) / 2. + line.ascent;
                    line.paint_transformed(
                        point(unit(x), unit(device_y) - ascent),
                        height,
                        TextAlign::Left,
                        None,
                        matrix,
                        w,
                        cx,
                    )?;
                }
                Ok(())
            })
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
