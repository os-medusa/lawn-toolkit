// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Canvas2D (ui/canvas_2d.cpp), using GPUI's retained scene. No bitmap
//! renderer, surface access, Skia saveLayer, framebuffer reads or backdrop filters.
pub use super::retained_bitmap::RetainedBitmap;
use super::{
    geometry::{PointF, RectF},
    painter::{Unsupported, axis_aligned, intersect, mapped},
    path::{LineCap, LineJoin, Path},
};
pub use kurbo::Affine;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorF {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}
impl Default for ColorF {
    fn default() -> Self {
        Self {
            red: 0.,
            green: 0.,
            blue: 0.,
            alpha: 1.,
        }
    }
}
impl ColorF {
    #[cfg(feature = "gpui-fast")]
    fn native(self, opacity: f64) -> gpui::Rgba {
        gpui::Rgba {
            r: self.red as f32,
            g: self.green as f32,
            b: self.blue as f32,
            a: (self.alpha * opacity).clamp(0., 1.) as f32,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Composite {
    #[default]
    SourceOver,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    SoftLight,
    HardLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
    Clear,
    Copy,
    SourceIn,
    SourceOut,
    SourceAtop,
    DestinationOver,
    DestinationIn,
    DestinationOut,
    DestinationAtop,
    Xor,
    Lighter,
}
#[derive(Clone, Debug)]
struct State {
    transform: Affine,
    clip: RectF,
    alpha: f64,
    fill: ColorF,
    stroke: ColorF,
    line: kurbo::Stroke,
}
#[derive(Clone, Debug)]
struct Draw {
    command: Command,
    clip: RectF,
    ink: ColorF,
    alpha: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStopF {
    pub offset: f64,
    pub color: ColorF,
}
#[derive(Clone, Debug)]
enum Command {
    Path(Path),
    AxisGradient {
        bounds: RectF,
        angle: f32,
        stops: [GradientStopF; 2],
    },
    #[cfg(feature = "gpui-fast")]
    RetainedBitmap {
        bounds: RectF,
        bitmap: RetainedBitmap,
    },
    #[cfg(feature = "gpui-fast")]
    Bitmap {
        bounds: RectF,
        image: std::sync::Arc<gpui::RenderImage>,
    },
}
/// Commands keep their own geometry, clip and paint. Replay inside a GPUI canvas paint closure.
pub struct Canvas2D {
    base_scale: f64,
    state: State,
    stack: Vec<State>,
    draws: Vec<Draw>,
}
impl Canvas2D {
    pub fn new(base_scale: f64, bounds: RectF) -> Self {
        assert!(base_scale.is_finite() && base_scale > 0.);
        Self {
            base_scale,
            state: State {
                transform: Affine::IDENTITY,
                clip: bounds,
                alpha: 1.,
                fill: Default::default(),
                stroke: Default::default(),
                line: kurbo::Stroke::new(1.)
                    .with_start_cap(LineCap::Butt)
                    .with_end_cap(LineCap::Butt)
                    .with_join(LineJoin::Miter)
                    .with_miter_limit(10.),
            },
            stack: vec![],
            draws: vec![],
        }
    }
    pub fn save(&mut self) {
        self.stack.push(self.state.clone())
    }
    pub fn restore(&mut self) {
        if let Some(s) = self.stack.pop() {
            self.state = s
        }
    }
    pub fn transform(&self) -> Affine {
        self.state.transform
    }
    pub fn set_transform(&mut self, t: Affine) {
        self.state.transform = t;
    }
    pub fn concat(&mut self, t: Affine) {
        self.state.transform *= t;
    }
    pub fn translate(&mut self, dx: f64, dy: f64) {
        self.concat(Affine::translate((dx, dy)))
    }
    pub fn scale(&mut self, sx: f64, sy: f64) {
        self.concat(Affine::scale_non_uniform(sx, sy))
    }
    pub fn rotate(&mut self, radians: f64) {
        self.concat(Affine::rotate(radians))
    }
    pub fn device_scale(&self) -> f64 {
        self.base_scale * self.state.transform.determinant().abs().sqrt()
    }
    pub fn clip_to_rect(&mut self, r: RectF) -> Result<(), Unsupported> {
        if !axis_aligned(self.transform()) {
            return Err(Unsupported("transformed nonrectangular clip"));
        }
        let mapped_rect = if r.width <= 0. || r.height <= 0. {
            RectF::default()
        } else {
            mapped(self.transform(), r)
        };
        self.state.clip = intersect(self.state.clip, mapped_rect);
        Ok(())
    }
    pub fn clip_bounds(&self) -> RectF {
        if self.transform().determinant() == 0. {
            return RectF::default();
        }
        mapped(self.transform().inverse(), self.state.clip)
    }
    pub fn global_alpha(&self) -> f64 {
        self.state.alpha
    }
    pub fn set_global_alpha(&mut self, n: f64) {
        self.state.alpha = n
    }
    pub fn fill_color(&self) -> ColorF {
        self.state.fill
    }
    pub fn set_fill_color(&mut self, c: ColorF) {
        self.state.fill = c;
    }
    pub fn stroke_color(&self) -> ColorF {
        self.state.stroke
    }
    pub fn set_stroke_color(&mut self, c: ColorF) {
        self.state.stroke = c;
    }
    pub fn set_line_width(&mut self, n: f64) {
        self.state.line.width = n
    }
    pub fn line_width(&self) -> f64 {
        self.state.line.width
    }
    pub fn set_line_cap(&mut self, cap: LineCap) {
        self.state.line.start_cap = cap;
        self.state.line.end_cap = cap;
    }
    pub fn set_line_join(&mut self, join: LineJoin) {
        self.state.line.join = join
    }
    pub fn set_miter_limit(&mut self, v: f64) {
        self.state.line.miter_limit = v
    }
    pub fn set_line_dash(&mut self, lengths: &[f64], offset: f64) {
        let mut v: Vec<f64> = lengths.iter().map(|l| l.max(0.)).collect();
        if v.len() % 2 == 1 {
            v.extend_from_within(..)
        }
        if v.iter().all(|n| *n == 0.) {
            v.clear()
        }
        self.state.line.dash_pattern = v.into_iter().collect();
        self.state.line.dash_offset = offset;
    }
    pub fn line_dash(&self) -> (&[f64], f64) {
        (&self.state.line.dash_pattern, self.state.line.dash_offset)
    }
    pub fn set_composite(&mut self, mode: Composite) -> Result<(), Unsupported> {
        if mode != Composite::SourceOver {
            Err(Unsupported(
                "per-draw compositing modes other than SourceOver",
            ))
        } else {
            Ok(())
        }
    }
    pub fn set_antialias(&mut self, enabled: bool) -> Result<(), Unsupported> {
        if enabled {
            Ok(())
        } else {
            Err(Unsupported("disable native path antialiasing"))
        }
    }
    pub fn clear_rect(&mut self, _: RectF) -> Result<(), Unsupported> {
        Err(Unsupported("clear underlying pixels"))
    }
    pub fn clip_to_path(&mut self, _: &Path) -> Result<(), Unsupported> {
        Err(Unsupported("arbitrary path clip"))
    }
    pub fn begin_group(&mut self) -> Result<(), Unsupported> {
        Err(Unsupported("isolated offscreen compositing groups"))
    }
    pub fn blur_backdrop(&mut self, _: &Path, _: f64) -> Result<(), Unsupported> {
        Err(Unsupported("per-path framebuffer backdrop blur"))
    }
    fn record(&mut self, path: &Path, ink: ColorF) {
        if path.is_empty()
            || self.state.clip.width <= 0.
            || self.state.clip.height <= 0.
            || self.transform().determinant() == 0.
        {
            return;
        }
        self.draws.push(Draw {
            command: Command::Path(path.transformed(self.transform().as_coeffs())),
            clip: self.state.clip,
            ink,
            alpha: self.state.alpha,
        });
    }
    pub fn fill_path(&mut self, p: &Path) {
        self.record(p, self.state.fill)
    }
    pub fn stroke_path(&mut self, p: &Path) {
        if self.line_width() > 0. {
            let outline = p.stroke_outline(&self.state.line);
            self.record(&outline, self.state.stroke)
        }
    }
    pub fn fill_rect(&mut self, r: RectF) {
        let mut p = Path::new();
        p.add_rect(r);
        self.fill_path(&p)
    }
    pub fn stroke_rect(&mut self, r: RectF) {
        let mut p = Path::new();
        p.add_rect(r);
        self.stroke_path(&p)
    }
    /// Native 2-stop axial gradient across the clip. Padding at each end is
    /// independent as in Canvas2D: an unpadded endpoint clips the half-plane.
    pub fn fill_linear_gradient(
        &mut self,
        stops: &[GradientStopF],
        start: PointF,
        end: PointF,
        pad_start: bool,
        pad_end: bool,
    ) -> Result<(), Unsupported> {
        if stops.is_empty() || self.state.clip.width <= 0. || self.state.clip.height <= 0. {
            return Ok(());
        }
        if stops.len() != 2 || !axis_aligned(self.transform()) {
            return Err(Unsupported("multi-stop or transformed oblique gradient"));
        }
        let t = self.transform();
        let a = t * kurbo::Point::new(start.x, start.y);
        let b = t * kurbo::Point::new(end.x, end.y);
        let mut bounds = self.state.clip;
        let (vertical, begin, end) = if (b.x - a.x).abs() < 1e-10 && b.y != a.y {
            (true, a.y, b.y)
        } else if (b.y - a.y).abs() < 1e-10 && b.x != a.x {
            (false, a.x, b.x)
        } else {
            return Err(Unsupported("oblique or zero-length gradient"));
        };
        let fwd = end > begin;
        let mut lo = if vertical { bounds.y } else { bounds.x };
        let mut hi = if vertical {
            bounds.bottom()
        } else {
            bounds.right()
        };
        if !pad_start {
            if fwd {
                lo = lo.max(begin)
            } else {
                hi = hi.min(begin)
            }
        }
        if !pad_end {
            if fwd {
                hi = hi.min(end)
            } else {
                lo = lo.max(end)
            }
        }
        if hi <= lo {
            return Ok(());
        }
        if vertical {
            bounds.y = lo;
            bounds.height = hi - lo
        } else {
            bounds.x = lo;
            bounds.width = hi - lo
        }
        let map_stop = |s: GradientStopF| {
            let v = begin + s.offset * (end - begin);
            GradientStopF {
                offset: if fwd {
                    (v - lo) / (hi - lo)
                } else {
                    (hi - v) / (hi - lo)
                },
                ..s
            }
        };
        let angle = match (vertical, fwd) {
            (true, true) => 180.,
            (true, false) => 0.,
            (false, true) => 90.,
            (false, false) => 270.,
        };
        self.draws.push(Draw {
            clip: self.state.clip,
            alpha: self.state.alpha,
            ink: Default::default(),
            command: Command::AxisGradient {
                bounds,
                angle,
                stops: [map_stop(stops[0]), map_stop(stops[1])],
            },
        });
        Ok(())
    }
    /// The retained stock GPUI image handle uploads through GPUI's sprite atlas.
    #[cfg(feature = "gpui-fast")]
    pub fn draw_bitmap(
        &mut self,
        image: std::sync::Arc<gpui::RenderImage>,
        bounds: RectF,
        mirrored: bool,
    ) -> Result<(), Unsupported> {
        if bounds.width <= 0. || bounds.height <= 0. || image.frame_count() == 0 {
            return Ok(());
        }
        let [a, b, c, d, _, _] = self.transform().as_coeffs();
        if mirrored || b != 0. || c != 0. || a < 0. || d < 0. || self.global_alpha() != 1. {
            return Err(Unsupported("rotated, mirrored or per-image opacity bitmap"));
        }
        self.draws.push(Draw {
            clip: self.state.clip,
            alpha: 1.,
            ink: Default::default(),
            command: Command::Bitmap {
                bounds: mapped(self.transform(), bounds),
                image,
            },
        });
        Ok(())
    }
    #[cfg(feature = "gpui-fast")]
    pub fn draw_retained_bitmap(
        &mut self,
        bitmap: &RetainedBitmap,
        bounds: RectF,
        mirrored: bool,
    ) -> Result<(), Unsupported> {
        if bounds.width <= 0. || bounds.height <= 0. || bitmap.is_null() {
            return Ok(());
        }
        let [a, b, c, d, _, _] = self.transform().as_coeffs();
        if mirrored || b != 0. || c != 0. || a < 0. || d < 0. || self.global_alpha() != 1. {
            return Err(Unsupported("rotated, mirrored or per-image opacity bitmap"));
        }
        self.draws.push(Draw {
            clip: self.state.clip,
            alpha: 1.,
            ink: Default::default(),
            command: Command::RetainedBitmap {
                bounds: mapped(self.transform(), bounds),
                bitmap: bitmap.clone(),
            },
        });
        Ok(())
    }
    pub fn len(&self) -> usize {
        self.draws.len()
    }
    pub fn is_empty(&self) -> bool {
        self.draws.is_empty()
    }
    /// Local unrounded geometry recorded for a draw, before the integer window grid.
    pub fn bounds_of(&self, index: usize) -> Option<RectF> {
        self.draws.get(index).map(|d| match &d.command {
            Command::Path(path) => path.bounding_rect(),
            Command::AxisGradient { bounds, .. } => *bounds,
            #[cfg(feature = "gpui-fast")]
            Command::Bitmap { bounds, .. } | Command::RetainedBitmap { bounds, .. } => *bounds,
        })
    }
    #[cfg(feature = "gpui-fast")]
    pub fn paint(&self, origin: PointF, window: &mut gpui::Window) -> gpui::Result<()> {
        for d in &self.draws {
            let clip = RectF {
                x: d.clip.x + origin.x,
                y: d.clip.y + origin.y,
                ..d.clip
            };
            let offset = |b: RectF| RectF {
                x: b.x + origin.x,
                y: b.y + origin.y,
                ..b
            };
            window.with_content_mask(
                Some(gpui::ContentMask {
                    bounds: clip.into(),
                }),
                |w| -> gpui::Result<()> {
                    match &d.command {
                        Command::Path(p) => {
                            w.paint_path(p.gpui_fill(origin)?, d.ink.native(d.alpha));
                        }
                        Command::AxisGradient {
                            bounds,
                            angle,
                            stops,
                        } => {
                            let stop = |s: GradientStopF| {
                                gpui::linear_color_stop(s.color.native(d.alpha), s.offset as f32)
                            };
                            w.paint_quad(gpui::fill(
                                gpui::Bounds::<gpui::Pixels>::from(offset(*bounds)),
                                gpui::linear_gradient(*angle, stop(stops[0]), stop(stops[1])),
                            ));
                        }
                        Command::RetainedBitmap { bounds, bitmap } => {
                            bitmap.paint(offset(*bounds).into(), w)?
                        }
                        Command::Bitmap { bounds, image } => {
                            let b = offset(*bounds).into();
                            w.paint_image(b, b, Default::default(), image.clone(), 0, false)?;
                        }
                    }
                    Ok(())
                },
            )?;
        }
        Ok(())
    }
}
