// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

//! Canonical, sorted y-x bands of half-open pixel rectangles.
use super::geometry::{Point, Rect};
use std::{fmt, ops::*};
#[derive(Clone, Default, Debug)]
pub struct Region {
    rects: Vec<Rect>,
    bounds: Rect,
}
impl PartialEq for Region {
    fn eq(&self, b: &Self) -> bool {
        self.rects == b.rects
    }
}
impl From<Rect> for Region {
    fn from(r: Rect) -> Self {
        if r.is_empty() {
            Self::default()
        } else {
            Self {
                rects: vec![r],
                bounds: r,
            }
        }
    }
}
impl<'a> IntoIterator for &'a Region {
    type Item = &'a Rect;
    type IntoIter = std::slice::Iter<'a, Rect>;
    fn into_iter(self) -> Self::IntoIter {
        self.rects.iter()
    }
}
#[derive(Clone, Copy)]
enum Op {
    Union,
    Intersect,
    Subtract,
    Xor,
}
impl Region {
    pub fn from_rects(rs: &[Rect]) -> Self {
        match rs {
            [] => Self::default(),
            [r] => Self::from(*r),
            _ => {
                let (a, b) = rs.split_at(rs.len() / 2);
                Self::from_rects(a).united(&Self::from_rects(b))
            }
        }
    }
    pub fn is_empty(&self) -> bool {
        self.rects.is_empty()
    }
    pub fn bounding_rect(&self) -> Rect {
        self.bounds
    }
    pub fn rect_count(&self) -> usize {
        self.rects.len()
    }
    pub fn rects(&self) -> &[Rect] {
        &self.rects
    }
    pub fn contains(&self, p: Point) -> bool {
        self.bounds.contains(p)
            && self
                .rects
                .iter()
                .take_while(|r| r.y() <= p.y)
                .any(|r| r.contains(p))
    }
    pub fn contains_rect(&self, r: Rect) -> bool {
        !r.is_empty()
            && self.bounds.contains_rect(r)
            && (self.rect_count() == 1 || Self::from(r).subtracted(self).is_empty())
    }
    pub fn intersects_rect(&self, r: Rect) -> bool {
        self.bounds.intersects(r)
            && self
                .rects
                .iter()
                .take_while(|s| s.y() < r.bottom())
                .any(|s| s.intersects(r))
    }
    pub fn intersects(&self, b: &Self) -> bool {
        if !self.bounds.intersects(b.bounds) {
            false
        } else if self.rect_count() == 1 {
            b.intersects_rect(self.bounds)
        } else if b.rect_count() == 1 {
            self.intersects_rect(b.bounds)
        } else {
            !self.intersected(b).is_empty()
        }
    }
    pub fn united(&self, b: &Self) -> Self {
        self.combine(b, Op::Union)
    }
    pub fn intersected(&self, b: &Self) -> Self {
        self.combine(b, Op::Intersect)
    }
    pub fn subtracted(&self, b: &Self) -> Self {
        self.combine(b, Op::Subtract)
    }
    pub fn xored(&self, b: &Self) -> Self {
        self.combine(b, Op::Xor)
    }
    fn combine(&self, b: &Self, op: Op) -> Self {
        let a = self;
        let covers = |a: &Self, b: &Self| a.rect_count() == 1 && a.bounds.contains_rect(b.bounds);
        match op {
            Op::Union if b.is_empty() || covers(a, b) => return a.clone(),
            Op::Union if a.is_empty() || covers(b, a) => return b.clone(),
            Op::Intersect if !a.bounds.intersects(b.bounds) => return Self::default(),
            Op::Intersect if a.rect_count() == 1 && b.rect_count() == 1 => {
                return Self::from(a.bounds.intersected(b.bounds));
            }
            Op::Intersect if covers(a, b) => return b.clone(),
            Op::Intersect if covers(b, a) => return a.clone(),
            Op::Subtract if !a.bounds.intersects(b.bounds) => return a.clone(),
            Op::Subtract if covers(b, a) => return Self::default(),
            Op::Xor if a.is_empty() => return b.clone(),
            Op::Xor if b.is_empty() => return a.clone(),
            _ => (),
        }
        let mut rs = Vec::with_capacity(a.rect_count() + b.rect_count());
        let mut prev = 0;
        let mut spans = Vec::new();
        let (mut aa, mut bb) = (a.rects(), b.rects());
        let mut y = top(aa).min(top(bb));
        while !aa.is_empty() || !bb.is_empty() {
            let band = |s: &[Rect]| s.iter().take_while(|r| r.y() == top(s)).count();
            let (an, bn) = (band(aa), band(bb));
            let (ai, bi) = (
                !aa.is_empty() && top(aa) <= y,
                !bb.is_empty() && top(bb) <= y,
            );
            let next = (if ai { aa[0].bottom() } else { top(aa) }).min(if bi {
                bb[0].bottom()
            } else {
                top(bb)
            });
            if ai || bi {
                combine_spans(
                    &aa[..if ai { an } else { 0 }],
                    &bb[..if bi { bn } else { 0 }],
                    op,
                    &mut spans,
                );
                append_band(&mut rs, &mut prev, y, next, &spans);
            }
            y = next;
            if ai && aa[0].bottom() == y {
                aa = &aa[an..]
            }
            if bi && bb[0].bottom() == y {
                bb = &bb[bn..]
            }
            if matches!(op, Op::Intersect) && (aa.is_empty() || bb.is_empty())
                || matches!(op, Op::Subtract) && aa.is_empty()
            {
                break;
            }
        }
        let bounds = rs.iter().copied().fold(Rect::default(), Rect::united);
        Self { rects: rs, bounds }
    }
    pub fn translate(&mut self, dx: i32, dy: i32) {
        for r in &mut self.rects {
            r.translate(dx, dy)
        }
        self.bounds.translate(dx, dy)
    }
    pub fn translated(&self, dx: i32, dy: i32) -> Self {
        let mut r = self.clone();
        r.translate(dx, dy);
        r
    }
    pub fn clear(&mut self) {
        self.rects.clear();
        self.bounds = Rect::default()
    }
}
fn top(s: &[Rect]) -> i32 {
    s.first().map_or(i32::MAX, |r| r.y())
}
fn combine_spans(a: &[Rect], b: &[Rect], op: Op, out: &mut Vec<(i32, i32)>) {
    out.clear();
    let mut a = a.iter().flat_map(|r| [r.left(), r.right()]).peekable();
    let mut b = b.iter().flat_map(|r| [r.left(), r.right()]).peekable();
    let (mut ia, mut ib, mut inside, mut start) = (false, false, false, 0);
    while a.peek().is_some() || b.peek().is_some() {
        let x = (*a.peek().unwrap_or(&i32::MAX)).min(*b.peek().unwrap_or(&i32::MAX));
        if a.next_if_eq(&x).is_some() {
            ia = !ia
        }
        if b.next_if_eq(&x).is_some() {
            ib = !ib
        }
        let now = match op {
            Op::Union => ia || ib,
            Op::Intersect => ia && ib,
            Op::Subtract => ia && !ib,
            Op::Xor => ia != ib,
        };
        if inside != now {
            if now {
                start = x
            } else {
                out.push((start, x))
            }
            inside = now
        }
    }
}
fn append_band(rs: &mut Vec<Rect>, prev: &mut usize, y: i32, next: i32, spans: &[(i32, i32)]) {
    if spans.is_empty() {
        return;
    }
    let p = &mut rs[*prev..];
    if p.len() == spans.len()
        && p[0].bottom() == y
        && p.iter()
            .zip(spans)
            .all(|(r, &(l, h))| r.left() == l && r.right() == h)
    {
        for r in p {
            r.set_bottom(next)
        }
        return;
    }
    *prev = rs.len();
    rs.extend(spans.iter().map(|&(l, h)| Rect::from_edges(l, y, h, next)));
}
macro_rules! binary {
    ($op:ident,$m:ident,$assign:ident,$am:ident,$to:ident) => {
        impl $op for Region {
            type Output = Self;
            fn $m(self, b: Self) -> Self {
                self.$to(&b)
            }
        }
        impl $assign for Region {
            fn $am(&mut self, b: Self) {
                *self = self.$to(&b)
            }
        }
    };
}
binary!(BitOr, bitor, BitOrAssign, bitor_assign, united);
binary!(Add, add, AddAssign, add_assign, united);
binary!(BitAnd, bitand, BitAndAssign, bitand_assign, intersected);
binary!(Sub, sub, SubAssign, sub_assign, subtracted);
binary!(BitXor, bitxor, BitXorAssign, bitxor_assign, xored);
impl fmt::Display for Region {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("{")?;
        for (i, r) in self.rects.iter().enumerate() {
            if i > 0 {
                f.write_str("; ")?
            }
            write!(f, "{r}")?
        }
        f.write_str("}")
    }
}
