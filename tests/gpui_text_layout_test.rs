// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{Context, IntoElement, Render, TestApp, Window, canvas, point, prelude::Styled, px};
use lawn_toolkit::ui::{
    self,
    geometry::Color,
    text_layout::{FontSpec, TextFormatRange, TextLayout, Wrap},
};
use std::{cell::RefCell, rc::Rc};
struct Host(Rc<RefCell<TextLayout>>);
impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let source = self.0.clone();
        canvas(
            move |b, w, _| {
                let mut l = source.borrow_mut();
                l.begin_layout(w);
                let mut y = px(0.);
                while let Some(i) = l.create_line(b.size.width, point(px(0.), y), w) {
                    let line = l.line_at(i).unwrap();
                    y += line.ascent + line.descent;
                }
                l.end_layout();
                source.clone()
            },
            |b, l, w, cx| l.borrow().draw(b.origin, w, cx),
        )
        .w(px(150.))
        .h(px(100.))
    }
}
#[test]
fn real_gpui_shaping_tabstops_and_repositioned_lines() {
    let mut app = TestApp::new();
    app.update(ui::init);
    let layout = Rc::new(RefCell::new(TextLayout::new(
        "a\tb long words for wrapping",
        FontSpec::default(),
    )));
    layout.borrow_mut().set_tab_stop_distance(px(40.));
    layout.borrow_mut().set_wrap(Wrap::WordOrAnywhere);
    let content = layout.clone();
    let mut win = app.open_window(|_, _| Host(content));
    win.draw();
    win.update(|_, w, _| {
        let mut l = layout.borrow_mut();
        l.begin_layout(w);
        assert_eq!(l.line_count(), 0);
        assert_eq!(l.maximum_width(), px(0.));
        assert_eq!(l.create_line(px(64.), point(px(0.), px(0.)), w), Some(0));
        assert_eq!(l.cursor_to_x(0, 2), Some(px(40.)));
        assert_eq!(l.x_to_cursor(0, px(39.)), Some(2));
        l.begin_layout(w);
        assert_eq!(l.create_line(px(64.), point(px(12.), px(17.)), w), Some(0));
        assert_eq!(l.cursor_to_x(0, 2), Some(px(52.)));
        assert_eq!(l.create_line(px(120.), point(px(7.), px(48.)), w), Some(1));
        l.end_layout();
        assert_eq!(l.line_at(1).unwrap().width, px(120.));
        assert_eq!(l.line_for_text_position(usize::MAX), Some(1));
    });
}
#[test]
fn native_grapheme_carets_and_format_runs_are_drawable() {
    let mut app = TestApp::new();
    app.update(ui::init);
    let mut t = TextLayout::new("e\u{301}t", FontSpec::default());
    t.set_formats(vec![
        TextFormatRange {
            start: 0,
            length: 3,
            color: Some(Color::rgb(0xff0000)),
            ..Default::default()
        },
        TextFormatRange {
            start: 3,
            length: 1,
            color: Some(Color::rgb(0x00ff00)),
            bold: true,
            underline: true,
            ..Default::default()
        },
    ]);
    let l = Rc::new(RefCell::new(t));
    let child = l.clone();
    let mut w = app.open_window(|_, _| Host(child));
    w.draw();
    assert_eq!(l.borrow().line_count(), 1);
    assert_eq!(l.borrow().cursor_to_x(0, 1), l.borrow().cursor_to_x(0, 3));
    assert!(l.borrow().maximum_width() > px(0.));
}
#[test]
fn original_letter_spacing_adds_to_each_native_glyph_and_empty_text_has_one_line() {
    let mut t = TestApp::new();
    t.update(ui::init);
    let para = Rc::new(RefCell::new(TextLayout::new("", FontSpec::default())));
    let child = para.clone();
    let mut win = t.open_window(|_, _| Host(child));
    win.draw();
    win.update(|_, w, _| {
        let mut l = para.borrow_mut();
        assert_eq!(l.line_count(), 1);
        assert_eq!(l.maximum_width(), px(0.));
        l.set_text("abc");
        l.begin_layout(w);
        l.create_line(px(1000.), point(px(0.), px(0.)), w);
        let w0 = l.maximum_width();
        l.set_letter_spacing(0.5);
        l.begin_layout(w);
        l.create_line(px(1000.), point(px(0.), px(0.)), w);
        assert!((l.maximum_width() - w0 - px(19.5)).abs() < px(0.001)); // 3 glyphs × 13 px × 0.5 em
    });
}
