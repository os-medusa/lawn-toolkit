// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
// Port of src/ui/geometry.h and geometry.cpp.
use std::ops::{Add, AddAssign, Div, Mul, Sub, SubAssign};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointF {
    pub x: f64,
    pub y: f64,
}
impl PointF {
    pub fn is_null(self) -> bool {
        self.x == 0.0 && self.y == 0.0
    }
}
impl Add for PointF {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
        }
    }
}
impl Sub for PointF {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
        }
    }
}
impl Mul<f64> for PointF {
    type Output = Self;
    fn mul(self, factor: f64) -> Self {
        Self {
            x: self.x * factor,
            y: self.y * factor,
        }
    }
}
impl Div<f64> for PointF {
    type Output = Self;
    fn div(self, divisor: f64) -> Self {
        Self {
            x: self.x / divisor,
            y: self.y / divisor,
        }
    }
}
impl AddAssign for PointF {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}
impl SubAssign for PointF {
    fn sub_assign(&mut self, other: Self) {
        *self = *self - other;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SizeF {
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Margins {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}
impl Margins {
    pub const fn all(margin: f64) -> Self {
        Self {
            left: margin,
            top: margin,
            right: margin,
            bottom: margin,
        }
    }
    pub fn horizontal(self) -> f64 {
        self.left + self.right
    }
    pub fn vertical(self) -> f64 {
        self.top + self.bottom
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RectF {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}
impl RectF {
    pub fn right(self) -> f64 {
        self.x + self.width
    }
    pub fn bottom(self) -> f64 {
        self.y + self.height
    }
    pub fn top_left(self) -> PointF {
        PointF {
            x: self.x,
            y: self.y,
        }
    }
    pub fn size(self) -> SizeF {
        SizeF {
            width: self.width,
            height: self.height,
        }
    }
    pub fn contains(self, point: PointF) -> bool {
        point.x >= self.x && point.x < self.right() && point.y >= self.y && point.y < self.bottom()
    }
    pub fn adjusted(self, left: f64, top: f64, right: f64, bottom: f64) -> Self {
        Self {
            x: self.x + left,
            y: self.y + top,
            width: self.width - left + right,
            height: self.height - top + bottom,
        }
    }
    pub fn shrunk(self, margins: Margins) -> Self {
        self.adjusted(margins.left, margins.top, -margins.right, -margins.bottom)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub translation: PointF,
    pub scale: f64,
}
impl Default for Transform {
    fn default() -> Self {
        Self {
            translation: PointF::default(),
            scale: 1.0,
        }
    }
}
impl Transform {
    pub fn is_identity(self) -> bool {
        self.translation.is_null() && self.scale == 1.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}
impl Default for Color {
    fn default() -> Self {
        Self::rgb(0)
    }
}
impl Color {
    pub const fn rgb(value: u32) -> Self {
        Self {
            r: (value >> 16) as u8,
            g: (value >> 8) as u8,
            b: value as u8,
            a: 255,
        }
    }
    pub const fn from_argb(value: u32) -> Self {
        Self {
            r: (value >> 16) as u8,
            g: (value >> 8) as u8,
            b: value as u8,
            a: (value >> 24) as u8,
        }
    }
    pub const fn with_alpha(self, alpha: f64) -> Self {
        Self {
            a: (alpha * 255.0 + 0.5) as u8,
            ..self
        }
    }
    pub const fn argb(self) -> u32 {
        (self.a as u32) << 24 | (self.r as u32) << 16 | (self.g as u32) << 8 | self.b as u32
    }

    pub fn darker(self, factor: f64) -> Self {
        if factor <= 0.0 {
            return self;
        }
        if factor < 1.0 {
            return self.lighter(1.0 / factor);
        }
        let mut hsv = to_hsv(self);
        hsv.v /= factor;
        from_hsv(hsv, self.a)
    }
    pub fn lighter(self, factor: f64) -> Self {
        if factor <= 0.0 {
            return self;
        }
        if factor < 1.0 {
            return self.darker(1.0 / factor);
        }
        let mut hsv = to_hsv(self);
        hsv.v *= factor;
        if hsv.v > 1.0 {
            hsv.s = (hsv.s - (hsv.v - 1.0)).max(0.0);
            hsv.v = 1.0;
        }
        from_hsv(hsv, self.a)
    }
}
#[derive(Default)]
struct Hsv {
    h: f64,
    s: f64,
    v: f64,
}
fn to_hsv(color: Color) -> Hsv {
    let r = f64::from(color.r) / 255.0;
    let g = f64::from(color.g) / 255.0;
    let b = f64::from(color.b) / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let mut hsv = Hsv {
        v: max,
        s: if max > 0.0 { delta / max } else { 0.0 },
        ..Default::default()
    };
    if delta > 0.0 {
        hsv.h = if max == r {
            ((g - b) / delta) % 6.0
        } else if max == g {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        };
        hsv.h *= 60.0;
        if hsv.h < 0.0 {
            hsv.h += 360.0;
        }
    }
    hsv
}
fn from_hsv(hsv: Hsv, alpha: u8) -> Color {
    let c = hsv.v * hsv.s;
    let x = c * (1.0 - ((hsv.h / 60.0) % 2.0 - 1.0).abs());
    let m = hsv.v - c;
    let (r, g, b) = match (hsv.h / 60.0) as i32 % 6 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let channel = |value: f64| ((value + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Color {
        r: channel(r),
        g: channel(g),
        b: channel(b),
        a: alpha,
    }
}

#[cfg(feature = "gpui-fast")]
impl From<Color> for gpui::Rgba {
    fn from(color: Color) -> Self {
        gpui::rgba((color.argb() << 8) | u32::from(color.a))
    }
}
