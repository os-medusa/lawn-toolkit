// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Port of ui/painter. Device rounding is kept here, not delegated to layout.
use super::geometry::{PointF, Rect, RectF};
use kurbo::Affine;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Corners {
    #[default]
    Circular,
    Continuous,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct RoundedShape {
    pub radius: f64,
    pub inset: f64,
    pub corners: Corners,
}
#[derive(Clone, Copy)]
struct State {
    offset: PointF,
    opacity: f64,
    turn: Affine,
    clip: RectF,
}
pub struct PainterState {
    scale: f64,
    state: State,
    stack: Vec<State>,
}
pub(crate) fn intersect(a: RectF, b: RectF) -> RectF {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    RectF {
        x,
        y,
        width: (a.right().min(b.right()) - x).max(0.),
        height: (a.bottom().min(b.bottom()) - y).max(0.),
    }
}
pub(crate) fn mapped(a: Affine, r: RectF) -> RectF {
    let b = a.transform_rect_bbox(kurbo::Rect::new(r.x, r.y, r.right(), r.bottom()));
    RectF {
        x: b.x0,
        y: b.y0,
        width: b.width(),
        height: b.height(),
    }
}
pub(crate) fn axis_aligned(a: Affine) -> bool {
    let [a, b, c, d, _, _] = a.as_coeffs();
    (b.abs() < 1e-12 && c.abs() < 1e-12) || (a.abs() < 1e-12 && d.abs() < 1e-12)
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unsupported(pub &'static str);
impl std::fmt::Display for Unsupported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "not available through this GPUI Fast drawing path: {}",
            self.0
        )
    }
}
impl std::error::Error for Unsupported {}
impl PainterState {
    pub fn new(scale: f64, clip: RectF) -> Self {
        assert!(scale.is_finite() && scale > 0.);
        Self {
            scale,
            state: State {
                offset: Default::default(),
                opacity: 1.,
                turn: Affine::IDENTITY,
                clip,
            },
            stack: vec![],
        }
    }
    pub fn save(&mut self) {
        self.stack.push(self.state)
    }
    pub fn restore(&mut self) {
        if let Some(s) = self.stack.pop() {
            self.state = s
        }
    }
    pub fn translate(&mut self, offset: PointF) {
        self.state.offset += offset;
    }
    pub fn rotate(&mut self, degrees: f64, centre: PointF) {
        let p = self.offset() + centre;
        self.state.turn *= Affine::rotate_about(degrees.to_radians(), kurbo::Point::new(p.x, p.y));
    }
    pub fn scale(&self) -> f64 {
        self.scale
    }
    pub fn offset(&self) -> PointF {
        self.state.offset
    }
    pub fn opacity(&self) -> f64 {
        self.state.opacity
    }
    pub fn multiply_opacity(&mut self, opacity: f64) {
        self.state.opacity *= opacity;
    }
    pub fn transform(&self) -> Affine {
        self.state.turn * Affine::translate((self.offset().x, self.offset().y))
    }
    pub fn to_device(&self, logical: f64) -> i32 {
        (logical * self.scale - 0.5).ceil() as i32
    }
    pub fn border_width(&self, logical: f64) -> i32 {
        ((logical * self.scale).round() as i32).max(1)
    }
    pub fn device_rect(&self, r: RectF) -> Rect {
        let o = self.offset();
        let x = self.to_device(o.x + r.x);
        let y = self.to_device(o.y + r.y);
        Rect {
            x,
            y,
            width: self.to_device(o.x + r.right()) - x,
            height: self.to_device(o.y + r.bottom()) - y,
        }
    }
    pub fn snapped_rect(&self, r: RectF) -> Rect {
        let s = self.scale;
        let o = self.offset();
        const SLACK: f64 = 1e-4;
        Rect {
            x: ((o.x + r.x) * s - SLACK).ceil() as i32,
            y: ((o.y + r.y) * s - SLACK).ceil() as i32,
            width: ((r.width * s + SLACK).floor() as i32).max(1),
            height: ((r.height * s + SLACK).floor() as i32).max(1),
        }
    }
    pub fn logical_device_rect(&self, r: Rect) -> RectF {
        RectF {
            x: r.x as f64 / self.scale,
            y: r.y as f64 / self.scale,
            width: r.width as f64 / self.scale,
            height: r.height as f64 / self.scale,
        }
    }
    pub fn clip(&mut self, r: RectF) -> Result<(), Unsupported> {
        if !axis_aligned(self.state.turn) {
            return Err(Unsupported("rotated non-axis-aligned clips"));
        };
        let clip = mapped(
            self.state.turn,
            self.logical_device_rect(self.device_rect(r)),
        );
        self.state.clip = intersect(self.state.clip, clip);
        Ok(())
    }
    pub fn clip_bounds(&self) -> RectF {
        mapped(self.transform().inverse(), self.state.clip)
    }
    pub fn clip_rects(&self) -> Vec<RectF> {
        let b = self.clip_bounds();
        if b.width > 0. && b.height > 0. {
            vec![b]
        } else {
            vec![]
        }
    }
    pub fn shadow_reach(sigma: f64) -> f64 {
        3. * sigma
    }
}
#[cfg(feature = "gpui-fast")]
pub use native::Painter;
#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::{
        geometry::Color,
        path::{LineCap, LineJoin, Path},
        rounded_shape::RoundedShapeSpec,
        smooth_rectangle::draw_smooth_rounded_rectangle,
    };
    use gpui::{BoxShadow, ContentMask, Window, px};
    pub struct Painter<'a> {
        pub(crate) window: &'a mut Window,
        pub(crate) geom: PainterState,
    }
    impl std::ops::Deref for Painter<'_> {
        type Target = PainterState;
        fn deref(&self) -> &PainterState {
            &self.geom
        }
    }
    impl std::ops::DerefMut for Painter<'_> {
        fn deref_mut(&mut self) -> &mut PainterState {
            &mut self.geom
        }
    }
    impl<'w> Painter<'w> {
        /// Construct during the native paint phase. Coordinates start at the window origin.
        pub fn new(window: &'w mut Window) -> Self {
            let geom = PainterState::new(
                window.scale_factor().into(),
                window.content_mask().bounds.into(),
            );
            Self { window, geom }
        }
        pub(crate) fn masked<T>(&mut self, f: impl FnOnce(&mut Window) -> T) -> T {
            let bounds = self.state.clip.into();
            self.window
                .with_content_mask(Some(ContentMask { bounds }), f)
        }
        pub(crate) fn ink(&self, c: Color) -> gpui::Rgba {
            let mut color = gpui::Rgba::from(c);
            color.a *= self.opacity() as f32;
            color
        }
        fn absolute_path(&mut self, p: &Path, color: Color) -> gpui::Result<()> {
            if p.is_empty() || color.a == 0 {
                return Ok(());
            }
            // A circular rounded contour recognized by the original PathAccess
            // has a stock GPUI analytical quad representation. Keep elliptical
            // and non-canonical controls as real paths.
            if let Some(r) = super::super::path_private::rounded_rect(p, self.state.turn)
                && r.radii.iter().all(|xy| (xy[0] - xy[1]).abs() <= 1e-12)
            {
                let corner = |i: usize| gpui::px(r.radii[i][0] as f32);
                let radii = gpui::Corners {
                    top_left: corner(0),
                    top_right: corner(1),
                    bottom_right: corner(2),
                    bottom_left: corner(3),
                };
                let c = self.ink(color);
                self.masked(|w| {
                    w.paint_quad(
                        gpui::fill(gpui::Bounds::<gpui::Pixels>::from(r.rect), c)
                            .corner_radii(radii),
                    )
                });
                return Ok(());
            }
            let p = p.gpui_fill_transformed(self.state.turn)?;
            let c = self.ink(color);
            self.masked(|w| w.paint_path(p, c));
            Ok(())
        }
        pub fn fill_device_rect(&mut self, r: Rect, color: Color) -> gpui::Result<()> {
            if r.width <= 0 || r.height <= 0 {
                return Ok(());
            }
            let r = self.logical_device_rect(r);
            if self.state.turn == Affine::IDENTITY {
                let c = self.ink(color);
                self.masked(|w| w.paint_quad(gpui::fill(gpui::Bounds::<gpui::Pixels>::from(r), c)));
                Ok(())
            } else {
                let mut p = Path::new();
                p.add_rect(r);
                self.absolute_path(&p, color)
            }
        }
        pub fn fill_rect(&mut self, r: RectF, color: Color) -> gpui::Result<()> {
            self.fill_device_rect(self.device_rect(r), color)
        }
        pub fn draw_horizontal_line(
            &mut self,
            x: f64,
            y: f64,
            width: f64,
            color: Color,
            width_px: i32,
        ) -> gpui::Result<()> {
            let mut r = self.device_rect(RectF {
                x,
                y,
                width,
                height: 0.,
            });
            r.height = width_px;
            self.fill_device_rect(r, color)
        }
        pub fn draw_vertical_line(
            &mut self,
            x: f64,
            y: f64,
            height: f64,
            color: Color,
            width_px: i32,
        ) -> gpui::Result<()> {
            let mut r = self.device_rect(RectF {
                x,
                y,
                width: 0.,
                height,
            });
            r.width = width_px;
            self.fill_device_rect(r, color)
        }
        pub fn fill_ellipse(&mut self, r: RectF, color: Color) -> gpui::Result<()> {
            let mut p = Path::new();
            p.add_ellipse(self.logical_device_rect(self.device_rect(r)));
            self.absolute_path(&p, color)
        }
        pub fn fill_path(&mut self, p: &Path, color: Color) -> gpui::Result<()> {
            let o = self.offset();
            self.absolute_path(&p.translated(o.x, o.y), color)
        }
        pub fn stroke_path(
            &mut self,
            p: &Path,
            color: Color,
            width: f64,
            cap: LineCap,
            join: LineJoin,
        ) -> gpui::Result<()> {
            if width <= 0. {
                return Ok(());
            }
            self.fill_path(&p.stroked(width, cap, join, 4.), color)
        }
        pub fn draw_line(
            &mut self,
            from: PointF,
            to: PointF,
            color: Color,
            width_px: f64,
        ) -> gpui::Result<()> {
            let mut p = Path::new();
            p.move_to(from);
            p.line_to(to);
            self.stroke_path(
                &p,
                color,
                width_px / self.scale(),
                LineCap::Round,
                LineJoin::Round,
            )
        }
        pub fn draw_rounded_rect(
            &mut self,
            r: RectF,
            shape: RoundedShape,
            fill: Color,
            border_width: f64,
            border: Color,
        ) -> gpui::Result<()> {
            if r.width <= 0. || r.height <= 0. {
                return Ok(());
            }
            let i = shape.inset;
            let mut q = self.snapped_rect(r.adjusted(-i, -i, i, i));
            let i = (i * self.scale()).round() as i32;
            q.x += i;
            q.y += i;
            q.width -= 2 * i;
            q.height -= 2 * i;
            let spec = RoundedShapeSpec {
                quad: q,
                radius: shape.radius.max(0.) * self.scale(),
                inset: i.into(),
                continuous: matches!(shape.corners, Corners::Continuous),
                border_width: if border_width > 0. {
                    self.border_width(border_width).into()
                } else {
                    0.
                },
                fill,
                border,
            };
            let (f, b) = spec.contours(self.scale());
            self.absolute_path(&f, fill)?;
            self.absolute_path(&b, border)
        }
        pub fn fill_rounded_rect(
            &mut self,
            r: RectF,
            radius: f64,
            fill: Color,
            corners: Corners,
        ) -> gpui::Result<()> {
            self.draw_rounded_rect(
                r,
                RoundedShape {
                    radius,
                    inset: 0.,
                    corners,
                },
                fill,
                0.,
                Color::from_argb(0),
            )
        }
        pub fn stroke_rounded_rect(
            &mut self,
            r: RectF,
            radius: f64,
            color: Color,
            width_px: i32,
            corners: Corners,
        ) -> gpui::Result<()> {
            self.draw_rounded_rect(
                r,
                RoundedShape {
                    radius,
                    inset: 0.,
                    corners,
                },
                Color::from_argb(0),
                width_px as f64 / self.scale(),
                color,
            )
        }
        pub fn draw_smooth_rectangle(
            &mut self,
            r: RectF,
            radius: f64,
            fill: Color,
            width: f64,
            border: Color,
        ) -> gpui::Result<()> {
            if self.state.turn != Affine::IDENTITY {
                return Err(Unsupported("rotated native smooth quads").into());
            }
            let o = self.offset();
            let r = RectF {
                x: r.x + o.x,
                y: r.y + o.y,
                ..r
            };
            let alpha = self.opacity() as f32;
            self.masked(|w| {
                draw_smooth_rounded_rectangle(w, r, radius, fill, width, border, alpha)
            });
            Ok(())
        }
        pub fn draw_shadow(
            &mut self,
            r: RectF,
            radius: f64,
            sigma: f64,
            color: Color,
            offset: PointF,
        ) -> gpui::Result<()> {
            if self.state.turn != Affine::IDENTITY {
                return Err(Unsupported("rotated native shadow").into());
            }
            let r = RectF {
                x: r.x + offset.x,
                y: r.y + offset.y,
                ..r
            };
            let bounds = self.logical_device_rect(self.device_rect(r)).into();
            let shadow = BoxShadow::new(px(0.), px(0.), self.ink(color).into())
                .blur_radius(px(sigma as f32));
            self.masked(|w| w.paint_drop_shadows(bounds, px(radius as f32).into(), &[shadow]));
            Ok(())
        }
        /// GPUI supplies upload, texture caching and sampling. No synthetic image opacity or rotation.
        pub fn draw_image(
            &mut self,
            image: std::sync::Arc<gpui::RenderImage>,
            r: RectF,
        ) -> gpui::Result<()> {
            if self.opacity() != 1. || self.state.turn != Affine::IDENTITY {
                return Err(Unsupported("per-image Painter opacity or rotation").into());
            }
            let b = self.logical_device_rect(self.device_rect(r)).into();
            self.masked(|w| w.paint_image(b, b, Default::default(), image, 0, false))
        }
    }
}
