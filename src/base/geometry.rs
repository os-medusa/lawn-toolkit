// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Whole/fractional pixel geometry; rectangle edges are half-open.
use std::{fmt, ops::*};
pub fn round_to_int(v: f64) -> i32 {
    (v + 0.5f64.copysign(v)) as i32
}
pub fn floor_to_int(v: f64) -> i32 {
    round_to_int(v.floor())
}
pub fn ceil_to_int(v: f64) -> i32 {
    round_to_int(v.ceil())
}
pub fn fuzzy_compare(a: f64, b: f64) -> bool {
    (a - b).abs() * 1e12 <= a.abs().min(b.abs())
}
pub fn fuzzy_is_null(v: f64) -> bool {
    v.abs() <= 1e-12
}
pub fn fuzzy_compare_coordinate(a: f64, b: f64) -> bool {
    if a == 0. || b == 0. {
        fuzzy_is_null(a - b)
    } else {
        fuzzy_compare(a, b)
    }
}

macro_rules! pair {
    ($name:ident,$n:ty,$a:ident,$b:ident,$fmt:literal) => {
        #[derive(Default, Clone, Copy, Debug, PartialEq)]
        pub struct $name {
            pub $a: $n,
            pub $b: $n,
        }
        impl $name {
            pub const fn new($a: $n, $b: $n) -> Self {
                Self { $a, $b }
            }
            pub fn transposed(self) -> Self {
                Self::new(self.$b, self.$a)
            }
        }
        impl Add for $name {
            type Output = Self;
            fn add(self, b: Self) -> Self {
                Self::new(self.$a + b.$a, self.$b + b.$b)
            }
        }
        impl Sub for $name {
            type Output = Self;
            fn sub(self, b: Self) -> Self {
                Self::new(self.$a - b.$a, self.$b - b.$b)
            }
        }
        impl AddAssign for $name {
            fn add_assign(&mut self, b: Self) {
                *self = *self + b
            }
        }
        impl SubAssign for $name {
            fn sub_assign(&mut self, b: Self) {
                *self = *self - b
            }
        }
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, $fmt, self.$a, self.$b)
            }
        }
    };
}
pair!(Point, i32, x, y, "{},{}");
pair!(PointF, f64, x, y, "{},{}");
pair!(Size, i32, width, height, "{}x{}");
pair!(SizeF, f64, width, height, "{}x{}");
macro_rules! point {
    ($t:ty,$n:ty) => {
        impl $t {
            pub fn is_origin(self) -> bool {
                self.x == 0 as $n && self.y == 0 as $n
            }
            pub fn manhattan_length(self) -> $n {
                self.x.abs() + self.y.abs()
            }
        }
        impl Neg for $t {
            type Output = Self;
            fn neg(self) -> Self {
                Self::new(-self.x, -self.y)
            }
        }
    };
}
point!(Point, i32);
point!(PointF, f64);
impl PointF {
    pub fn length(self) -> f64 {
        self.x.hypot(self.y)
    }
}
macro_rules! size {
    ($t:ty,$n:ty) => {
        impl $t {
            pub fn is_empty(self) -> bool {
                !(self.width > 0 as $n && self.height > 0 as $n)
            }
            pub fn expanded_to(self, b: Self) -> Self {
                Self::new(self.width.max(b.width), self.height.max(b.height))
            }
            pub fn bounded_to(self, b: Self) -> Self {
                Self::new(self.width.min(b.width), self.height.min(b.height))
            }
        }
    };
}
size!(Size, i32);
size!(SizeF, f64);
impl Size {
    pub fn area(self) -> i64 {
        i64::from(self.width) * i64::from(self.height)
    }
}
macro_rules! frac_pair {
    ($t:ident,$i:ident,$a:ident,$b:ident,$to:ident,$floor:ident,$ceil:ident) => {
        impl $t {
            pub fn $to(self) -> $i {
                $i::new(round_to_int(self.$a), round_to_int(self.$b))
            }
            pub fn $floor(self) -> $i {
                $i::new(floor_to_int(self.$a), floor_to_int(self.$b))
            }
            pub fn $ceil(self) -> $i {
                $i::new(ceil_to_int(self.$a), ceil_to_int(self.$b))
            }
            pub fn scaled(self, s: f64) -> Self {
                self.scaled_xy(s, s)
            }
            pub fn scaled_xy(self, x: f64, y: f64) -> Self {
                Self::new(self.$a * x, self.$b * y)
            }
            pub fn fuzzy_compare(self, b: Self) -> bool {
                fuzzy_compare_coordinate(self.$a, b.$a) && fuzzy_compare_coordinate(self.$b, b.$b)
            }
        }
        impl From<$i> for $t {
            fn from(p: $i) -> Self {
                Self::new(p.$a.into(), p.$b.into())
            }
        }
        impl Mul<f64> for $t {
            type Output = Self;
            fn mul(self, s: f64) -> Self {
                self.scaled(s)
            }
        }
        impl Mul<$t> for f64 {
            type Output = $t;
            fn mul(self, p: $t) -> $t {
                p * self
            }
        }
        impl Div<f64> for $t {
            type Output = Self;
            fn div(self, s: f64) -> Self {
                Self::new(self.$a / s, self.$b / s)
            }
        }
    };
}
frac_pair!(
    PointF,
    Point,
    x,
    y,
    to_point,
    to_floored_point,
    to_ceiled_point
);
frac_pair!(
    SizeF,
    Size,
    width,
    height,
    to_size,
    to_floored_size,
    to_ceiled_size
);
impl MulAssign<f64> for PointF {
    fn mul_assign(&mut self, s: f64) {
        *self = *self * s
    }
}
impl DivAssign<f64> for PointF {
    fn div_assign(&mut self, s: f64) {
        *self = *self / s
    }
}
macro_rules! insets {
    ($t:ident,$n:ty) => {
        #[derive(Default, Clone, Copy, Debug, PartialEq)]
        pub struct $t {
            pub left: $n,
            pub top: $n,
            pub right: $n,
            pub bottom: $n,
        }
        impl $t {
            pub const fn new(left: $n, top: $n, right: $n, bottom: $n) -> Self {
                Self {
                    left,
                    top,
                    right,
                    bottom,
                }
            }
            pub const fn uniform(v: $n) -> Self {
                Self::new(v, v, v, v)
            }
            pub fn is_empty(self) -> bool {
                self == Self::default()
            }
            pub fn horizontal(self) -> $n {
                self.left + self.right
            }
            pub fn vertical(self) -> $n {
                self.top + self.bottom
            }
        }
        impl fmt::Display for $t {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(
                    f,
                    "l={} t={} r={} b={}",
                    self.left, self.top, self.right, self.bottom
                )
            }
        }
    };
}
insets!(Insets, i32);
insets!(InsetsF, f64);
impl Add for Insets {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self::new(
            self.left + b.left,
            self.top + b.top,
            self.right + b.right,
            self.bottom + b.bottom,
        )
    }
}
impl Sub for Insets {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        Self::new(
            self.left - b.left,
            self.top - b.top,
            self.right - b.right,
            self.bottom - b.bottom,
        )
    }
}
impl Neg for Insets {
    type Output = Self;
    fn neg(self) -> Self {
        Self::default() - self
    }
}
impl InsetsF {
    pub fn scaled(self, s: f64) -> Self {
        Self::new(self.left * s, self.top * s, self.right * s, self.bottom * s)
    }
}
impl From<Insets> for InsetsF {
    fn from(i: Insets) -> Self {
        Self::new(i.left.into(), i.top.into(), i.right.into(), i.bottom.into())
    }
}
macro_rules! rectangle {
    ($t:ident,$n:ty,$p:ident,$s:ident,$i:ident,$extent:expr,$sub:expr,$add:expr) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq)]
        pub struct $t {
            x: $n,
            y: $n,
            width: $n,
            height: $n,
        }
        impl $t {
            pub fn new(x: $n, y: $n, width: $n, height: $n) -> Self {
                Self {
                    x,
                    y,
                    width: ($extent)(width, x),
                    height: ($extent)(height, y),
                }
            }
            pub fn from_origin_size(origin: $p, size: $s) -> Self {
                Self::new(origin.x, origin.y, size.width, size.height)
            }
            pub fn from_edges(l: $n, t: $n, r: $n, b: $n) -> Self {
                Self::new(l, t, ($sub)(r, l), ($sub)(b, t))
            }
            pub fn bounding_rect(a: $p, b: $p) -> Self {
                Self::from_edges(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y))
            }
            pub const fn x(self) -> $n {
                self.x
            }
            pub const fn y(self) -> $n {
                self.y
            }
            pub const fn width(self) -> $n {
                self.width
            }
            pub const fn height(self) -> $n {
                self.height
            }
            pub const fn left(self) -> $n {
                self.x
            }
            pub const fn top(self) -> $n {
                self.y
            }
            pub fn right(self) -> $n {
                self.x + self.width
            }
            pub fn bottom(self) -> $n {
                self.y + self.height
            }
            pub fn origin(self) -> $p {
                $p::new(self.x, self.y)
            }
            pub fn top_left(self) -> $p {
                self.origin()
            }
            pub fn top_right(self) -> $p {
                $p::new(self.right(), self.y)
            }
            pub fn bottom_left(self) -> $p {
                $p::new(self.x, self.bottom())
            }
            pub fn bottom_right(self) -> $p {
                $p::new(self.right(), self.bottom())
            }
            pub fn center(self) -> $p {
                $p::new(
                    self.x + self.width / (2 as $n),
                    self.y + self.height / (2 as $n),
                )
            }
            pub fn size(self) -> $s {
                $s::new(self.width, self.height)
            }
            pub fn set_x(&mut self, x: $n) {
                self.move_to(x, self.y)
            }
            pub fn set_y(&mut self, y: $n) {
                self.move_to(self.x, y)
            }
            pub fn set_width(&mut self, w: $n) {
                self.width = ($extent)(w, self.x)
            }
            pub fn set_height(&mut self, h: $n) {
                self.height = ($extent)(h, self.y)
            }
            pub fn set_size(&mut self, w: $n, h: $n) {
                self.set_width(w);
                self.set_height(h)
            }
            pub fn set_rect(&mut self, x: $n, y: $n, w: $n, h: $n) {
                *self = Self::new(x, y, w, h)
            }
            pub fn set_left(&mut self, l: $n) {
                *self = Self::from_edges(l, self.y, self.right(), self.bottom())
            }
            pub fn set_top(&mut self, t: $n) {
                *self = Self::from_edges(self.x, t, self.right(), self.bottom())
            }
            pub fn set_right(&mut self, r: $n) {
                self.set_width(($sub)(r, self.x))
            }
            pub fn set_bottom(&mut self, b: $n) {
                self.set_height(($sub)(b, self.y))
            }
            pub fn move_to(&mut self, x: $n, y: $n) {
                *self = Self::new(x, y, self.width, self.height)
            }
            pub fn move_top_left(&mut self, p: $p) {
                self.move_to(p.x, p.y)
            }
            pub fn move_left(&mut self, l: $n) {
                self.move_to(l, self.y)
            }
            pub fn move_top(&mut self, t: $n) {
                self.move_to(self.x, t)
            }
            pub fn move_right(&mut self, r: $n) {
                self.move_left(($sub)(r, self.width))
            }
            pub fn move_bottom(&mut self, b: $n) {
                self.move_top(($sub)(b, self.height))
            }
            pub fn move_center(&mut self, p: $p) {
                self.move_to(
                    ($sub)(p.x, self.width / (2 as $n)),
                    ($sub)(p.y, self.height / (2 as $n)),
                )
            }
            pub fn translate(&mut self, dx: $n, dy: $n) {
                self.move_to(($add)(self.x, dx), ($add)(self.y, dy))
            }
            pub fn translated(mut self, dx: $n, dy: $n) -> Self {
                self.translate(dx, dy);
                self
            }
            pub fn transposed(self) -> Self {
                Self::new(self.x, self.y, self.height, self.width)
            }
            pub fn adjusted(self, l: $n, t: $n, r: $n, b: $n) -> Self {
                Self::from_edges(
                    ($add)(self.x, l),
                    ($add)(self.y, t),
                    ($add)(self.right(), r),
                    ($add)(self.bottom(), b),
                )
            }
            pub fn margins_added(self, i: $i) -> Self {
                Self::from_edges(
                    ($sub)(self.x, i.left),
                    ($sub)(self.y, i.top),
                    ($add)(self.right(), i.right),
                    ($add)(self.bottom(), i.bottom),
                )
            }
            pub fn margins_removed(self, i: $i) -> Self {
                Self::from_edges(
                    ($add)(self.x, i.left),
                    ($add)(self.y, i.top),
                    ($sub)(self.right(), i.right),
                    ($sub)(self.bottom(), i.bottom),
                )
            }
            pub fn is_empty(self) -> bool {
                self.width == 0 as $n || self.height == 0 as $n
            }
            pub fn contains(self, p: $p) -> bool {
                p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
            }
            pub fn contains_rect(self, r: Self) -> bool {
                r.x >= self.x
                    && r.y >= self.y
                    && r.right() <= self.right()
                    && r.bottom() <= self.bottom()
            }
            pub fn intersects(self, r: Self) -> bool {
                !self.is_empty()
                    && !r.is_empty()
                    && r.x < self.right()
                    && r.right() > self.x
                    && r.y < self.bottom()
                    && r.bottom() > self.y
            }
            pub fn intersected(self, r: Self) -> Self {
                if !self.intersects(r) {
                    return Self::default();
                }
                Self::from_edges(
                    self.x.max(r.x),
                    self.y.max(r.y),
                    self.right().min(r.right()),
                    self.bottom().min(r.bottom()),
                )
            }
            pub fn united(self, r: Self) -> Self {
                if r.is_empty() {
                    self
                } else if self.is_empty() {
                    r
                } else {
                    Self::from_edges(
                        self.x.min(r.x),
                        self.y.min(r.y),
                        self.right().max(r.right()),
                        self.bottom().max(r.bottom()),
                    )
                }
            }
        }
        impl From<$s> for $t {
            fn from(size: $s) -> Self {
                Self::from_origin_size($p::default(), size)
            }
        }
        impl BitOr for $t {
            type Output = Self;
            fn bitor(self, r: Self) -> Self {
                self.united(r)
            }
        }
        impl BitAnd for $t {
            type Output = Self;
            fn bitand(self, r: Self) -> Self {
                self.intersected(r)
            }
        }
        impl BitOrAssign for $t {
            fn bitor_assign(&mut self, r: Self) {
                *self = *self | r
            }
        }
        impl BitAndAssign for $t {
            fn bitand_assign(&mut self, r: Self) {
                *self = *self & r
            }
        }
        impl fmt::Display for $t {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{},{} {}x{}", self.x, self.y, self.width, self.height)
            }
        }
    };
}
rectangle!(
    Rect,
    i32,
    Point,
    Size,
    Insets,
    |w: i32, x| w.clamp(0, i32::MAX.saturating_sub(x)),
    i32::saturating_sub,
    i32::saturating_add
);
rectangle!(
    RectF,
    f64,
    PointF,
    SizeF,
    InsetsF,
    |w: f64, _| if w > 0. { w } else { 0. },
    f64::sub,
    f64::add
);
impl Rect {
    pub fn area(self) -> i64 {
        self.size().area()
    }
    pub fn center_f(self) -> PointF {
        RectF::from(self).center()
    }
}
impl From<Rect> for RectF {
    fn from(r: Rect) -> Self {
        Self::new(r.x.into(), r.y.into(), r.width.into(), r.height.into())
    }
}
impl RectF {
    pub fn scaled(self, s: f64) -> Self {
        self.scaled_xy(s, s)
    }
    pub fn scaled_xy(self, sx: f64, sy: f64) -> Self {
        Self::new(self.x * sx, self.y * sy, self.width * sx, self.height * sy)
    }
    pub fn to_enclosing_rect(self) -> Rect {
        Rect::from_edges(
            floor_to_int(self.x),
            floor_to_int(self.y),
            ceil_to_int(self.right()),
            ceil_to_int(self.bottom()),
        )
    }
    pub fn to_enclosed_rect(self) -> Rect {
        Rect::from_edges(
            ceil_to_int(self.x),
            ceil_to_int(self.y),
            floor_to_int(self.right()),
            floor_to_int(self.bottom()),
        )
    }
    pub fn to_rounded_rect(self) -> Rect {
        Rect::from_edges(
            round_to_int(self.x),
            round_to_int(self.y),
            round_to_int(self.right()),
            round_to_int(self.bottom()),
        )
    }
    pub fn to_nearest_rect(self) -> Rect {
        let (x, y) = (round_to_int(self.x), round_to_int(self.y));
        Rect::new(
            x,
            y,
            round_to_int(self.width + (self.x - f64::from(x)) / 2.),
            round_to_int(self.height + (self.y - f64::from(y)) / 2.),
        )
    }
    pub fn fuzzy_compare(self, b: Self) -> bool {
        self.origin().fuzzy_compare(b.origin()) && self.size().fuzzy_compare(b.size())
    }
    pub fn fuzzy_compare_corners(self, b: Self) -> bool {
        self.origin().fuzzy_compare(b.origin())
            && self.bottom_right().fuzzy_compare(b.bottom_right())
    }
}
pub fn scale_to_enclosing_rect(r: Rect, s: f64) -> Rect {
    RectF::from(r).scaled(s).to_enclosing_rect()
}
pub fn scale_to_enclosed_rect(r: Rect, s: f64) -> Rect {
    RectF::from(r).scaled(s).to_enclosed_rect()
}
pub fn scale_to_rounded_rect(r: Rect, s: f64) -> Rect {
    RectF::from(r).scaled(s).to_rounded_rect()
}
