// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Rows, columns and grids from ui/cell_layout.cpp. Unlike flex-grow,
//! Cutefish uses implicit sizes as weights, snaps positions, then applies margins.
use super::geometry::{Margins, RectF, SizeF};
use std::collections::HashMap;
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub enum Alignment {
    #[default]
    Default,
    Start,
    Center,
    End,
}
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct LayoutHints {
    pub stretch: f64,
    pub alignment: Alignment,
    pub fill_width: bool,
    pub fill_height: bool,
    pub preferred_width: f64,
    pub preferred_height: f64,
    pub minimum_width: f64,
    pub minimum_height: f64,
    pub maximum_width: f64,
    pub maximum_height: f64,
    pub fallback_width: f64,
    pub fallback_height: f64,
    pub horizontal_alignment: Alignment,
    pub vertical_alignment: Alignment,
    pub margins: Margins,
}
impl Default for LayoutHints {
    fn default() -> Self {
        Self {
            stretch: 1.,
            alignment: Alignment::Default,
            fill_width: false,
            fill_height: false,
            preferred_width: -1.,
            preferred_height: -1.,
            minimum_width: -1.,
            minimum_height: -1.,
            maximum_width: -1.,
            maximum_height: -1.,
            fallback_width: -1.,
            fallback_height: -1.,
            horizontal_alignment: Default::default(),
            vertical_alignment: Default::default(),
            margins: Margins::default(),
        }
    }
}
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Extent {
    pub minimum: f64,
    pub preferred: f64,
    pub maximum: f64,
}
const EMPTY_MAX: f64 = f32::MAX as f64;
const ITEM_MAX: f64 = (1 << 24) as f64;
impl Extent {
    fn empty() -> Self {
        Self {
            maximum: EMPTY_MAX,
            ..Self::default()
        }
    }
    fn combine(&mut self, b: Extent) {
        self.minimum = self.minimum.max(b.minimum);
        let max = if self.maximum == EMPTY_MAX {
            b.maximum
        } else if b.maximum == EMPTY_MAX {
            self.maximum
        } else {
            self.maximum.max(b.maximum)
        };
        self.maximum = self.minimum.max(max);
        self.preferred = self
            .preferred
            .max(b.preferred)
            .clamp(self.minimum, self.maximum);
    }
    fn padded(mut self, gap: f64) -> Self {
        self.minimum += gap;
        self.preferred += gap;
        self.maximum += gap;
        self
    }
}
fn total(boxes: &[Extent], spacing: f64) -> Extent {
    let mut r = Extent::default();
    for b in boxes {
        r.minimum += b.minimum;
        r.preferred += b.preferred;
        r.maximum += b.maximum;
    }
    r.padded(boxes.len().saturating_sub(1) as f64 * spacing)
}
fn geometries(boxes: &[Extent], gap: f64, target: f64) -> (Vec<f64>, Vec<f64>) {
    let n = boxes.len();
    if n == 0 {
        return (vec![], vec![]);
    }
    let all = total(boxes, gap);
    let target = target.max(all.minimum);
    let shrink = target < all.preferred;
    let past = target > all.maximum;
    let mut sizes: Vec<_> = boxes
        .iter()
        .map(|b| {
            if shrink {
                b.minimum
            } else if past {
                b.maximum
            } else {
                b.preferred
            }
        })
        .collect();
    let available = target
        - if shrink {
            all.minimum
        } else if past {
            all.maximum
        } else {
            all.preferred
        };
    let mut factors = vec![0.; n];
    if available > 0. {
        if shrink {
            let desired = all.preferred.min(ITEM_MAX) - all.minimum;
            let mut sum = 0.;
            for (i, b) in boxes.iter().enumerate() {
                let d = b.preferred.min(ITEM_MAX) - b.minimum;
                factors[i] = d * (available / desired).powf(d / desired);
                sum += factors[i];
            }
            if sum > 0. {
                for i in 0..n {
                    sizes[i] += available * factors[i] / sum;
                }
            }
        } else {
            let mut left = available;
            let mut sum = 0.;
            let mut more = false;
            for (i, b) in boxes.iter().enumerate() {
                let desired = if past {
                    EMPTY_MAX - b.maximum
                } else {
                    b.maximum - b.preferred
                };
                if desired != 0. {
                    factors[i] = if sizes[i] == 0. { 1. } else { sizes[i] };
                    sum += factors[i];
                    more |= desired < left;
                }
            }
            while more {
                more = false;
                for i in 0..n {
                    if factors[i] == 0. {
                        continue;
                    }
                    let max = boxes[i].minimum.max(if past {
                        EMPTY_MAX
                    } else {
                        boxes[i].maximum.floor()
                    });
                    if sizes[i] + left * factors[i] / sum >= max {
                        left -= max - sizes[i];
                        sizes[i] = max;
                        sum -= factors[i];
                        factors[i] = 0.;
                        more = left > 0.;
                        if !more {
                            break;
                        }
                    }
                }
            }
            if sum != 0. {
                for i in 0..n {
                    sizes[i] += left * factors[i] / sum;
                }
            }
        }
    }
    let mut offset = 0.;
    let mut positions = Vec::with_capacity(n);
    for &size in &sizes {
        positions.push(offset);
        offset += size + gap;
    }
    for i in 0..n {
        let old = positions[i];
        positions[i] = old.round();
        let delta = positions[i] - old;
        sizes[i] -= delta;
        if i > 0 {
            sizes[i - 1] += delta;
        }
    }
    sizes[n - 1] = target - positions[n - 1];
    for i in 0..n {
        sizes[i] = boxes[i].minimum.max(sizes[i].round());
    }
    (positions, sizes)
}
pub fn centered_start(parent: f64, item: f64) -> f64 {
    (parent / 2.).round() - (item / 2.).round()
}

pub enum CellContent {
    Item {
        implicit: SizeF,
        height_for_width: Option<Box<dyn Fn(f64) -> f64>>,
    },
    Layout(Box<CellLayout>),
}
#[cfg(feature = "gpui-fast")]
type BuildElement = Box<dyn Fn(&mut gpui::Window, &mut gpui::App) -> gpui::AnyElement>;
pub struct Cell {
    pub visible: bool,
    pub hints: LayoutHints,
    pub content: CellContent,
    #[cfg(feature = "gpui-fast")]
    view: Option<BuildElement>,
}
impl Cell {
    pub fn item(implicit: SizeF, hints: LayoutHints) -> Self {
        Self {
            visible: true,
            hints,
            content: CellContent::Item {
                implicit,
                height_for_width: None,
            },
            #[cfg(feature = "gpui-fast")]
            view: None,
        }
    }
    pub fn nested(layout: CellLayout, hints: LayoutHints) -> Self {
        Self {
            visible: true,
            hints,
            content: CellContent::Layout(Box::new(layout)),
            #[cfg(feature = "gpui-fast")]
            view: None,
        }
    }
    pub fn with_height_for_width(mut self, measure: impl Fn(f64) -> f64 + 'static) -> Self {
        if let CellContent::Item {
            height_for_width, ..
        } = &mut self.content
        {
            *height_for_width = Some(Box::new(measure));
        }
        self
    }
    #[cfg(feature = "gpui-fast")]
    pub fn with_view<E: gpui::IntoElement>(
        mut self,
        build: impl Fn(&mut gpui::Window, &mut gpui::App) -> E + 'static,
    ) -> Self {
        self.view = Some(Box::new(move |w, cx| build(w, cx).into_any_element()));
        self
    }
    fn nested_layout(&self) -> Option<&CellLayout> {
        match &self.content {
            CellContent::Layout(l) if l.padding == Margins::default() => Some(l),
            _ => None,
        }
    }
    fn fills(&self, h: bool) -> bool {
        self.nested_layout().is_some()
            || if h {
                self.hints.fill_width
            } else {
                self.hints.fill_height
            }
    }
    fn extent(&self, h: bool, width: f64, pass: &mut Pass) -> Extent {
        let v = &self.hints;
        let (mut min, mut pref, mut max, margins, fb) = if h {
            (
                v.minimum_width,
                v.preferred_width,
                v.maximum_width,
                v.margins.horizontal(),
                v.fallback_width,
            )
        } else {
            (
                v.minimum_height,
                v.preferred_height,
                v.maximum_height,
                v.margins.vertical(),
                v.fallback_height,
            )
        };
        if min >= 0. && max >= 0. && min > max {
            min = max;
        }
        if pref >= 0. {
            if min >= 0. {
                pref = pref.max(min);
            }
            if max >= 0. {
                pref = pref.min(max);
            }
        }
        let constraint = if width < 0. {
            -1.
        } else {
            (width - v.margins.horizontal()).max(0.)
        };
        let nested = self
            .nested_layout()
            .map(|l| l.measured(h, constraint, pass));
        if max < 0. {
            max = nested.map_or(f64::INFINITY, |e| e.maximum);
        }
        max = max.max(pref).max(min);
        if min < 0. {
            min = nested.map_or(0., |e| e.minimum);
        }
        min = min.max(0.).min(max);
        if pref >= 0. {
            min = min.min(pref);
        }
        if pref < 0. {
            let implicit = nested.map_or_else(
                || match &self.content {
                    CellContent::Item {
                        implicit,
                        height_for_width,
                    } => {
                        if h {
                            implicit.width
                        } else {
                            height_for_width.as_ref().map_or(implicit.height, |f| {
                                f(if constraint >= 0. {
                                    constraint
                                } else {
                                    implicit.width
                                })
                            })
                        }
                    }
                    CellContent::Layout(l) => l.measured(h, constraint, pass).preferred,
                },
                |e| e.preferred,
            );
            pref = if implicit > 0. {
                implicit.ceil()
            } else {
                fb.max(0.)
            };
        }
        pref = pref.clamp(min, max);
        if !self.fills(h) {
            min = pref;
            max = pref;
        }
        Extent {
            minimum: (min + margins).ceil(),
            preferred: pref + margins,
            maximum: max + margins,
        }
    }
}
#[derive(Default)]
struct Pass {
    horizontal: HashMap<usize, Extent>,
    vertical: HashMap<(usize, u64), Extent>,
}
#[derive(Copy, Clone, Eq, PartialEq)]
pub enum Flow {
    Row,
    Column,
    Grid,
}
pub struct CellLayout {
    flow: Flow,
    columns: i32,
    pub row_spacing: f64,
    pub column_spacing: f64,
    pub padding: Margins,
    pub children: Vec<Cell>,
}
impl CellLayout {
    fn new(flow: Flow, columns: i32) -> Self {
        Self {
            flow,
            columns,
            row_spacing: 5.,
            column_spacing: 5.,
            padding: Margins::default(),
            children: vec![],
        }
    }
    pub fn row() -> Self {
        Self::new(Flow::Row, -1)
    }
    pub fn column() -> Self {
        Self::new(Flow::Column, 1)
    }
    pub fn grid(columns: i32) -> Self {
        Self::new(Flow::Grid, columns)
    }
    pub fn set_columns(&mut self, count: i32) {
        self.columns = count;
    }
    pub fn set_spacing(&mut self, gap: f64) {
        self.row_spacing = gap;
        self.column_spacing = gap;
    }
    pub fn add(&mut self, cell: Cell) -> usize {
        self.children.push(cell);
        self.children.len() - 1
    }
    fn measured(&self, h: bool, width: f64, pass: &mut Pass) -> Extent {
        let id = self as *const Self as usize;
        let key = (id, if width < 0. { -1_f64 } else { width }.to_bits());
        if let Some(e) = if h {
            pass.horizontal.get(&id)
        } else {
            pass.vertical.get(&key)
        } {
            return *e;
        }
        let (a, b, _) = self.solve(
            if h || width < 0. {
                -1.
            } else {
                (width - self.padding.horizontal()).max(0.)
            },
            -1.,
            false,
            pass,
        );
        if h {
            pass.horizontal.insert(id, a);
            pass.vertical.insert((id, (-1_f64).to_bits()), b);
            a
        } else {
            pass.vertical.insert(key, b);
            b
        }
    }
    pub fn horizontal_extent(&self) -> Extent {
        self.measured(true, -1., &mut Pass::default())
    }
    pub fn vertical_extent(&self, width: f64) -> Extent {
        self.measured(false, width, &mut Pass::default())
    }
    pub fn size_hint(&self) -> SizeF {
        let mut pass = Pass::default();
        SizeF {
            width: self.measured(true, -1., &mut pass).preferred,
            height: self.measured(false, -1., &mut pass).preferred,
        }
    }
    pub fn height_for_width(&self, w: f64) -> f64 {
        self.vertical_extent(w).preferred
    }
    pub fn layout(&self, size: SizeF) -> Vec<Option<RectF>> {
        self.solve(
            (size.width - self.padding.horizontal()).max(0.),
            (size.height - self.padding.vertical()).max(0.),
            true,
            &mut Pass::default(),
        )
        .2
    }
    fn solve(
        &self,
        width: f64,
        height: f64,
        place: bool,
        pass: &mut Pass,
    ) -> (Extent, Extent, Vec<Option<RectF>>) {
        let mut cells = vec![];
        let mut rows = 0;
        let mut cols = 0;
        for (i, c) in self.children.iter().enumerate().filter(|(_, c)| c.visible) {
            let ix = cells.len();
            let (row, col) = match self.flow {
                Flow::Row => (0, ix),
                Flow::Column => (ix, 0),
                Flow::Grid if self.columns > 0 => {
                    (ix / self.columns as usize, ix % self.columns as usize)
                }
                Flow::Grid => (0, ix),
            };
            rows = rows.max(row + 1);
            cols = cols.max(col + 1);
            cells.push((i, c, row, col));
        }
        let mut column_boxes = vec![Extent::empty(); cols];
        let mut item_boxes = vec![];
        for (_, c, _, col) in &cells {
            let b = c.extent(true, -1., pass);
            column_boxes[*col].combine(b);
            item_boxes.push(b);
        }
        let horizontal = total(&column_boxes, self.column_spacing);
        let (x, widths) = geometries(
            &column_boxes,
            self.column_spacing,
            if width < 0. {
                horizontal.preferred
            } else {
                width
            },
        );
        let mut row_boxes = vec![Extent::empty(); rows];
        let mut items = vec![];
        for ((_, c, row, col), box_) in cells.iter().zip(item_boxes) {
            let w = (if c.fills(true) {
                box_.maximum
            } else {
                box_.preferred
            })
            .min(widths[*col]);
            let b = c.extent(false, w, pass);
            row_boxes[*row].combine(b);
            if place {
                items.push((
                    w,
                    if c.fills(false) {
                        b.maximum
                    } else {
                        b.preferred
                    },
                ));
            }
        }
        let vertical = total(&row_boxes, self.row_spacing);
        let mut rects = vec![];
        if place {
            rects.resize(self.children.len(), None);
            let (y, heights) = geometries(
                &row_boxes,
                self.row_spacing,
                if height < 0. {
                    vertical.preferred
                } else {
                    height
                },
            );
            for ((i, c, row, col), (w, preferred_h)) in cells.into_iter().zip(items) {
                let h = preferred_h.min(heights[row]);
                let hints = &c.hints;
                let x = (x[col]
                    + match hints.horizontal_alignment {
                        Alignment::Center => (widths[col] - w) / 2.,
                        Alignment::End => widths[col] - w,
                        _ => 0.,
                    })
                .round()
                    + self.padding.left;
                let y = (y[row]
                    + match hints.vertical_alignment {
                        Alignment::Start => 0.,
                        Alignment::End => heights[row] - h,
                        _ => (heights[row] - h) / 2.,
                    })
                .round()
                    + self.padding.top;
                rects[i] = Some(RectF {
                    x: x + hints.margins.left,
                    y: y + hints.margins.top,
                    width: (w - hints.margins.horizontal()).max(0.),
                    height: (h - hints.margins.vertical()).max(0.),
                });
            }
        }
        (
            horizontal.padded(self.padding.horizontal()),
            vertical.padded(self.padding.vertical()),
            rects,
        )
    }
}

#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use gpui::{prelude::*, *};
    impl Cell {
        pub(crate) fn placed_element(&self, r: RectF, w: &mut Window, cx: &mut App) -> Div {
            let mut slot = div()
                .absolute()
                .left(px(r.x as f32))
                .top(px(r.y as f32))
                .w(px(r.width as f32))
                .h(px(r.height as f32));
            if let CellContent::Layout(inner) = &self.content {
                slot = slot.child(inner.tree(r.size(), w, cx));
            } else if let Some(build) = &self.view {
                slot = slot.child(build(w, cx));
            }
            slot
        }
    }
    impl CellLayout {
        fn tree(&self, size: SizeF, w: &mut Window, cx: &mut App) -> Div {
            let mut root = div().relative().size_full();
            for (cell, r) in self.children.iter().zip(self.layout(size)) {
                let Some(r) = r else {
                    continue;
                };
                let slot = cell.placed_element(r, w, cx);
                root = root.child(slot);
            }
            root
        }
    }
    impl Render for CellLayout {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let entity = cx.entity();
            canvas(
                move |b, w, cx| {
                    let mut el = entity.update(cx, |layout, cx| {
                        layout
                            .tree(
                                SizeF {
                                    width: b.size.width.into(),
                                    height: b.size.height.into(),
                                },
                                w,
                                cx,
                            )
                            .into_any_element()
                    });
                    el.prepaint_as_root(b.origin, b.size.map(AvailableSpace::Definite), w, cx);
                    el
                },
                |_, mut el, w, cx| el.paint(w, cx),
            )
            .size_full()
        }
    }
}
