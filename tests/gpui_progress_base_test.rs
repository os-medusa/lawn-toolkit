// SPDX-License-Identifier: BSD-3-Clause
//! Progress accessibility uses Base, with the original Lawn paint as oracle.
#![cfg(feature = "gpui-test-support")]

use gpui::{
    Animation, AnimationExt, AppContext, Bounds, Context, Entity, IntoElement, ParentElement,
    Render, RenderOnce, Rgba, Styled, TestApp, Window, WindowBounds, WindowOptions, bounce, canvas,
    div, fill, point, px, size,
};
use lawn_toolkit::ui::{self, geometry::SizeF, progress::ProgressModel, theme::Theme};
use std::time::Duration;

// Test-only renderer from the pre-migration Lawn canvas. No Base semantics.
// Takes the same normalized model, colors, size, and easing as the old view.
#[derive(gpui::IntoElement)]
struct LegacyTrack {
    value: f64,
    indeterminate: bool,
    width: f64,
    phase: f32,
    track: Rgba,
    highlight: Rgba,
}
impl RenderOnce for LegacyTrack {
    fn render(self, _: &mut Window, _: &mut gpui::App) -> impl IntoElement {
        canvas(
            |_, _, _| (),
            move |b, (), win, _| {
                let mut model = ProgressModel::new();
                model.set_value(self.value);
                model.set_indeterminate(self.indeterminate);
                let sz = SizeF {
                    width: b.size.width.into(),
                    height: b.size.height.into(),
                };
                let radius = px((sz.width.min(sz.height) / 2.) as f32);
                win.paint_quad(fill(b, self.track).corner_radii(radius));
                if let Some(r) = model.fill_rect(sz, self.phase.into()) {
                    win.paint_quad(
                        fill(
                            Bounds::new(
                                b.origin + point(r.x.into(), r.y.into()),
                                size(r.width.into(), r.height.into()),
                            ),
                            self.highlight,
                        )
                        .corner_radii(radius),
                    );
                }
            },
        )
        .w(px(self.width as f32))
        .max_w_full()
        .h(px(6.))
    }
}
fn in_out_cubic(t: f32) -> f32 {
    if t < 0.5 {
        4. * t * t * t
    } else {
        1. - (-2. * t + 2.).powi(3) / 2.
    }
}
struct Legacy {
    value: f64,
    indeterminate: bool,
    width: f64,
}
impl Render for Legacy {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::current(cx);
        let track = LegacyTrack {
            value: self.value,
            indeterminate: self.indeterminate,
            width: self.width,
            phase: 0.,
            track: theme.alternate_background.into(),
            highlight: theme.highlight.into(),
        };
        if self.indeterminate {
            track
                .with_animation(
                    "progress",
                    Animation::new(Duration::from_secs(2))
                        .repeat()
                        .with_easing(bounce(in_out_cubic)),
                    |mut track, phase| {
                        track.phase = phase;
                        track
                    },
                )
                .into_any_element()
        } else {
            track.into_any_element()
        }
    }
}

struct Host<T: Render + 'static> {
    child: Entity<T>,
    parent_width: f32,
}
impl<T: Render + 'static> Render for Host<T> {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(11.)).child(
            div()
                .flex()
                .w(px(self.parent_width))
                .child(self.child.clone()),
        )
    }
}
fn frame() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(300.), px(100.)),
        ))),
        ..Default::default()
    }
}
fn make_progress(value: f64, indeterminate: bool, width: f64) -> ProgressModel {
    let mut progress = ProgressModel::new();
    progress.set_value(value);
    progress.set_indeterminate(indeterminate);
    progress.set_preferred_width(Some(width));
    progress
}

#[gpui::test]
fn progress_accessibility_projects_normalized_value_and_busy_omits_value(
    cx: &mut gpui::TestAppContext,
) {
    cx.update(ui::init);
    let (host, visual) = cx.add_window_view(|_, cx| Host {
        child: cx.new(|_| make_progress(0., false, 200.)),
        parent_width: 200.,
    });
    visual.simulate_accessibility_activation();
    for (value, busy, expected) in [
        (0., false, Some(0.)),
        (0.5, false, Some(50.)),
        (1., false, Some(100.)),
        (f64::NAN, false, Some(0.)),
        (f64::INFINITY, false, Some(100.)),
        (f64::NEG_INFINITY, false, Some(0.)),
        (0.6, true, None),
        (0.6, false, Some(60.)),
    ] {
        visual.update(|w, cx| {
            let child = host.read(cx).child.clone();
            child.update(cx, |p, cx| {
                p.set_value(value);
                p.set_indeterminate(busy);
                cx.notify();
            });
            w.draw(cx).clear(cx);
        });
        let tree = visual.update(|w, _| w.debug_a11y_tree_json().unwrap());
        let json: serde_json::Value = serde_json::from_str(&tree).unwrap();
        let nodes: Vec<_> = json["nodes"]
            .as_object()
            .unwrap()
            .values()
            .filter(|n| n["aria"]["role"] == "ProgressIndicator")
            .collect();
        assert_eq!(nodes.len(), 1, "{tree}");
        let aria = &nodes[0]["aria"];
        assert_eq!(aria["numeric_value"].as_f64(), expected, "{aria}");
        assert_eq!(aria["min_numeric_value"].as_f64(), Some(0.));
        assert_eq!(aria["max_numeric_value"].as_f64(), Some(100.));
        assert!(
            !aria["on_action"].as_array().is_some_and(|a| !a.is_empty()),
            "{aria}"
        );
    }
}

#[test]
fn progress_painted_quads_match_original_at_multiple_scales_and_animation_phases() {
    for (width, parent_width) in [(200., 250.), (120., 150.), (200., 97.), (9., 5.)] {
        for (value, busy) in [
            (0., false),
            (0.001, false),
            (0.5, false),
            (1., false),
            (0.6, true),
        ] {
            let mut app = TestApp::new();
            app.update(ui::init);
            let mut before = app.open_window_with_options(frame(), |_, cx| Host {
                child: cx.new(|_| Legacy {
                    value,
                    indeterminate: busy,
                    width,
                }),
                parent_width,
            });
            let mut after = app.open_window_with_options(frame(), |_, cx| Host {
                child: cx.new(|_| make_progress(value, busy, width)),
                parent_width,
            });
            for scale in [1., 1.5, 2.] {
                before.simulate_scale_factor_change(scale);
                after.simulate_scale_factor_change(scale);
                for elapsed in [0, 250, 250, 500, 500, 500] {
                    if !busy && elapsed != 0 {
                        continue;
                    }
                    app.advance_clock(Duration::from_millis(elapsed));
                    before.draw();
                    after.draw();
                    let b = before.update(|_, w, _| format!("{:?}", w.painted_scene().quads));
                    let a = after.update(|_, w, _| format!("{:?}", w.painted_scene().quads));
                    assert_eq!(
                        b, a,
                        "width {width} parent {parent_width} scale {scale} value {value} busy {busy} step {elapsed}"
                    );
                }
            }
        }
    }
}

#[test]
fn progress_determinate_or_reduced_motion_does_not_request_repeating_frames() {
    let mut app = TestApp::new();
    app.update(ui::init);
    let mut window = app.open_window_with_options(frame(), |_, cx| Host {
        child: cx.new(|_| make_progress(0.45, false, 200.)),
        parent_width: 250.,
    });
    window.draw();
    for _ in 0..4 {
        app.advance_clock(Duration::from_millis(100));
        assert_eq!(window.update(|_, w, cx| w.simulate_next_frame(cx)), 0);
    }
    window.update(|h, _, cx| {
        h.child.update(cx, |p, cx| {
            p.set_indeterminate(true);
            cx.notify();
        })
    });
    window.draw();
    app.advance_clock(Duration::from_millis(100));
    assert!(window.update(|_, w, cx| w.simulate_next_frame(cx)) > 0);
    app.update(|cx| cx.set_reduce_motion(true));
    window.draw();
    // One formerly queued callback may run. Rendering remains static.
    window.update(|_, w, cx| {
        w.simulate_next_frame(cx);
    });
    window.draw();
    for _ in 0..4 {
        app.advance_clock(Duration::from_millis(100));
        assert_eq!(window.update(|_, w, cx| w.simulate_next_frame(cx)), 0);
    }
}

#[cfg(all(target_os = "linux", feature = "gallery-capture"))]
#[test]
fn progress_real_offscreen_pixels_match_original() {
    use gpui::HeadlessAppContext;
    use std::sync::Arc;

    let mut cx = HeadlessAppContext::with_platform(
        gpui_platform::current_text_system(),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    cx.update(ui::init);
    let before = cx
        .open_window(size(px(300.), px(100.)), |_, cx| {
            let child = cx.new(|_| Legacy {
                value: 0.,
                indeterminate: false,
                width: 200.,
            });
            cx.new(|_| Host {
                child,
                parent_width: 250.,
            })
        })
        .unwrap();
    let after = cx
        .open_window(size(px(300.), px(100.)), |_, cx| {
            let child = cx.new(|_| make_progress(0., false, 200.));
            cx.new(|_| Host {
                child,
                parent_width: 250.,
            })
        })
        .unwrap();
    let mut comparisons = 0;
    for (width, parent_width) in [(200., 250.), (200., 97.)] {
        for scale in [1., 1.5, 2.] {
            cx.simulate_window_scale_factor_change(before.into(), scale);
            cx.simulate_window_scale_factor_change(after.into(), scale);
            for (value, busy) in [
                (0., false),
                (0.001, false),
                (0.5, false),
                (1., false),
                (0.6, true),
            ] {
                before
                    .update(&mut cx, |host, _, cx| {
                        host.parent_width = parent_width;
                        host.child.update(cx, |p, cx| {
                            p.value = value;
                            p.indeterminate = busy;
                            p.width = width;
                            cx.notify();
                        });
                        cx.notify();
                    })
                    .unwrap();
                after
                    .update(&mut cx, |host, _, cx| {
                        host.parent_width = parent_width;
                        host.child.update(cx, |p, cx| {
                            *p = make_progress(value, busy, width);
                            cx.notify();
                        });
                        cx.notify();
                    })
                    .unwrap();
                for elapsed in [0, 250, 250, 500, 1000] {
                    if !busy && elapsed != 0 {
                        continue;
                    }
                    cx.advance_clock(Duration::from_millis(elapsed));
                    for win in [before.into(), after.into()] {
                        cx.update_window(win, |_, w, cx| w.draw(cx).clear(cx))
                            .unwrap();
                    }
                    let a = cx
                        .capture_screenshot(before.into())
                        .expect("legacy native offscreen capture");
                    let b = cx
                        .capture_screenshot(after.into())
                        .expect("Base wrapped native offscreen capture");
                    assert_eq!(a.dimensions(), b.dimensions());
                    assert_eq!(
                        a.as_raw(),
                        b.as_raw(),
                        "pixel mismatch width {width} parent {parent_width} scale {scale} value {value} busy {busy} step {elapsed}"
                    );
                    comparisons += 1;
                }
            }
        }
    }
    assert_eq!(comparisons, 54);
    println!("ProgressModel native offscreen: {comparisons} pixel-identical comparisons");
}
