// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{geometry::Margins, list_view::ListGeometry};
#[test]
fn visible_rows_margins_spacing_and_change_of_pitch() {
    let g = ListGeometry {
        row_count: 100,
        row_height: 32.,
        spacing: 3.,
        margins: Margins {
            left: 4.,
            right: 6.,
            top: 7.,
            bottom: 8.,
        },
    };
    let r = g.row_rect(3, 200.);
    assert_eq!((r.x, r.y, r.width, r.height), (4., 112., 190., 32.));
    assert_eq!(g.content_height(), 3512.);
    assert_eq!(g.visible_rows(-10., 100.), 0..3);
    assert_eq!(g.visible_rows(217., 100.), 6..9);
    assert_eq!(g.visible_rows(4000., 100.), 100..100);
    assert_eq!(g.top_after_row_height_change(234.5, 67.), 462.);
}
#[cfg(feature = "gpui-test-support")]
mod native {
    use gpui::{
        Bounds, Context, TestApp, Window, WindowBounds, WindowOptions, div, point, prelude::*, px,
        size,
    };
    use lawn_toolkit::ui::{self, geometry::Margins, list_view::ListView};
    use std::{cell::Cell, rc::Rc};
    struct Row(usize);
    impl Render for Row {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(format!("Row {}", self.0))
        }
    }
    #[test]
    fn visible_entities_recycle_on_native_scroll_and_reload_rebinds() {
        let mut app = TestApp::new();
        app.update(ui::init);
        let count = Rc::new(Cell::new(0));
        let bound = Rc::new(Cell::new(0));
        let created = count.clone();
        let binds = bound.clone();
        let mut w = app.open_window_with_options(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    point(px(0.), px(0.)),
                    size(px(240.), px(96.)),
                ))),
                ..Default::default()
            },
            move |_, _| {
                let mut list = ListView::new(
                    move |_, cx| {
                        created.set(created.get() + 1);
                        cx.new(|_| Row(usize::MAX))
                    },
                    move |row, n, _, cx| {
                        binds.set(binds.get() + 1);
                        row.update(cx, |r, cx| {
                            r.0 = n;
                            cx.notify();
                        });
                    },
                );
                list.set_margins(Margins {
                    left: 4.,
                    top: 0.,
                    right: 8.,
                    bottom: 0.,
                });
                list.set_row_count(1000);
                list
            },
        );
        w.draw();
        assert_eq!(count.get(), 3);
        assert_eq!(bound.get(), 3);
        assert_eq!(
            w.read(|v, cx| v.item_for_row(2).map(|row| row.read(cx).0)),
            Some(2)
        );
        assert_eq!(w.read(|v, _| v.row_rect(2).width), 228.);
        let old = w.read(|v, _| {
            (0..3)
                .map(|i| v.item_for_row(i).unwrap().entity_id())
                .collect::<Vec<_>>()
        });
        w.simulate_scroll(point(px(10.), px(12.)), point(px(0.), px(-128.)));
        w.draw();
        assert!(w.read(|v, _| v.item_for_row(0).is_none()));
        let new = w.read(|v, _| {
            (4..7)
                .map(|i| v.item_for_row(i).unwrap().entity_id())
                .collect::<Vec<_>>()
        });
        assert!(new.iter().all(|id| old.contains(id)));
        assert_eq!(count.get(), 3);
        assert_eq!(bound.get(), 6);
        w.update(|v, _, cx| {
            v.reload();
            cx.notify();
        });
        w.draw();
        assert_eq!(bound.get(), 9);
        w.update(|v, _, cx| {
            v.set_row_height(64.);
            cx.notify();
        });
        w.draw();
        assert_eq!(w.read(|v, _| v.scroll_view.scroll_position().y), 256.);
        w.update(|v, _, cx| {
            v.scroll_to_row(999);
            cx.notify();
        });
        w.draw();
        assert_eq!(
            w.read(|v, cx| v.item_for_row(999).map(|r| r.read(cx).0)),
            Some(999)
        );
    }
}
