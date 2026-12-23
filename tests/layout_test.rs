// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    geometry::{Margins, RectF, SizeF},
    layout::{Alignment, BoxLayout, Cell, Grid, LayoutHints as H},
};
fn rect(x: f64, y: f64, width: f64, height: f64) -> Option<RectF> {
    Some(RectF {
        x,
        y,
        width,
        height,
    })
}
fn sz(width: f64, height: f64) -> SizeF {
    SizeF { width, height }
}
fn item(w: f64, h: f64, hints: H) -> Cell {
    Cell::item(sz(w, h), hints)
}
#[test]
fn column_stacks_preferred_and_margins() {
    let mut l = BoxLayout::column();
    l.spacing = 5.;
    l.margins = Margins::all(10.);
    for (w, h) in [(50., 10.), (60., 20.), (70., 30.)] {
        l.add(item(w, h, H::default()));
    }
    assert_eq!(l.size_hint(), sz(90., 90.));
    assert_eq!(
        l.layout(sz(200., 200.)),
        [
            rect(10., 10., 50., 10.),
            rect(10., 25., 60., 20.),
            rect(10., 50., 70., 30.)
        ]
    );
}
#[test]
fn column_shares_leftover_by_stretch() {
    let mut l = BoxLayout::column();
    l.add(item(10., 20., H::default()));
    l.add(item(
        10.,
        0.,
        H {
            fill_width: true,
            fill_height: true,
            ..Default::default()
        },
    ));
    l.add(item(
        10.,
        0.,
        H {
            fill_height: true,
            stretch: 2.,
            ..Default::default()
        },
    ));
    assert_eq!(
        l.layout(sz(100., 110.)),
        [
            rect(0., 0., 10., 20.),
            rect(0., 20., 100., 30.),
            rect(0., 50., 10., 60.)
        ]
    );
}
#[test]
fn row_centres_across_and_end_and_stretch() {
    let mut l = BoxLayout::row();
    l.spacing = 4.;
    l.add(item(20., 10., H::default()));
    l.add(item(30., 30., H::default()));
    l.add_stretch(1.);
    l.add(item(
        10.,
        10.,
        H {
            alignment: Alignment::End,
            ..Default::default()
        },
    ));
    assert_eq!(
        l.layout(sz(100., 50.)),
        [
            rect(0., 20., 20., 10.),
            rect(24., 10., 30., 30.),
            rect(58., 25., 28., 0.),
            rect(90., 40., 10., 10.)
        ]
    );
}
#[test]
fn hidden_children_take_no_space_and_wrapping_uses_child_width() {
    let mut l = BoxLayout::column();
    l.spacing = 10.;
    let mut c = item(10., 10., H::default());
    c.visible = false;
    l.add(item(10., 10., H::default()));
    l.add(c);
    l.add(item(10., 10., H::default()));
    assert_eq!(l.layout(sz(100., 100.))[2], rect(0., 20., 10., 10.));
    let mut l = BoxLayout::column();
    l.add(
        item(
            500.,
            18.,
            H {
                fill_width: true,
                ..Default::default()
            },
        )
        .with_height_for_width(|w| 18. * (500. / w).ceil()),
    );
    assert_eq!(l.height_for_width(600.), 18.);
    assert_eq!(l.height_for_width(120.), 90.);
}
#[test]
fn grid_tracks_keep_widest_visible_and_evenly_split_free_space() {
    let mut l = Grid::new(2);
    l.column_spacing = 10.;
    l.row_spacing = 5.;
    l.add(item(40., 10., H::default()));
    l.add(item(
        20.,
        20.,
        H {
            fill_width: true,
            ..Default::default()
        },
    ));
    l.add(item(60., 30., H::default()));
    l.add(item(10., 10., Default::default()));
    assert_eq!(
        l.layout(sz(200., 100.)),
        [
            rect(0., 5., 40., 10.),
            rect(70., 0., 130., 20.),
            rect(0., 25., 60., 30.),
            rect(70., 35., 10., 10.)
        ]
    );
}
