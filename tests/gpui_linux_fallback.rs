// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
#![cfg(all(feature = "gallery-capture", target_os = "linux"))]
use lawn_toolkit::ui::font_file::FontConfiguration;
#[test]
fn real_gpui_descriptor_uses_fontconfig_for_an_uncovered_han_scalar() {
    use gpui::{Context, IntoElement, Render, TestApp, Window, div, px};
    use lawn_toolkit::ui::text_context::TextContext;
    struct Host;
    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
        }
    }
    let mut cx = TestApp::with_text_system(gpui_platform::current_text_system());
    let mut window = cx.open_window(|_, _| Host);
    window.update(|_, w, _| {
        let cfg = FontConfiguration::load().unwrap();
        let c = TextContext::new("sans-serif", "zh_TW.UTF-8");
        let base = gpui::font("DejaVu Sans");
        let id = w.text_system().resolve_font(&base);
        assert!(w.text_system().advance(id, px(15.), '龍').is_err());
        let f = c.native_fallback_for(base, "A龍", w, &cfg);
        let want = cfg
            .fallback("DejaVu Sans", false, "zh-TW")
            .unwrap()
            .typeface_for('龍')
            .unwrap()
            .family;
        assert!(
            f.fallbacks
                .as_ref()
                .is_some_and(|fs| fs.fallback_list().iter().any(|s| s == &want))
        );
        let l = w.text_system().shape_line(
            "A龍".into(),
            px(15.),
            &[gpui::TextRun {
                len: 4,
                font: f,
                ..Default::default()
            }],
            None,
        );
        assert!(l.width > px(10.));
        assert!(!l.runs.is_empty());
    })
}
