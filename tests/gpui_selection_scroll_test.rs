// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]

use gpui::{
    Bounds, Entity, MouseButton, TestApp, TestAppWindow, Window, WindowBounds, WindowOptions, div,
    point, prelude::*, px, size,
};
use lawn_toolkit::ui::{
    self,
    scroll_view::{BarPolicy, ScrollView},
    text_area::{TextArea, WrapMode},
    text_field_view::TextFieldView,
};

struct Host {
    outer: ScrollView,
    inner: Option<ScrollView>,
    editor: Entity<TextFieldView>,
    horizontal: bool,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let content = div()
            .when(self.horizontal, |d| d.w(px(600.)))
            .when(!self.horizontal, |d| d.w_full())
            .child(self.editor.clone());
        if let Some(inner) = &self.inner {
            div().size_full().child(
                self.outer
                    .element(
                        "outer",
                        div()
                            .w_full()
                            .pt(px(20.))
                            .child(inner.element("inner", content).h(px(80.)))
                            .child(div().h(px(600.))),
                    )
                    .w(px(180.))
                    .h(px(160.)),
            )
        } else {
            div()
                .size_full()
                .child(self.outer.element("outer", content).w(px(180.)).h(px(80.)))
        }
    }
}

fn fixture(app: &mut TestApp, nested: bool, horizontal: bool) -> TestAppWindow<Host> {
    app.update(ui::init);
    let text = (0..60)
        .map(|i| {
            if horizontal {
                format!("row {i:02}: {}", "abcdefghij ".repeat(8))
            } else {
                format!("row {i:02} some text")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let mut w = app.open_window_with_options(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(0.), px(0.)),
                size(px(320.), px(220.)),
            ))),
            ..Default::default()
        },
        |w, cx| {
            let mut outer = ScrollView::new();
            outer.set_vertical_bar_policy(BarPolicy::AlwaysOff);
            outer.set_scroll_directions(horizontal, true);
            let inner = nested.then(|| {
                let mut v = ScrollView::new();
                v.set_vertical_bar_policy(BarPolicy::AlwaysOff);
                v.set_scroll_directions(horizontal, true);
                v
            });
            let editor = cx.new(|cx| {
                let mut a = TextArea::new(text);
                if horizontal {
                    a.style.wrap = WrapMode::NoWrap;
                }
                // Natural height, deliberately taller than either ancestor
                // viewport. The field's own scroll position has no excess.
                a.into_view(w, cx)
            });
            Host {
                outer,
                inner,
                editor,
                horizontal,
            }
        },
    );
    w.draw();
    w
}

fn tick(app: &mut TestApp, w: &mut TestAppWindow<Host>) {
    app.advance_clock(std::time::Duration::from_millis(30));
    app.run_until_parked();
    w.draw();
}

fn end(w: &TestAppWindow<Host>) -> usize {
    w.read(|h, cx| h.editor.read(cx).field.selection().end)
}

#[test]
fn natural_area_scrolls_its_native_ancestor_and_extends_under_a_still_pointer() {
    let mut app = TestApp::new();
    let mut w = fixture(&mut app, false, false);
    assert!(w.read(|h, _| h.outer.scroll_handle().max_offset().y > px(400.)));
    assert_eq!(w.read(|h, _| h.outer.scroll_position().y), 0.);
    w.simulate_mouse_down(point(px(12.), px(12.)), MouseButton::Left);
    w.simulate_mouse_move(point(px(50.), px(120.)));
    w.draw();
    let initial = end(&w);
    tick(&mut app, &mut w);
    // Pointer 40 px beyond the 80px ancestor. The source moves by half
    // that distance on each of its 30ms ticks, not one row/page at a time.
    assert_eq!(w.read(|h, _| h.outer.scroll_position().y), 20.);
    assert!(end(&w) > initial, "initial={initial}, end={}", end(&w));
    tick(&mut app, &mut w);
    assert_eq!(w.read(|h, _| h.outer.scroll_position().y), 40.);
    w.simulate_mouse_up(point(px(50.), px(120.)), MouseButton::Left);
    let stopped = end(&w);
    for _ in 0..4 {
        tick(&mut app, &mut w);
    }
    assert_eq!(w.read(|h, _| h.outer.scroll_position().y), 40.);
    assert_eq!(end(&w), stopped);
}

#[test]
fn nearest_scroll_view_wins_even_when_outer_can_scroll() {
    let mut app = TestApp::new();
    let mut w = fixture(&mut app, true, false);
    assert!(w.read(|h, _| h.outer.scroll_handle().max_offset().y > px(400.)));
    assert!(w.read(|h, _| h.inner.as_ref().unwrap().scroll_handle().max_offset().y > px(400.)));
    w.simulate_mouse_down(point(px(12.), px(32.)), MouseButton::Left);
    w.simulate_mouse_move(point(px(50.), px(140.)));
    w.draw();
    let initial = end(&w);
    tick(&mut app, &mut w);
    assert_eq!(
        w.read(|h, _| h.inner.as_ref().unwrap().scroll_position().y),
        20.
    );
    assert_eq!(w.read(|h, _| h.outer.scroll_position().y), 0.);
    assert!(end(&w) > initial);
    // On the exact edge the upstream timer stops (outside requires >).
    w.simulate_mouse_move(point(px(50.), px(100.)));
    w.draw();
    tick(&mut app, &mut w);
    assert_eq!(
        w.read(|h, _| h.inner.as_ref().unwrap().scroll_position().y),
        20.
    );
    w.simulate_mouse_up(point(px(50.), px(100.)), MouseButton::Left);
}

#[test]
fn outside_both_axes_moves_ancestor_by_source_half_distance() {
    let mut app = TestApp::new();
    let mut w = fixture(&mut app, false, true);
    assert!(w.read(|h, _| h.outer.scroll_handle().max_offset().x > px(300.)));
    w.simulate_mouse_down(point(px(12.), px(12.)), MouseButton::Left);
    w.simulate_mouse_move(point(px(220.), px(120.)));
    w.draw();
    let initial = end(&w);
    tick(&mut app, &mut w);
    let p = w.read(|h, _| h.outer.scroll_position());
    assert_eq!((p.x, p.y), (20., 20.));
    assert!(end(&w) > initial);
    w.simulate_mouse_up(point(px(220.), px(120.)), MouseButton::Left);
}
