// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]

use gpui::{
    Bounds, Context, IntoElement, ParentElement, Render, Styled, TestApp, TestAppWindow, Window,
    WindowBounds, WindowOptions, div, point, px, size,
};
use lawn_toolkit::ui::{
    self,
    geometry::PointF,
    label::{Elide, Label, Span, TextAlignment},
    styled_label::{Style, StyledLabel},
};

struct Host {
    label: Label,
    width: f32,
    height: f32,
}
impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().pl(px(23.)).pt(px(29.)).child(
            self.label
                .element(window, cx)
                .w(px(self.width))
                .h(px(self.height)),
        )
    }
}
fn host(app: &mut TestApp, label: Label, width: f32, height: f32) -> TestAppWindow<Host> {
    app.update(ui::init);
    let mut window = app.open_window_with_options(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: point(px(0.), px(0.)),
                size: size(px(320.), px(240.)),
            })),
            ..Default::default()
        },
        |_, _| Host {
            label,
            width,
            height,
        },
    );
    window.draw();
    window
}
fn linked(text: &str) -> Span {
    Span {
        text: text.into(),
        link: "doc".into(),
        ..Default::default()
    }
}
fn p(x: f64, y: f64) -> PointF {
    PointF { x, y }
}

#[test]
fn native_span_hit_uses_label_coordinates_and_each_alignment() {
    for alignment in [
        TextAlignment::Left,
        TextAlignment::Center,
        TextAlignment::Right,
    ] {
        let mut app = TestApp::new();
        let mut label = Label::default();
        label.set_spans(vec![
            Span {
                text: "ABCD".into(),
                ..Default::default()
            },
            linked("éø界"),
        ]);
        label.set_vertically_centered(true);
        label.set_text_alignment(alignment);
        let mut window = host(&mut app, label, 160., 70.);
        window.update(|s, w, cx| {
            let h = (s.label.ascent(w, cx) + s.label.descent(w, cx)).ceil();
            assert_eq!(s.label.line_geometry(0).unwrap().height, h);
            assert!(s.label.descent(w, cx) >= 0.);
        });
        window.read(|s, _| {
            let label = &s.label;
            assert_eq!(label.shown_text(), "ABCDéø界");
            assert_eq!(label.line_count(), 1);
            let row = label.line_geometry(0).unwrap();
            assert!((row.top - (70. - row.height) / 2.).abs() <= 1., "{row:?}");
            let left = match alignment {
                TextAlignment::Left => 0.,
                TextAlignment::Center => (160. - row.width) / 2.,
                TextAlignment::Right => 160. - row.width,
            };
            let y = row.top + row.height / 2.;
            assert_eq!(label.link_at(p(left + row.width / 8., y)), None);
            assert_eq!(label.link_at(p(left + row.width * 7. / 8., y)), Some("doc"));
            assert_eq!(label.link_at(p(left - 1., y)), None);
            assert_eq!(label.link_at(p(left + row.width + 1., y)), None);
            assert_eq!(
                label.link_at(p(left + row.width * 7. / 8., row.top - 1.)),
                None
            );
            assert_eq!(
                label.link_at(p(left + row.width * 7. / 8., row.top + row.height)),
                None
            );
            assert_eq!(label.baseline_offset(), Some(row.baseline));
            // TestApp's font backend may have no descender or no
            // ascender: a baseline at an edge is valid in that case.
            assert!(
                row.top <= row.baseline && row.baseline <= row.top + row.height + 0.001,
                "{row:?}"
            );
            assert_eq!(label.line_geometry(1), None);
        });
    }
}

#[test]
fn native_wrapped_and_hard_newline_rows_keep_utf8_offsets_and_alignment() {
    let mut app = TestApp::new();
    let mut label = Label::new("");
    label.set_spans(vec![
        Span {
            text: "a b c d e f g\n".into(),
            ..Default::default()
        },
        linked("ééé ααα βββ γγγ δδδ ζζζ"),
    ]);
    label.set_wrap(true);
    label.set_text_alignment(TextAlignment::Right);
    label.set_fixed_line_height(21.);
    label.set_baseline(35.);
    let window = host(&mut app, label, 68., 180.);
    window.read(|s, _| {
        let label = &s.label;
        let count = label.line_count();
        assert!(count > 2, "{count}");
        let first = label.line_geometry(0).unwrap();
        let last = label.line_geometry(count - 1).unwrap();
        assert!(first.top > 0.);
        assert_eq!(first.height, 21.);
        assert_eq!(last.top, first.top + (count - 1) as f64 * 21.);
        assert!(!label.is_elided());
        assert_eq!(label.shown_text(), label.text());
        assert_eq!(
            label.link_at(p(68. - first.width / 2., first.top + 5.)),
            None
        );
        assert_eq!(
            label.link_at(p(68. - last.width / 2., last.top + 5.)),
            Some("doc")
        );
        assert_eq!(label.link_at(p(68. - last.width - 1., last.top + 5.)), None);
    });
}

#[test]
fn real_native_ellipsis_reports_shown_text_and_excludes_removed_links() {
    let mut app = TestApp::new();
    let mut label = Label::new("Directory/Very Long File Name.txt");
    label.set_elide(Elide::Middle);
    let mut window = host(&mut app, label, 82., 70.);
    window.read(|s, _| {
        assert!(s.label.is_elided());
        assert!(s.label.shown_text().contains('…'));
        assert!(s.label.shown_text().ends_with(".txt") || s.label.shown_text().ends_with("txt"));
        assert_eq!(s.label.line_count(), 1);
    });
    window.update(|s, _, cx| {
        s.label
            .set_spans(vec![linked("Long linked text with many words in it")]);
        s.label.set_elide(Elide::Right);
        assert_eq!(s.label.line_count(), 0); // mutation invalidated the layout
        assert_eq!(s.label.link_at(p(1., 1.)), None);
        cx.notify();
    });
    window.draw();
    window.read(|s, _| {
        let label = &s.label;
        assert!(label.is_elided());
        assert!(label.shown_text().ends_with('…'));
        let row = label.line_geometry(0).unwrap();
        assert_eq!(label.link_at(p(2., row.top + 2.)), Some("doc"));
        assert_eq!(label.link_at(p(row.width - 1., row.top + 2.)), None);
        assert_eq!(label.clone().line_count(), 0);
    });
    window.update(|s, _, cx| {
        s.label.set_wrap(true);
        s.label.set_maximum_line_count(1);
        cx.notify();
    });
    window.draw();
    window.read(|s, _| {
        assert!(s.label.is_elided());
        assert_eq!(s.label.line_count(), 1);
        let row = s.label.line_geometry(0).unwrap();
        assert_eq!(s.label.link_at(p(2., row.top + 2.)), None);
    });
}

#[test]
fn styled_label_shadow_does_not_override_foreground_layout() {
    let mut app = TestApp::new();
    app.update(ui::init);
    struct StyledHost(StyledLabel);
    impl Render for StyledHost {
        fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.0.element(w, cx)
        }
    }
    let mut w = app.open_window(|_, _| {
        let mut label = StyledLabel::new("");
        label.label.set_spans(vec![linked("Raised")]);
        label.set_style(Style::Raised, ui::geometry::Color::rgb(0x336699));
        StyledHost(label)
    });
    w.draw();
    w.read(|s, _| {
        let row = s.0.label.line_geometry(0).unwrap();
        assert_eq!(row.top, 0.);
        assert_eq!(s.0.label.link_at(p(2., row.top + 1.)), Some("doc"));
        assert_eq!(s.0.label.shown_text(), "Raised");
    });
}
