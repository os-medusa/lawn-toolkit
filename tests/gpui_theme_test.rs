// SPDX-License-Identifier: BSD-3-Clause
#![cfg(feature = "gpui-test-support")]
use gpui::{TestApp, rgb};
use lawn_toolkit::ui::{self, color_id::ColorId, color_provider::ColorProvider, theme::Theme};

#[test]
fn theme_and_provider_are_native_gpui_globals() {
    let mut app = TestApp::new();
    app.update(|cx| {
        ui::init(cx);
        assert!(!Theme::current(cx).dark_mode);
        assert_eq!(
            gpui::Rgba::from(ColorProvider::current(cx).get(ColorId::Background)),
            rgb(0xf5f6fa)
        );
        Theme::set_current(Theme::dark(), cx);
        assert_eq!(Theme::generation(cx), 1);
        assert_eq!(
            gpui::Rgba::from(ColorProvider::current(cx).get(ColorId::Background)),
            rgb(0x1c1c1d)
        );
        assert_eq!(
            gpui::Rgba::from(ColorProvider::current_for_mode(false, cx).get(ColorId::Background)),
            rgb(0xf5f6fa)
        );
    });
}
