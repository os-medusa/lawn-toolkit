// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Original vertical metrics from hhea/OS2/post and scalar horizontal
//! advances from hmtx. This reads font data; GPUI remains the renderer.
use super::{
    font_file::{FontConfiguration, FontFallback, FontMatch},
    glyph_run::{FontSpec, pixel_size_for_points},
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};
fn fixed(x: f64) -> f64 {
    (x * 64.).round() / 64.
}
fn mul_fix(a: i64, b: i64) -> i64 {
    let p = a * b;
    if p < 0 {
        -((-p + 0x8000) >> 16)
    } else {
        (p + 0x8000) >> 16
    }
}
fn div_fix(a: i64, b: i64) -> i64 {
    if b == 0 {
        return 0;
    }
    let q = ((a.abs() << 16) + b.abs() / 2) / b.abs();
    if (a < 0) != (b < 0) { -q } else { q }
}
#[derive(Clone, Copy, Debug)]
pub struct FaceMetrics {
    pub pixel_size: f64,
    pub ascent_f: f64,
    pub descent_f: f64,
    pub leading_f: f64,
    pub underline_pos_f: f64,
    pub line_width_f: f64,
}
impl FaceMetrics {
    pub fn from_face(f: &ttf_parser::Face<'_>, size: f64, bold: bool, hinted: bool) -> Self {
        let unit = f64::from(f.units_per_em());
        let k = size / unit;
        let a = f.tables().hhea;
        let (mut ascent, mut descent, mut leading) = (a.ascender, a.descender, a.line_gap);
        if let Some(os) = f.tables().os2 {
            if os.use_typographic_metrics() {
                if os.typographic_ascender() != 0 || os.typographic_descender() != 0 {
                    ascent = os.typographic_ascender();
                    descent = os.typographic_descender();
                    leading = os.typographic_line_gap();
                }
            } else if os.windows_ascender() != 0 || os.windows_descender() != 0 {
                ascent = os.windows_ascender();
                descent = os.windows_descender();
                leading = 0;
            }
        }
        let cv = |v: i32| {
            let n = fixed(f64::from(v) * k);
            if hinted { (n + 0.5).floor() } else { n }
        };
        let (u, t) = if let Some(post) = f.tables().post {
            let m = post.underline_metrics;
            let scale = div_fix(size as i64 * 64, i64::from(f.units_per_em()));
            let thickness = mul_fix(i64::from(m.thickness), scale);
            let center = -mul_fix(i64::from(m.position) - i64::from(m.thickness) / 2, scale);
            (
                (center - thickness / 2) as f64 / 64.,
                thickness as f64 / 64.,
            )
        } else {
            let score = (if bold { 700. } else { 400. }) * size;
            let mut t = (score / 7000.).floor();
            if t < 2. && score >= 1050. {
                t = 2.;
            }
            (((t * 2. + 3.) / 6.).floor(), t)
        };
        Self {
            pixel_size: size,
            ascent_f: cv(i32::from(ascent)),
            descent_f: cv(-i32::from(descent)),
            leading_f: cv(i32::from(leading)),
            underline_pos_f: u,
            line_width_f: t.max(1.),
        }
    }
    pub fn ascent(self) -> i32 {
        self.ascent_f.round() as i32
    }
    pub fn descent(self) -> i32 {
        self.descent_f.round() as i32
    }
    pub fn leading(self) -> i32 {
        self.leading_f.round() as i32
    }
    pub fn height_f(self) -> f64 {
        self.ascent_f + self.descent_f
    }
    pub fn height(self) -> i32 {
        self.ascent() + self.descent()
    }
    pub fn line_spacing_f(self) -> f64 {
        self.height_f() + self.leading_f
    }
    pub fn line_spacing(self) -> i32 {
        self.height() + self.leading()
    }
    pub fn underline_pos(self) -> i32 {
        self.underline_pos_f.round() as i32
    }
    pub fn line_width(self) -> i32 {
        self.line_width_f.round() as i32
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
pub struct FileFontMetrics {
    pub metrics: FaceMetrics,
    pub family: String,
    pub fixed_pitch: bool,
    source: Arc<[u8]>,
    index: u32,
    hinted: bool,
    fallback: Option<FontFallback>,
    files: HashMap<PathBuf, Arc<[u8]>>,
}
impl FileFontMetrics {
    pub fn from_file(path: &Path, index: u32, spec: &FontSpec, hinted: bool) -> Option<Self> {
        if index > 0xffff {
            return None;
        } // named instance axes are not silently ignored
        let data: Arc<[u8]> = std::fs::read(path).ok()?.into();
        let face = ttf_parser::Face::parse(&data, index).ok()?;
        let metrics = FaceMetrics::from_face(
            &face,
            pixel_size_for_points(spec.point_size),
            spec.bold,
            hinted,
        );
        let fixed_pitch = face.is_monospaced();
        Some(Self {
            metrics,
            family: spec.family.clone(),
            fixed_pitch,
            source: data,
            index,
            hinted,
            fallback: None,
            files: HashMap::new(),
        })
    }
    pub fn from_config(
        spec: &FontSpec,
        language: &str,
        scale: f64,
        hinted_layout: bool,
        cfg: &FontConfiguration,
    ) -> Option<Self> {
        let style = cfg.match_style(&spec.family, spec.bold, spec.italic, language)?;
        let hinted = scale == 1. && hinted_layout && cfg.horizontally_hinted_for(language);
        let mut this = Self::from_file(&style.path, style.index.try_into().ok()?, spec, hinted)?;
        this.family = style.family.clone();
        this.fixed_pitch = cfg
            .families(Some(&style.family))
            .iter()
            .any(|f| f.name.eq_ignore_ascii_case(&style.family) && f.fixed_pitch);
        this.fallback = cfg.fallback(&style.family, spec.italic, language);
        Some(this)
    }
    /// One nominal, unkerned advance per Unicode scalar exactly as the
    /// source's FontMetrics API (distinct from shaped paragraph width).
    pub fn horizontal_advance_f(&mut self, text: &str) -> f64 {
        let Some(face) = ttf_parser::Face::parse(&self.source, self.index).ok() else {
            return 0.;
        };
        let mut extra = HashMap::<(PathBuf, u32), Vec<char>>::new();
        let mut total = 0.;
        let width = |f: &ttf_parser::Face<'_>, glyph| {
            let v = f64::from(f.glyph_hor_advance(glyph).unwrap_or(0)) * self.metrics.pixel_size
                / f64::from(f.units_per_em());
            if self.hinted {
                v.round()
            } else {
                (v * 64.).floor() / 64.
            }
        };
        for ch in text.chars() {
            if let Some(id) = face.glyph_index(ch) {
                total += width(&face, id)
            } else if let Some(FontMatch { path, index, .. }) =
                self.fallback.as_mut().and_then(|f| f.typeface_for(ch))
                && (0..=65535).contains(&index)
            {
                extra.entry((path, index as u32)).or_default().push(ch)
            } else {
                total += width(&face, ttf_parser::GlyphId(0));
            }
        }
        for ((path, index), chars) in extra {
            let data = self
                .files
                .entry(path.clone())
                .or_insert_with(|| std::fs::read(path).unwrap_or_default().into());
            let fallback = ttf_parser::Face::parse(data, index).ok();
            for ch in chars {
                total += fallback
                    .as_ref()
                    .and_then(|f| f.glyph_index(ch).map(|g| width(f, g)))
                    .unwrap_or_else(|| width(&face, ttf_parser::GlyphId(0)));
            }
        }
        total
    }
    pub fn horizontal_advance(&mut self, text: &str) -> i32 {
        self.horizontal_advance_f(text).round() as i32
    }
}
