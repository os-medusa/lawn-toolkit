// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{
    Bounds, Context, IntoElement, ParentElement, Render, Styled, TestApp, Window, WindowBounds,
    WindowOptions, div, point, px, size,
};
use lawn_toolkit::ui::{
    self,
    sparkline::{MAX_SAMPLES, Sparkline, SparklineError},
};
use std::time::Duration;

struct Chart;
impl Render for Chart {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(10.)).child(
            Sparkline::new(
                "cpu-chart",
                "CPU, current 50 percent, missing third sample",
                vec![Some(0.), Some(100.), None, Some(50.), Some(50.)],
                [0., 100.],
            )
            .unwrap(),
        )
    }
}

#[test]
fn sparkline_rejects_nonfinite_out_of_range_or_oversized_input() {
    let make = |samples, range| Sparkline::new("chart", "summary", samples, range).err();
    assert_eq!(make(vec![], [2., 2.]), Some(SparklineError::InvalidRange));
    assert_eq!(
        make(vec![], [-f64::MAX, f64::MAX]),
        Some(SparklineError::InvalidRange)
    );
    assert_eq!(
        make(vec![Some(f64::NAN)], [0., 1.]),
        Some(SparklineError::InvalidSample)
    );
    assert_eq!(
        make(vec![Some(2.)], [0., 1.]),
        Some(SparklineError::InvalidSample)
    );
    assert_eq!(
        make(vec![None; MAX_SAMPLES + 1], [0., 1.]),
        Some(SparklineError::TooManySamples)
    );
    assert_eq!(make(vec![None, Some(0.), Some(1.)], [0., 1.]), None);
    assert_eq!(
        Sparkline::new("empty", " ", vec![], [0., 1.]).err(),
        Some(SparklineError::EmptySummary)
    );
}
#[test]
fn sparkline_is_passive_and_requests_no_idle_frames() {
    let mut app = TestApp::new();
    app.update(ui::init);
    let mut w = app.open_window_with_options(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(0.), px(0.)),
                size(px(220.), px(80.)),
            ))),
            ..Default::default()
        },
        |_, _| Chart,
    );
    w.draw();
    app.run_until_parked();
    w.draw();
    for _ in 0..4 {
        app.advance_clock(Duration::from_millis(500));
        assert_eq!(w.update(|_, w, cx| w.simulate_next_frame(cx)), 0);
    }
}
#[gpui::test]
fn sparkline_exposes_single_named_image(cx: &mut gpui::TestAppContext) {
    cx.update(ui::init);
    let (_view, v) = cx.add_window_view(|_, _| Chart);
    v.simulate_accessibility_activation();
    v.update(|w, cx| w.draw(cx).clear(cx));
    let s = v.update(|w, _| w.debug_a11y_tree_json().unwrap());
    let tree: serde_json::Value = serde_json::from_str(&s).unwrap();
    let nodes = tree["nodes"].as_object().unwrap();
    assert_eq!(
        nodes
            .values()
            .filter(|n| n["aria"]["role"] == "Image")
            .count(),
        1
    );
    assert!(
        nodes
            .values()
            .any(|n| n["aria"]["label"] == "CPU, current 50 percent, missing third sample"),
        "{s}"
    );
}

#[cfg(all(target_os = "linux", feature = "gallery-capture"))]
#[test]
fn sparkline_actual_gpu_preserves_missing_gap_at_all_scales() {
    use gpui::{AppContext, HeadlessAppContext};
    use lawn_toolkit::ui::theme::Theme;
    use std::sync::Arc;
    let mut cx = HeadlessAppContext::with_platform(
        gpui_platform::current_text_system(),
        Arc::new(()),
        gpui_platform::current_headless_renderer,
    );
    cx.update(ui::init);
    struct Cases;
    impl Render for Cases {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .p(px(10.))
                .flex()
                .flex_col()
                .child(
                    Sparkline::new(
                        "gapped",
                        "Missing sample",
                        vec![Some(0.), Some(100.), None, Some(50.), Some(50.)],
                        [0., 100.],
                    )
                    .unwrap(),
                )
                .child(
                    Sparkline::new("single", "One observation", vec![Some(50.)], [0., 100.])
                        .unwrap(),
                )
                .child(
                    Sparkline::new("missing", "No observations", vec![None, None], [0., 100.])
                        .unwrap(),
                )
        }
    }
    let win = cx
        .open_window(size(px(220.), px(160.)), |_, cx| cx.new(|_| Cases))
        .unwrap();
    for (dark, theme) in [(false, Theme::light()), (true, Theme::dark())] {
        cx.update(|cx| Theme::set_current(theme, cx));
        for scale in [1., 1.5, 2.] {
            cx.simulate_window_scale_factor_change(win.into(), scale);
            cx.update_window(win.into(), |_, w, cx| w.draw(cx).clear(cx))
                .unwrap();
            let img = cx.capture_screenshot(win.into()).unwrap();
            let accent = |x: u32, y: u32| {
                let p = img.get_pixel(x, y);
                p[2] > p[0].saturating_add(30) && p[2] > p[1].saturating_add(30) && p[3] > 0
            };
            let count_region = |left: f32, right: f32, top: f32, bottom: f32| {
                ((left * scale).ceil() as u32..(right * scale).floor() as u32)
                    .map(|x| {
                        ((top * scale) as u32..(bottom * scale) as u32)
                            .filter(|&y| accent(x, y))
                            .count()
                    })
                    .sum::<usize>()
            };
            assert!(count_region(15., 58., 10., 54.) > 0, "left stroke absent");
            assert_eq!(
                count_region(85., 135., 10., 54.),
                0,
                "missing data was bridged"
            );
            assert!(
                count_region(160., 205., 10., 54.) > 0,
                "right stroke absent"
            );
            assert!(
                count_region(106., 114., 54., 98.) > 0,
                "isolated sample absent"
            );
            assert_eq!(
                count_region(10., 100., 54., 98.) + count_region(120., 210., 54., 98.),
                0,
                "isolated sample became a line"
            );
            assert_eq!(
                count_region(10., 210., 98., 142.),
                0,
                "missing history rendered as data"
            );
            if let Some(dir) = std::env::var_os("LAWN_SPARKLINE_SCREENSHOT_DIR") {
                img.save(
                    std::path::PathBuf::from(dir).join(format!("sparkline-dark{dark}-{scale}.png")),
                )
                .unwrap();
            }
        }
    }
    println!("Sparkline: 6 actual offscreen renders, gaps, isolated and empty series verified");
}
