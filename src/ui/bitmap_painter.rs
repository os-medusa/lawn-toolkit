// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Paints into the caller's CPU bitmap with resvg's stock tiny-skia backend.
//! This is not a window renderer and cannot capture a GPUI surface.
use super::{
    bitmap::Bitmap,
    geometry::{Color, PointF, RectF},
    path::{FillRule, LineCap, LineJoin, Path},
};
use kurbo::{Affine, PathEl};
use resvg::tiny_skia as ts;
use std::sync::Arc;
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum CompositionMode {
    #[default]
    SourceOver,
    Source,
    SourceIn,
    DestinationIn,
    DestinationOut,
    Clear,
    Plus,
}
impl CompositionMode {
    fn native(self) -> ts::BlendMode {
        match self {
            Self::SourceOver => ts::BlendMode::SourceOver,
            Self::Source => ts::BlendMode::Source,
            Self::SourceIn => ts::BlendMode::SourceIn,
            Self::DestinationIn => ts::BlendMode::DestinationIn,
            Self::DestinationOut => ts::BlendMode::DestinationOut,
            Self::Clear => ts::BlendMode::Clear,
            Self::Plus => ts::BlendMode::Plus,
        }
    }
}
#[derive(Clone)]
struct State {
    xf: Affine,
    mode: CompositionMode,
    opacity: f64,
    aa: bool,
    clip: Option<Arc<ts::Mask>>,
}
fn transform(a: Affine) -> ts::Transform {
    let [a, b, c, d, e, f] = a.as_coeffs();
    ts::Transform::from_row(a as f32, b as f32, c as f32, d as f32, e as f32, f as f32)
}
pub(crate) fn path(p: &Path) -> Option<ts::Path> {
    let mut out = ts::PathBuilder::new();
    for v in p.verbs() {
        match *v {
            PathEl::MoveTo(a) => out.move_to(a.x as f32, a.y as f32),
            PathEl::LineTo(a) => out.line_to(a.x as f32, a.y as f32),
            PathEl::QuadTo(a, b) => out.quad_to(a.x as f32, a.y as f32, b.x as f32, b.y as f32),
            PathEl::CurveTo(a, b, c) => out.cubic_to(
                a.x as f32, a.y as f32, b.x as f32, b.y as f32, c.x as f32, c.y as f32,
            ),
            PathEl::ClosePath => out.close(),
        }
    }
    out.finish()
}
fn rule(r: FillRule) -> ts::FillRule {
    match r {
        FillRule::Winding => ts::FillRule::Winding,
        FillRule::EvenOdd => ts::FillRule::EvenOdd,
    }
}
fn pixels(b: &Bitmap<'_>) -> Option<ts::Pixmap> {
    if b.is_null() || i64::from(b.width()) * i64::from(b.height()) > 64 * 1024 * 1024 {
        return None;
    }
    let mut pix = ts::Pixmap::new(b.width() as u32, b.height() as u32)?;
    for (y, row) in pix
        .data_mut()
        .chunks_exact_mut(b.width() as usize * 4)
        .enumerate()
    {
        for (x, out) in row.chunks_exact_mut(4).enumerate() {
            let [a, r, g, b] = b.pixel(x as i32, y as i32).to_be_bytes();
            out.copy_from_slice(&[r, g, b, a]);
        }
    }
    Some(pix)
}
pub struct BitmapPainter<'a, 'b> {
    target: &'a mut Bitmap<'b>,
    surface: Option<ts::Pixmap>,
    state: State,
    saved: Vec<State>,
}
impl<'a, 'b> BitmapPainter<'a, 'b> {
    pub fn new(target: &'a mut Bitmap<'b>) -> Self {
        Self {
            surface: pixels(target),
            target,
            state: State {
                xf: Affine::IDENTITY,
                mode: CompositionMode::SourceOver,
                opacity: 1.,
                aa: false,
                clip: None,
            },
            saved: vec![],
        }
    }
    pub fn is_active(&self) -> bool {
        self.surface.is_some()
    }
    pub fn antialiasing(&self) -> bool {
        self.state.aa
    }
    pub fn set_antialiasing(&mut self, a: bool) {
        self.state.aa = a
    }
    pub fn transform(&self) -> Affine {
        self.state.xf
    }
    pub fn set_transform(&mut self, a: Affine) {
        self.state.xf = a
    }
    pub fn translate(&mut self, x: f64, y: f64) {
        self.state.xf *= Affine::translate((x, y))
    }
    pub fn scale(&mut self, x: f64, y: f64) {
        self.state.xf *= Affine::scale_non_uniform(x, y)
    }
    pub fn rotate(&mut self, radians: f64) {
        self.state.xf *= Affine::rotate(radians)
    }
    pub fn composition_mode(&self) -> CompositionMode {
        self.state.mode
    }
    pub fn set_composition_mode(&mut self, c: CompositionMode) {
        self.state.mode = c
    }
    pub fn opacity(&self) -> f64 {
        self.state.opacity
    }
    pub fn set_opacity(&mut self, o: f64) {
        self.state.opacity = o
    }
    pub fn save(&mut self) {
        self.saved.push(self.state.clone())
    }
    pub fn restore(&mut self) {
        if let Some(s) = self.saved.pop() {
            self.state = s
        }
    }
    pub fn clip_path(&mut self, p: &Path) {
        let Some(ref pix) = self.surface else { return };
        let path = path(p);
        let fill = rule(p.fill_rule);
        let xf = transform(self.state.xf);
        if let Some(mask) = &mut self.state.clip {
            let mask = Arc::make_mut(mask);
            if let Some(path) = path {
                mask.intersect_path(&path, fill, self.state.aa, xf)
            } else {
                mask.clear()
            }
        } else {
            let Some(mut mask) = ts::Mask::new(pix.width(), pix.height()) else {
                return;
            };
            if let Some(path) = path {
                mask.fill_path(&path, fill, self.state.aa, xf)
            }
            self.state.clip = Some(Arc::new(mask));
        }
    }
    pub fn clip_rect(&mut self, r: RectF) {
        let mut p = Path::new();
        p.add_rect(r);
        self.clip_path(&p)
    }
    fn paint(&self, c: Color) -> ts::Paint<'static> {
        let mut p = ts::Paint {
            anti_alias: self.state.aa,
            blend_mode: self.state.mode.native(),
            ..Default::default()
        };
        p.set_color_rgba8(
            c.r,
            c.g,
            c.b,
            (f64::from(c.a) * self.state.opacity.clamp(0., 1.)).round() as u8,
        );
        p
    }
    pub fn fill(&mut self, c: Color) {
        let mut paint = self.paint(c);
        paint.anti_alias = false;
        let Some(p) = self.surface.as_mut() else {
            return;
        };
        let r = ts::Rect::from_xywh(0., 0., p.width() as f32, p.height() as f32).unwrap();
        p.fill_rect(
            r,
            &paint,
            ts::Transform::identity(),
            self.state.clip.as_deref(),
        );
    }
    pub fn fill_rect(&mut self, r: RectF, c: Color) {
        let mut p = Path::new();
        p.add_rect(r);
        self.fill_path(&p, c)
    }
    pub fn fill_ellipse(&mut self, r: RectF, c: Color) {
        let mut p = Path::new();
        p.add_ellipse(r);
        self.fill_path(&p, c)
    }
    pub fn fill_path(&mut self, p: &Path, c: Color) {
        let paint = self.paint(c);
        let Some(surface) = self.surface.as_mut() else {
            return;
        };
        if let Some(path) = path(p) {
            surface.fill_path(
                &path,
                &paint,
                rule(p.fill_rule),
                transform(self.state.xf),
                self.state.clip.as_deref(),
            );
        }
    }
    pub fn stroke_path(
        &mut self,
        p: &Path,
        c: Color,
        width: f64,
        cap: LineCap,
        join: LineJoin,
        miter: f64,
    ) {
        let paint = self.paint(c);
        let Some(surface) = self.surface.as_mut() else {
            return;
        };
        let Some(path) = path(p) else {
            return;
        };
        let stroke = ts::Stroke {
            width: width as f32,
            miter_limit: miter as f32,
            line_cap: match cap {
                LineCap::Butt => ts::LineCap::Butt,
                LineCap::Round => ts::LineCap::Round,
                LineCap::Square => ts::LineCap::Square,
            },
            line_join: match join {
                LineJoin::Miter => ts::LineJoin::Miter,
                LineJoin::Round => ts::LineJoin::Round,
                LineJoin::Bevel => ts::LineJoin::Bevel,
            },
            ..Default::default()
        };
        surface.stroke_path(
            &path,
            &paint,
            &stroke,
            transform(self.state.xf),
            self.state.clip.as_deref(),
        );
    }
    pub fn draw_line(&mut self, a: PointF, b: PointF, c: Color, width: f64, cap: LineCap) {
        let mut p = Path::new();
        p.move_to(a);
        p.line_to(b);
        self.stroke_path(&p, c, width, cap, LineJoin::Bevel, 2.)
    }
    pub fn draw_polygon(
        &mut self,
        pts: &[PointF],
        fill: Option<Color>,
        stroke: Option<Color>,
        width: f64,
        join: LineJoin,
    ) {
        if pts.len() < 2 {
            return;
        }
        let mut p = Path::new();
        p.add_polygon(pts, true);
        if let Some(c) = fill {
            self.fill_path(&p, c)
        }
        if let Some(c) = stroke {
            self.stroke_path(&p, c, width, LineCap::Square, join, 2.)
        }
    }
    pub fn draw_bitmap_at(&mut self, top: PointF, b: &Bitmap<'_>) {
        self.draw_bitmap(
            RectF {
                x: top.x,
                y: top.y,
                width: f64::from(b.width()),
                height: f64::from(b.height()),
            },
            b,
            false,
        )
    }
    pub fn draw_bitmap(&mut self, r: RectF, b: &Bitmap<'_>, smooth: bool) {
        if r.width <= 0. || r.height <= 0. {
            return;
        }
        let Some(surface) = self.surface.as_mut() else {
            return;
        };
        let Some(src) = pixels(b) else { return };
        let xf = self.state.xf
            * Affine::translate((r.x, r.y))
            * Affine::scale_non_uniform(
                r.width / f64::from(b.width()),
                r.height / f64::from(b.height()),
            );
        let paint = ts::PixmapPaint {
            opacity: self.state.opacity.clamp(0., 1.) as f32,
            blend_mode: self.state.mode.native(),
            quality: if smooth {
                ts::FilterQuality::Bilinear
            } else {
                ts::FilterQuality::Nearest
            },
        };
        surface.draw_pixmap(
            0,
            0,
            src.as_ref(),
            &paint,
            transform(xf),
            self.state.clip.as_deref(),
        );
    }
}
impl Drop for BitmapPainter<'_, '_> {
    fn drop(&mut self) {
        if let Some(p) = self.surface.take() {
            for (y, row) in p.data().chunks_exact(p.width() as usize * 4).enumerate() {
                for (x, px) in row.chunks_exact(4).enumerate() {
                    self.target.set_pixel(
                        x as i32,
                        y as i32,
                        u32::from_be_bytes([px[3], px[0], px[1], px[2]]),
                    );
                }
            }
        }
    }
}
