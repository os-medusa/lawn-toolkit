// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Row-vector affine transforms. Multiplication maps the left operand first.
use super::{
    geometry::{Point, PointF, Rect, RectF, fuzzy_is_null, round_to_int},
    region::Region,
};
use std::{
    cell::Cell,
    fmt,
    ops::{Mul, MulAssign},
};
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Type {
    Identity,
    Translate,
    Scale,
    Rotate,
    Shear,
}
use Type::*;
#[derive(Debug, Clone)]
pub struct AffineTransform {
    m11: f64,
    m12: f64,
    m21: f64,
    m22: f64,
    dx: f64,
    dy: f64,
    kind: Cell<Type>,
    dirty: Cell<Type>,
}
impl Default for AffineTransform {
    fn default() -> Self {
        Self {
            m11: 1.,
            m12: 0.,
            m21: 0.,
            m22: 1.,
            dx: 0.,
            dy: 0.,
            kind: Identity.into(),
            dirty: Identity.into(),
        }
    }
}
impl PartialEq for AffineTransform {
    fn eq(&self, b: &Self) -> bool {
        self.m11 == b.m11
            && self.m12 == b.m12
            && self.m21 == b.m21
            && self.m22 == b.m22
            && self.dx == b.dx
            && self.dy == b.dy
    }
}
impl AffineTransform {
    pub fn new(m11: f64, m12: f64, m21: f64, m22: f64, dx: f64, dy: f64) -> Self {
        Self {
            m11,
            m12,
            m21,
            m22,
            dx,
            dy,
            kind: Identity.into(),
            dirty: Shear.into(),
        }
    }
    pub fn from_translate(dx: f64, dy: f64) -> Self {
        Self {
            dx,
            dy,
            kind: (if dx == 0. && dy == 0. {
                Identity
            } else {
                Translate
            })
            .into(),
            ..Self::default()
        }
    }
    pub fn from_scale(sx: f64, sy: f64) -> Self {
        Self {
            m11: sx,
            m22: sy,
            kind: (if sx == 1. && sy == 1. {
                Identity
            } else {
                Scale
            })
            .into(),
            ..Self::default()
        }
    }
    pub fn from_rotation(degrees: f64) -> Self {
        let mut t = Self::default();
        t.rotate(degrees);
        t
    }
    pub fn m11(&self) -> f64 {
        self.m11
    }
    pub fn m12(&self) -> f64 {
        self.m12
    }
    pub fn m21(&self) -> f64 {
        self.m21
    }
    pub fn m22(&self) -> f64 {
        self.m22
    }
    pub fn dx(&self) -> f64 {
        self.dx
    }
    pub fn dy(&self) -> f64 {
        self.dy
    }
    pub fn kind(&self) -> Type {
        let dirty = self.dirty.get();
        if dirty == Identity || dirty < self.kind.get() {
            return self.kind.get();
        }
        let k = if dirty >= Rotate && (!fuzzy_is_null(self.m12) || !fuzzy_is_null(self.m21)) {
            if fuzzy_is_null(self.m11 * self.m21 + self.m12 * self.m22) {
                Rotate
            } else {
                Shear
            }
        } else if dirty >= Scale && (!fuzzy_is_null(self.m11 - 1.) || !fuzzy_is_null(self.m22 - 1.))
        {
            Scale
        } else if !fuzzy_is_null(self.dx) || !fuzzy_is_null(self.dy) {
            Translate
        } else {
            Identity
        };
        self.kind.set(k);
        self.dirty.set(Identity);
        k
    }
    pub fn is_identity(&self) -> bool {
        self.kind() == Identity
    }
    pub fn is_translating(&self) -> bool {
        self.kind() >= Translate
    }
    pub fn is_scaling(&self) -> bool {
        self.kind() >= Scale
    }
    pub fn is_rotating(&self) -> bool {
        self.kind() >= Rotate
    }
    pub fn determinant(&self) -> f64 {
        self.m11 * self.m22 - self.m12 * self.m21
    }
    pub fn inverted(&self) -> (Self, bool) {
        let mut r = Self::default();
        match self.kind() {
            Identity => (),
            Translate => {
                r.dx = -self.dx;
                r.dy = -self.dy
            }
            Scale => {
                if fuzzy_is_null(self.m11) || fuzzy_is_null(self.m22) {
                    return (r, false);
                }
                r.m11 = 1. / self.m11;
                r.m22 = 1. / self.m22;
                r.dx = -self.dx * r.m11;
                r.dy = -self.dy * r.m22
            }
            Rotate | Shear => {
                let d = self.determinant();
                if fuzzy_is_null(d) {
                    return (r, false);
                }
                let s = 1. / d;
                r = Self::new(
                    self.m22 * s,
                    -self.m12 * s,
                    -self.m21 * s,
                    self.m11 * s,
                    (self.m21 * self.dy - self.m22 * self.dx) * s,
                    (self.m12 * self.dx - self.m11 * self.dy) * s,
                )
            }
        }
        r.kind.set(self.kind.get());
        r.dirty.set(self.dirty.get());
        (r, true)
    }
    fn mark_dirty(&self, t: Type) {
        self.dirty.set(self.dirty.get().max(t))
    }
    pub fn translate(&mut self, x: f64, y: f64) -> &mut Self {
        if x == 0. && y == 0. {
            return self;
        }
        match self.kind() {
            Identity => {
                self.dx = x;
                self.dy = y
            }
            Translate => {
                self.dx += x;
                self.dy += y
            }
            Scale => {
                self.dx += x * self.m11;
                self.dy += y * self.m22
            }
            Rotate | Shear => {
                self.dx += x * self.m11 + y * self.m21;
                self.dy += y * self.m22 + x * self.m12
            }
        }
        self.mark_dirty(Translate);
        self
    }
    pub fn scale(&mut self, x: f64, y: f64) -> &mut Self {
        if x == 1. && y == 1. {
            return self;
        }
        match self.kind() {
            Identity | Translate => {
                self.m11 = x;
                self.m22 = y
            }
            k => {
                if k >= Rotate {
                    self.m12 *= x;
                    self.m21 *= y
                }
                self.m11 *= x;
                self.m22 *= y
            }
        }
        self.mark_dirty(Scale);
        self
    }
    pub fn rotate(&mut self, degrees: f64) -> &mut Self {
        if degrees == 0. {
            return self;
        }
        let (s, c) = match degrees {
            90. | -270. => (1., 0.),
            270. | -90. => (-1., 0.),
            180. => (0., -1.),
            _ => {
                let r = degrees * (std::f64::consts::PI / 180.);
                (r.sin(), r.cos())
            }
        };
        (self.m11, self.m12, self.m21, self.m22) = match self.kind() {
            Identity | Translate => (c, s, -s, c),
            Scale => (c * self.m11, s * self.m22, -s * self.m11, c * self.m22),
            Rotate | Shear => (
                c * self.m11 + s * self.m21,
                c * self.m12 + s * self.m22,
                -s * self.m11 + c * self.m21,
                -s * self.m12 + c * self.m22,
            ),
        };
        self.mark_dirty(Rotate);
        self
    }
    fn product(&self, b: &Self, in_place: bool) -> Self {
        let bk = b.kind();
        if bk == Identity {
            return self.clone();
        }
        let ak = self.kind();
        if ak == Identity {
            return b.clone();
        }
        let k = bk.max(ak);
        let mut r = if in_place {
            self.clone()
        } else {
            Self::default()
        };
        match k {
            Identity => (),
            Translate => {
                r.dx = self.dx + b.dx;
                r.dy = self.dy + b.dy
            }
            Scale => {
                r.m11 = self.m11 * b.m11;
                r.m22 = self.m22 * b.m22;
                r.dx = self.dx * b.m11 + b.dx;
                r.dy = self.dy * b.m22 + b.dy
            }
            Rotate | Shear => {
                r = Self::new(
                    self.m11 * b.m11 + self.m12 * b.m21,
                    self.m11 * b.m12 + self.m12 * b.m22,
                    self.m21 * b.m11 + self.m22 * b.m21,
                    self.m21 * b.m12 + self.m22 * b.m22,
                    self.dx * b.m11 + self.dy * b.m21 + b.dx,
                    self.dx * b.m12 + self.dy * b.m22 + b.dy,
                )
            }
        }
        r.kind.set(k);
        r.dirty.set(k);
        r
    }
    pub fn map(&self, p: PointF) -> PointF {
        let (x, y) = (p.x, p.y);
        match self.kind() {
            Identity => p,
            Translate => PointF::new(x + self.dx, y + self.dy),
            Scale => PointF::new(self.m11 * x + self.dx, self.m22 * y + self.dy),
            Rotate | Shear => PointF::new(
                self.m11 * x + self.m21 * y + self.dx,
                self.m12 * x + self.m22 * y + self.dy,
            ),
        }
    }
    pub fn map_point(&self, p: Point) -> Point {
        self.map(p.into()).to_point()
    }
    pub fn map_rect_f(&self, r: RectF) -> RectF {
        match self.kind() {
            Identity | Translate => r.translated(self.dx, self.dy),
            Scale => {
                let (mut x, mut y) = (self.m11 * r.x() + self.dx, self.m22 * r.y() + self.dy);
                let (mut w, mut h) = (self.m11 * r.width(), self.m22 * r.height());
                if w < 0. {
                    w = -w;
                    x -= w
                }
                if h < 0. {
                    h = -h;
                    y -= h
                }
                RectF::new(x, y, w, h)
            }
            Rotate | Shear => {
                let p = self.map(r.origin());
                let (mut l, mut t, mut rr, mut bb) = (p.x, p.y, p.x, p.y);
                for c in [r.top_right(), r.bottom_right(), r.bottom_left()] {
                    let p = self.map(c);
                    l = l.min(p.x);
                    t = t.min(p.y);
                    rr = rr.max(p.x);
                    bb = bb.max(p.y)
                }
                RectF::from_edges(l, t, rr, bb)
            }
        }
    }
    pub fn map_rect(&self, r: Rect) -> Rect {
        match self.kind() {
            Identity | Translate => r.translated(round_to_int(self.dx), round_to_int(self.dy)),
            Scale => {
                let (mut x, mut y) = (
                    round_to_int(self.m11 * f64::from(r.x()) + self.dx),
                    round_to_int(self.m22 * f64::from(r.y()) + self.dy),
                );
                let (mut w, mut h) = (
                    round_to_int(self.m11 * f64::from(r.width())),
                    round_to_int(self.m22 * f64::from(r.height())),
                );
                if w < 0 {
                    w = w.saturating_neg();
                    x = x.saturating_sub(w)
                }
                if h < 0 {
                    h = h.saturating_neg();
                    y = y.saturating_sub(h)
                }
                Rect::new(x, y, w, h)
            }
            Rotate | Shear => self.map_rect_f(r.into()).to_nearest_rect(),
        }
    }
    pub fn map_to_enclosing_region(&self, r: &Region) -> Region {
        if self.kind() == Identity {
            return r.clone();
        }
        Region::from_rects(
            &r.into_iter()
                .map(|v| self.map_rect_f((*v).into()).to_enclosing_rect())
                .collect::<Vec<_>>(),
        )
    }
}
impl Mul for AffineTransform {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        self.product(&b, false)
    }
}
impl MulAssign for AffineTransform {
    fn mul_assign(&mut self, b: Self) {
        *self = self.product(&b, true)
    }
}
impl fmt::Display for AffineTransform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{} {} {} {} {} {}]",
            self.m11, self.m12, self.m21, self.m22, self.dx, self.dy
        )
    }
}
