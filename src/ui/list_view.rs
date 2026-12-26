// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! A uniform-height list with a recycled pool of row entities, translated from
//! ui/list_view.cpp. ScrollView supplies native GPUI scrolling and overlays.
use super::geometry::{Margins, RectF};
use std::ops::Range;

#[derive(Clone, Copy, Debug)]
pub struct ListGeometry {
    pub row_count: usize,
    pub row_height: f64,
    pub spacing: f64,
    pub margins: Margins,
}
impl Default for ListGeometry {
    fn default() -> Self {
        Self {
            row_count: 0,
            row_height: 32.,
            spacing: 0.,
            margins: Margins::default(),
        }
    }
}
impl ListGeometry {
    pub fn content_height(&self) -> f64 {
        self.margins.vertical()
            + self.row_count as f64 * self.row_height
            + self.row_count.saturating_sub(1) as f64 * self.spacing
    }
    pub fn row_rect(&self, row: usize, width: f64) -> RectF {
        RectF {
            x: self.margins.left,
            y: self.margins.top + row as f64 * (self.row_height + self.spacing),
            width: (width - self.margins.horizontal()).max(0.),
            height: self.row_height,
        }
    }
    pub fn visible_rows(&self, scroll_y: f64, viewport_height: f64) -> Range<usize> {
        let pitch = self.row_height + self.spacing;
        if self.row_count == 0 || pitch <= 0. {
            return 0..0;
        }
        let first = ((scroll_y - self.margins.top).max(0.) / pitch).floor() as usize;
        let last =
            ((scroll_y + viewport_height - self.margins.top).max(0.) / pitch).ceil() as usize;
        first.min(self.row_count)..last.min(self.row_count)
    }
    pub fn top_after_row_height_change(&self, scroll_y: f64, height: f64) -> f64 {
        let pitch = self.row_height + self.spacing;
        let top = if pitch > 0. {
            (scroll_y - self.margins.top).max(0.) / pitch
        } else {
            0.
        };
        if top > 0. {
            self.margins.top + top * (height + self.spacing)
        } else {
            scroll_y
        }
    }
}

/// Generic variable-size lists use Base directly. The retained, fixed-height native
/// `ListView` below deliberately keeps its ScrollView, row-entity recycling and anchoring.
#[cfg(feature = "gpui-fast")]
pub use gpui_base::{
    VirtualList, VirtualListScrollHandle, h_virtual_list, v_virtual_list, virtual_list,
};
#[cfg(feature = "gpui-fast")]
pub use native::ListView;
#[cfg(feature = "gpui-fast")]
mod native {
    use super::*;
    use crate::ui::scroll_view::ScrollView;
    use gpui::{prelude::*, *};
    use std::collections::BTreeMap;

    type Create<T> = Box<dyn Fn(&mut Window, &mut App) -> Entity<T>>;
    type Bind<T> = Box<dyn Fn(&Entity<T>, usize, &mut Window, &mut App)>;
    pub struct ListView<T: Render + 'static> {
        geometry: ListGeometry,
        pub scroll_view: ScrollView,
        create: Create<T>,
        bind: Bind<T>,
        visible: BTreeMap<usize, Entity<T>>,
        spare: Vec<Entity<T>>,
        rebind: bool,
        width: f64,
    }
    impl<T: Render + 'static> ListView<T> {
        pub fn new(
            create: impl Fn(&mut Window, &mut App) -> Entity<T> + 'static,
            bind: impl Fn(&Entity<T>, usize, &mut Window, &mut App) + 'static,
        ) -> Self {
            Self {
                geometry: ListGeometry::default(),
                scroll_view: ScrollView::new(),
                create: Box::new(create),
                bind: Box::new(bind),
                visible: BTreeMap::new(),
                spare: vec![],
                rebind: false,
                width: 0.,
            }
        }
        pub fn row_count(&self) -> usize {
            self.geometry.row_count
        }
        pub fn set_row_count(&mut self, n: usize) {
            self.geometry.row_count = n;
            self.reload();
        }
        pub fn row_height(&self) -> f64 {
            self.geometry.row_height
        }
        pub fn set_row_height(&mut self, height: f64) {
            if height == self.row_height() {
                return;
            }
            let pos = self.scroll_view.scroll_position();
            let top = self.geometry.top_after_row_height_change(pos.y, height);
            self.geometry.row_height = height;
            // ScrollView will clamp to the *new* content size at layout, not the old one.
            if top != pos.y {
                self.scroll_view
                    .scroll_handle()
                    .set_offset(point(px(-pos.x as f32), px(-top as f32)));
            }
        }
        pub fn set_spacing(&mut self, spacing: f64) {
            self.geometry.spacing = spacing;
        }
        pub fn set_margins(&mut self, m: Margins) {
            self.geometry.margins = m;
        }
        pub fn row_rect(&self, row: usize) -> RectF {
            self.geometry.row_rect(row, self.width)
        }
        pub fn item_for_row(&self, row: usize) -> Option<&Entity<T>> {
            self.visible.get(&row)
        }
        pub fn reload(&mut self) {
            self.rebind = true;
        }
        pub fn scroll_to_row(&self, row: usize) {
            if row < self.row_count() {
                self.scroll_view.ensure_visible(self.row_rect(row).adjusted(
                    0.,
                    -self.geometry.margins.top,
                    0.,
                    self.geometry.margins.bottom,
                ));
            }
        }
        fn update_items(&mut self, window: &mut Window, cx: &mut App) {
            let range = self.geometry.visible_rows(
                self.scroll_view.scroll_position().y,
                self.scroll_view.scroll_handle().bounds().size.height.into(),
            );
            self.visible.retain(|row, e| {
                if range.contains(row) {
                    true
                } else {
                    self.spare.push(e.clone());
                    false
                }
            });
            for row in range {
                let fresh = !self.visible.contains_key(&row);
                let e = self.visible.entry(row).or_insert_with(|| {
                    self.spare
                        .pop()
                        .unwrap_or_else(|| (self.create)(window, cx))
                });
                if fresh || self.rebind {
                    (self.bind)(e, row, window, cx);
                }
            }
            self.rebind = false;
        }
    }
    impl<T: Render + 'static> Render for ListView<T> {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let v = cx.entity();
            let content = canvas(
                move |bounds, w, cx| {
                    v.update(cx, |this, cx| {
                        this.width = bounds.size.width.into();
                        this.update_items(w, cx);
                        this.visible
                            .iter()
                            .map(|(&row, entity)| {
                                let r = this.row_rect(row);
                                let mut child = div()
                                    .w(px(r.width as f32))
                                    .h(px(r.height as f32))
                                    .child(entity.clone())
                                    .into_any_element();
                                child.prepaint_as_root(
                                    bounds.origin + point(px(r.x as f32), px(r.y as f32)),
                                    size(
                                        AvailableSpace::Definite(px(r.width as f32)),
                                        AvailableSpace::Definite(px(r.height as f32)),
                                    ),
                                    w,
                                    cx,
                                );
                                child
                            })
                            .collect::<Vec<_>>()
                    })
                },
                |_, mut children, w, cx| {
                    for el in &mut children {
                        el.paint(w, cx);
                    }
                },
            )
            .w_full()
            .h(px(self.geometry.content_height() as f32));
            self.scroll_view.element("list-view", content)
        }
    }
}
