// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Reference geometries in tests/cell_layout_test.cpp.
use lawn_toolkit::ui::{
    cell_layout::{Alignment as A, Cell, CellLayout as L, LayoutHints as H, centered_start},
    geometry::{Margins, RectF, SizeF},
};
fn sz(w: f64, h: f64) -> SizeF {
    SizeF {
        width: w,
        height: h,
    }
}
fn r(x: f64, y: f64, w: f64, h: f64) -> RectF {
    RectF {
        x,
        y,
        width: w,
        height: h,
    }
}
fn item(w: f64, h: f64, hints: H) -> Cell {
    Cell::item(sz(w, h), hints)
}
fn f() -> H {
    H {
        fill_width: true,
        ..H::default()
    }
}
fn expect(l: &L, s: SizeF, rs: &[RectF]) {
    assert_eq!(l.layout(s), rs.iter().map(|r| Some(*r)).collect::<Vec<_>>());
}
#[test]
fn preferred_rounding_and_proportional_surplus() {
    let mut l = L::row();
    l.add(item(50.4, 17.2, H::default()));
    l.add(item(30.6, 21.5, f()));
    l.add(item(12., 10., f()));
    expect(
        &l,
        sz(300., 44.),
        &[
            r(0., 13., 51., 18.),
            r(56., 11., 172., 22.),
            r(233., 17., 67., 10.),
        ],
    );
    assert_eq!(l.size_hint(), sz(104., 22.));
}
#[test]
fn row_even_fixed_items_spread_but_keep_size() {
    let mut l = L::row();
    l.add(item(50.4, 17., H::default()));
    l.add(item(80., 17., H::default()));
    expect(
        &l,
        sz(300., 30.),
        &[r(0., 7., 51., 17.), r(120., 7., 80., 17.)],
    );
}
#[test]
fn narrow_row_shrinks_above_minimum() {
    let mut l = L::row();
    l.add(item(
        80.,
        17.,
        H {
            minimum_width: 20.,
            ..f()
        },
    ));
    l.add(item(60., 17., f()));
    expect(
        &l,
        sz(100., 30.),
        &[r(0., 7., 58., 17.), r(63., 7., 37., 17.)],
    );
}
#[test]
fn column_aligns_with_margins_and_caps() {
    let mut l = L::column();
    l.set_spacing(7.);
    l.add(item(
        50.5,
        20.3,
        H {
            horizontal_alignment: A::End,
            ..Default::default()
        },
    ));
    l.add(item(
        40.,
        15.5,
        H {
            margins: Margins {
                left: 4.,
                top: 3.,
                ..Default::default()
            },
            ..f()
        },
    ));
    l.add(item(
        30.,
        10.,
        H {
            fill_height: true,
            maximum_height: 40.,
            horizontal_alignment: A::Center,
            ..Default::default()
        },
    ));
    l.add(item(
        30.,
        10.,
        H {
            fill_height: true,
            ..Default::default()
        },
    ));
    expect(
        &l,
        sz(200., 150.),
        &[
            r(149., 0., 51., 21.),
            r(4., 31., 196., 16.),
            r(85., 54., 30., 40.),
            r(0., 101., 30., 49.),
        ],
    );
    assert_eq!(l.size_hint(), sz(51., 81.));
}
#[test]
fn grid_shares_tracks_and_skips_hidden() {
    let mut l = L::grid(2);
    l.row_spacing = 4.;
    l.column_spacing = 12.;
    l.add(item(60.2, 17., H::default()));
    l.add(item(100., 32., f()));
    l.add(item(90.5, 17., H::default()));
    l.add(item(
        40.,
        20.,
        H {
            vertical_alignment: A::End,
            ..Default::default()
        },
    ));
    expect(
        &l,
        sz(250., 100.),
        &[
            r(0., 21., 61., 17.),
            r(103., 14., 147., 32.),
            r(0., 73., 91., 17.),
            r(103., 80., 40., 20.),
        ],
    );
    assert_eq!(l.size_hint(), sz(203., 56.));
    l.children[1].visible = false;
    assert!(l.layout(sz(250., 100.))[1].is_none());
}
#[test]
fn nested_rows_and_columns_obey_child_extents() {
    let mut l = L::row();
    let mut fixed = L::column();
    fixed.add(item(40.5, 20., H::default()));
    fixed.add(item(70., 20., H::default()));
    let mut cap = L::column();
    cap.add(item(
        30.,
        10.,
        H {
            maximum_width: 90.,
            ..f()
        },
    ));
    l.add(Cell::nested(fixed, H::default()));
    l.add(Cell::nested(cap, H::default()));
    l.add(item(20., 10., f()));
    expect(
        &l,
        sz(300., 60.),
        &[
            r(0., 8., 70., 45.),
            r(75., 25., 90., 10.),
            r(170., 25., 130., 10.),
        ],
    );
    let mut l = L::row();
    let mut inner = L::row();
    inner.add(item(
        80.,
        10.,
        H {
            minimum_width: 50.,
            ..f()
        },
    ));
    inner.add(item(40., 10., H::default()));
    expect(
        &inner,
        sz(104., 10.),
        &[r(0., 0., 59., 10.), r(64., 0., 40., 10.)],
    );
    l.add(Cell::nested(inner, H::default()));
    l.add(item(60., 10., f()));
    expect(
        &l,
        sz(120., 30.),
        &[r(0., 10., 104., 10.), r(109., 10., 11., 10.)],
    );
}
#[test]
fn padded_column_and_baseline_centres() {
    let mut l = L::column();
    l.set_spacing(6.);
    l.padding = Margins {
        left: 10.5,
        right: 10.5,
        top: 7.25,
        bottom: 7.25,
    };
    l.add(item(50.4, 17.2, f()));
    l.add(item(
        40.6,
        20.,
        H {
            horizontal_alignment: A::Center,
            ..Default::default()
        },
    ));
    l.add(item(
        30.,
        10.,
        H {
            fill_height: true,
            ..Default::default()
        },
    ));
    expect(
        &l,
        sz(260., 120.),
        &[
            r(10.5, 7.25, 239., 18.),
            r(109.5, 31.25, 41., 20.),
            r(10.5, 57.25, 30., 56.),
        ],
    );
    assert_eq!(l.size_hint(), sz(72., 74.5));
    assert_eq!(l.height_for_width(260.), 74.5);
    assert_eq!(centered_start(44., 17.), 13.);
    assert_eq!(centered_start(45., 17.), 14.);
    assert_eq!(centered_start(30., 15.5), 7.);
}
#[test]
fn implicit_and_height_for_width_precede_fallback() {
    let mut l = L::row();
    l.add(item(
        80.,
        34.7,
        H {
            fallback_height: 40.,
            ..Default::default()
        },
    ));
    l.add(item(
        0.,
        0.,
        H {
            fallback_width: 1.,
            fallback_height: 1.,
            ..Default::default()
        },
    ));
    l.add(item(30., 17., H::default()));
    assert_eq!(l.size_hint(), sz(121., 35.));
    let mut l = L::column();
    l.add(item(80., 20., f()).with_height_for_width(|w| if w < 100. { 40. } else { 20. }));
    assert_eq!(l.height_for_width(120.), 20.);
    assert_eq!(l.height_for_width(80.), 40.);
}
#[cfg(feature = "gpui-test-support")]
#[test]
fn gpui_child_receives_pointer_only_at_its_solved_position() {
    use gpui::{
        Bounds, MouseButton, TestApp, WindowBounds, WindowOptions, div, point, prelude::*, px, size,
    };
    use std::{cell::Cell as Counter, rc::Rc};
    let mut app = TestApp::new();
    let n = Rc::new(Counter::new(0));
    let seen = n.clone();
    let mut win = app.open_window_with_options(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(0.), px(0.)),
                size(px(300.), px(30.)),
            ))),
            ..Default::default()
        },
        move |_, _| {
            let mut l = L::row();
            l.add(item(50.4, 17., H::default()));
            l.add(item(80., 17., H::default()).with_view(move |_, _| {
                let seen = seen.clone();
                div()
                    .id("placed-child")
                    .size_full()
                    .on_click(move |_, _, _| seen.set(seen.get() + 1))
            }));
            l
        },
    );
    win.draw();
    for x in [119., 125., 202.] {
        let p = point(px(x), px(14.));
        win.simulate_mouse_move(p);
        win.draw();
        win.simulate_click(p, MouseButton::Left);
    }
    assert_eq!(n.get(), 1);
}
