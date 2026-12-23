// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! ui/layout.cpp. BoxLayout's stretch and Grid's equal track sharing are
//! distinct from the size-proportional CellLayout solver.
pub use super::cell_layout::{Alignment, Cell, LayoutHints};
use super::{
    cell_layout::CellContent,
    geometry::{Margins, RectF, SizeF},
};
fn align(a: Alignment, space: f64, length: f64) -> f64 {
    match a {
        Alignment::Center => (space - length) / 2.,
        Alignment::End => space - length,
        _ => 0.,
    }
}
fn preferred(c: &Cell) -> SizeF {
    let mut s = match &c.content {
        CellContent::Item { implicit, .. } => *implicit,
        CellContent::Layout(l) => l.size_hint(),
    };
    if c.hints.preferred_width >= 0. {
        s.width = c.hints.preferred_width;
    }
    if c.hints.preferred_height >= 0. {
        s.height = c.hints.preferred_height;
    }
    s
}
fn child_height(c: &Cell, w: f64) -> f64 {
    match &c.content {
        CellContent::Item {
            implicit,
            height_for_width,
        } => height_for_width.as_ref().map_or(implicit.height, |f| f(w)),
        CellContent::Layout(l) => l.height_for_width(w),
    }
}
fn height(c: &Cell, w: f64) -> f64 {
    if c.hints.preferred_height >= 0. {
        c.hints.preferred_height
    } else {
        child_height(c, w)
    }
}
fn bounds(s: SizeF) -> RectF {
    RectF {
        x: 0.,
        y: 0.,
        width: s.width,
        height: s.height,
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Horizontal,
    Vertical,
}
pub struct BoxLayout {
    direction: Direction,
    pub spacing: f64,
    pub margins: Margins,
    pub children: Vec<Cell>,
}
struct Item {
    index: usize,
    length: f64,
    cross: f64,
}
impl BoxLayout {
    pub fn new(direction: Direction) -> Self {
        Self {
            direction,
            spacing: 0.,
            margins: Default::default(),
            children: vec![],
        }
    }
    pub fn row() -> Self {
        Self::new(Direction::Horizontal)
    }
    pub fn column() -> Self {
        Self::new(Direction::Vertical)
    }
    pub fn direction(&self) -> Direction {
        self.direction
    }
    pub fn add(&mut self, child: Cell) -> usize {
        self.children.push(child);
        self.children.len() - 1
    }
    pub fn add_stretch(&mut self, stretch: f64) -> usize {
        let vertical = self.direction == Direction::Vertical;
        self.add(Cell::item(
            SizeF::default(),
            LayoutHints {
                fill_width: !vertical,
                fill_height: vertical,
                stretch,
                ..Default::default()
            },
        ))
    }
    fn measure(&self, width: f64) -> Vec<Item> {
        let available = if width < 0. {
            -1.
        } else {
            (width - self.margins.horizontal()).max(0.)
        };
        self.children
            .iter()
            .enumerate()
            .filter(|(_, c)| c.visible)
            .map(|(index, c)| {
                let p = preferred(c);
                if self.direction == Direction::Vertical {
                    let w = if available < 0. {
                        p.width
                    } else if c.hints.fill_width {
                        available
                    } else {
                        p.width.min(available)
                    };
                    Item {
                        index,
                        length: height(c, w),
                        cross: w,
                    }
                } else {
                    Item {
                        index,
                        length: p.width,
                        cross: 0.,
                    }
                }
            })
            .collect()
    }
    fn distribute(&self, items: &mut [Item], available: f64) {
        if items.is_empty() {
            return;
        }
        let fills = |c: &Cell| {
            if self.direction == Direction::Vertical {
                c.hints.fill_height
            } else {
                c.hints.fill_width
            }
        };
        let used = items.iter().map(|item| item.length).sum::<f64>()
            + self.spacing * (items.len() - 1) as f64;
        let stretch = items
            .iter()
            .map(|item| &self.children[item.index])
            .filter(|c| fills(c))
            .map(|c| c.hints.stretch)
            .sum::<f64>();
        let leftover = available - used;
        if stretch <= 0. || leftover == 0. {
            return;
        }
        for i in items {
            let c = &self.children[i.index];
            if fills(c) {
                i.length = (i.length + leftover * c.hints.stretch / stretch).max(0.);
            }
        }
    }
    pub fn size_hint(&self) -> SizeF {
        let items = self.measure(-1.);
        let mut length = items.len().saturating_sub(1) as f64 * self.spacing;
        let mut cross = 0_f64;
        for item in items {
            length += item.length;
            cross = cross.max(if self.direction == Direction::Vertical {
                item.cross
            } else {
                child_height(&self.children[item.index], item.length)
            });
        }
        let (w, h) = if self.direction == Direction::Vertical {
            (cross, length)
        } else {
            (length, cross)
        };
        SizeF {
            width: w + self.margins.horizontal(),
            height: h + self.margins.vertical(),
        }
    }
    pub fn height_for_width(&self, width: f64) -> f64 {
        let mut items = self.measure(width);
        if self.direction == Direction::Vertical {
            return self.margins.vertical()
                + items.len().saturating_sub(1) as f64 * self.spacing
                + items.iter().map(|i| i.length).sum::<f64>();
        }
        self.distribute(&mut items, width - self.margins.horizontal());
        self.margins.vertical()
            + items.iter().fold(0_f64, |v, i| {
                v.max(height(&self.children[i.index], i.length))
            })
    }
    pub fn layout(&self, s: SizeF) -> Vec<Option<RectF>> {
        let r = bounds(s).shrunk(self.margins);
        let vert = self.direction == Direction::Vertical;
        let mut items = self.measure(s.width);
        self.distribute(&mut items, if vert { r.height } else { r.width });
        let mut pos = if vert { r.y } else { r.x };
        let mut result = vec![None; self.children.len()];
        for i in items {
            let c = &self.children[i.index];
            let a = match (c.hints.alignment, vert) {
                (Alignment::Default, false) => Alignment::Center,
                (a, _) => a,
            };
            result[i.index] = Some(if vert {
                RectF {
                    x: r.x + align(a, r.width, i.cross),
                    y: pos,
                    width: i.cross,
                    height: i.length,
                }
            } else {
                let h = if c.hints.fill_height {
                    r.height
                } else {
                    height(c, i.length).min(r.height)
                };
                RectF {
                    x: pos,
                    y: r.y + align(a, r.height, h),
                    width: i.length,
                    height: h,
                }
            });
            pos += i.length + self.spacing;
        }
        result
    }
}
pub struct Grid {
    columns: usize,
    pub column_spacing: f64,
    pub row_spacing: f64,
    pub margins: Margins,
    pub children: Vec<Cell>,
}
impl Default for Grid {
    fn default() -> Self {
        Self::new(2)
    }
}
impl Grid {
    pub fn new(columns: i32) -> Self {
        Self {
            columns: columns.max(1) as usize,
            column_spacing: 0.,
            row_spacing: 0.,
            margins: Default::default(),
            children: vec![],
        }
    }
    pub fn set_columns(&mut self, n: i32) {
        self.columns = n.max(1) as usize;
    }
    pub fn columns(&self) -> usize {
        self.columns
    }
    pub fn add(&mut self, child: Cell) -> usize {
        self.children.push(child);
        self.children.len() - 1
    }
    fn measure(&self, width: f64) -> (Vec<f64>, Vec<f64>) {
        let visible = self
            .children
            .iter()
            .filter(|c| c.visible)
            .collect::<Vec<_>>();
        let mut widths = vec![0_f64; self.columns];
        let mut heights = vec![0_f64; visible.len().div_ceil(self.columns)];
        let mut fills = vec![false; self.columns];
        for (i, c) in visible.iter().enumerate() {
            let col = i % self.columns;
            widths[col] = widths[col].max(preferred(c).width);
            fills[col] |= c.hints.fill_width;
        }
        let count = fills.iter().filter(|v| **v).count();
        if width >= 0. && count > 0 {
            let used = widths.iter().sum::<f64>() + self.column_spacing * (self.columns - 1) as f64;
            let share = (width - self.margins.horizontal() - used) / count as f64;
            for (w, f) in widths.iter_mut().zip(fills) {
                if f {
                    *w = (*w + share).max(0.);
                }
            }
        }
        for (i, c) in visible.iter().enumerate() {
            let col = widths[i % self.columns];
            let w = if c.hints.fill_width {
                col
            } else {
                preferred(c).width.min(col)
            };
            heights[i / self.columns] = heights[i / self.columns].max(height(c, w));
        }
        (widths, heights)
    }
    pub fn size_hint(&self) -> SizeF {
        let (w, _) = self.measure(-1.);
        let width = self.margins.horizontal()
            + self.column_spacing * (self.columns - 1) as f64
            + w.iter().sum::<f64>();
        SizeF {
            width,
            height: self.height_for_width(width),
        }
    }
    pub fn height_for_width(&self, width: f64) -> f64 {
        let (_, h) = self.measure(width);
        h.iter().sum::<f64>()
            + self.margins.vertical()
            + self.row_spacing * h.len().saturating_sub(1) as f64
    }
    pub fn layout(&self, s: SizeF) -> Vec<Option<RectF>> {
        let r = bounds(s).shrunk(self.margins);
        let visible = self
            .children
            .iter()
            .enumerate()
            .filter(|(_, c)| c.visible)
            .collect::<Vec<_>>();
        let mut result = vec![None; self.children.len()];
        let (widths, mut heights) = self.measure(s.width);
        let mut fills = vec![false; heights.len()];
        for (i, (_, c)) in visible.iter().enumerate() {
            fills[i / self.columns] |= c.hints.fill_height;
        }
        let count = fills.iter().filter(|v| **v).count();
        if count > 0 {
            let used = self.height_for_width(s.width) - self.margins.vertical();
            let share = (r.height - used) / count as f64;
            for (h, f) in heights.iter_mut().zip(fills) {
                if f {
                    *h = (*h + share).max(0.);
                }
            }
        }
        let mut y = r.y;
        for (row, h) in heights.into_iter().enumerate() {
            let mut x = r.x;
            for (col, &w) in widths.iter().enumerate() {
                let Some(&(ix, c)) = visible.get(row * self.columns + col) else {
                    break;
                };
                let cw = if c.hints.fill_width {
                    w
                } else {
                    preferred(c).width.min(w)
                };
                let ch = if c.hints.fill_height {
                    h
                } else {
                    height(c, cw).min(h)
                };
                result[ix] = Some(RectF {
                    x: x + align(c.hints.alignment, w, cw),
                    y: y + align(Alignment::Center, h, ch),
                    width: cw,
                    height: ch,
                });
                x += w + self.column_spacing;
            }
            y += h + self.row_spacing;
        }
        result
    }
}

#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use gpui::{prelude::*, *};
    macro_rules! render_layout {
        ($ty:ty) => {
            impl Render for $ty {
                fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                    let e = cx.entity();
                    canvas(
                        move |b, w, cx| {
                            let mut root = e.update(cx, |layout, cx| {
                                let mut d = div().relative().size_full();
                                for (c, r) in layout.children.iter().zip(layout.layout(SizeF {
                                    width: b.size.width.into(),
                                    height: b.size.height.into(),
                                })) {
                                    if let Some(r) = r {
                                        d = d.child(c.placed_element(r, w, cx));
                                    }
                                }
                                d.into_any_element()
                            });
                            root.prepaint_as_root(
                                b.origin,
                                b.size.map(AvailableSpace::Definite),
                                w,
                                cx,
                            );
                            root
                        },
                        |_, mut root, w, cx| root.paint(w, cx),
                    )
                    .size_full()
                }
            }
        };
    }
    render_layout!(BoxLayout);
    render_layout!(Grid);
}
