// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    bitmap::Format,
    geometry::Color,
    icon::Icon,
    window_controls::{State, render},
};
fn close() -> State<'static> {
    State {
        artwork: "close",
        active: true,
        ..Default::default()
    }
}
#[test]
fn dark_plate_matches_upstream_edge_on_neutral_title_bar() {
    // Port of Cutefish ControlsTest, DarkWindowControlPlateEdge.
    let state = State {
        dark: true,
        ..Default::default()
    };
    let bitmap = render(&state, 2., Format::Argb32Premultiplied);
    assert_eq!(bitmap.width(), 64);
    let over = |x, y| {
        let [a, _, g, _] = bitmap.pixel(x, y).to_be_bytes();
        (f64::from(g) + 38. * (255. - f64::from(a)) / 255.).round() as i32
    };
    assert!((over(32, 9) - 38).abs() <= 2, "top outside {}", over(32, 9));
    assert!(
        (over(32, 54) - 38).abs() <= 2,
        "bottom outside {}",
        over(32, 54)
    );
    assert!((over(32, 60) - 38).abs() <= 1);
    assert!(
        over(32, 10) - over(32, 18) >= 40,
        "top gain {}",
        over(32, 10) - over(32, 18)
    );
    assert!(
        over(32, 53) - over(32, 10) >= 15,
        "bottom/top delta {}",
        over(32, 53) - over(32, 10)
    );
    assert!(over(9, 32) <= 23, "left outside {}", over(9, 32));
    assert!(over(54, 32) <= 23, "right outside {}", over(54, 32));
    assert!((over(10, 32) - over(14, 32)).abs() <= 4);
}
#[test]
fn dialog_close_uses_the_identical_plate_and_glyph_in_both_themes() {
    // Port of Cutefish ControlsTest, DialogCloseMatchesWindowCloseGlyph.
    for dark in [false, true] {
        let window = State { dark, ..close() };
        let dialog = State {
            artwork: "dialog-close",
            colored: true,
            ..window.clone()
        };
        let expected = render(&window, 2., Format::Argb32Premultiplied);
        let actual = render(&dialog, 2., Format::Argb32Premultiplied);
        assert_eq!(actual.size(), expected.size());
        assert_eq!(actual.stride(), expected.stride());
        assert_eq!(actual.bits(), expected.bits());
    }
}
#[test]
fn light_plate_has_outer_shadow_and_formats_keep_premultiplied_components() {
    let state = close();
    let light = render(&state, 2., Format::Argb32Premultiplied);
    let dark = render(
        &State {
            dark: true,
            ..state.clone()
        },
        2.,
        Format::Argb32Premultiplied,
    );
    assert!(
        light.alpha(32, 57) > 0,
        "light shadow missing outside the caster"
    );
    assert_eq!(dark.alpha(32, 60), 0);
    assert_eq!(light.alpha(0, 0), 0);
    for scale in [1., 1.25, 1.5, 2.] {
        let rgba = render(&state, scale, Format::Rgba8888Premultiplied);
        let argb = render(&state, scale, Format::Argb32Premultiplied);
        let alpha = render(&state, scale, Format::Alpha8);
        assert_eq!(rgba.width(), (32. * scale).round() as i32);
        assert_eq!(rgba.width(), rgba.height());
        assert_eq!(alpha.format(), Format::Alpha8);
        assert_eq!(rgba.format(), Format::Rgba8888Premultiplied);
        for y in 0..rgba.height() {
            for x in 0..rgba.width() {
                assert_eq!(argb.pixel(x, y), rgba.pixel(x, y));
                assert_eq!(alpha.alpha(x, y), rgba.alpha(x, y));
                let [a, r, g, b] = rgba.pixel(x, y).to_be_bytes();
                assert!(r <= a && g <= a && b <= a);
            }
        }
    }
    for scale in [0., -1., f64::NAN, 1e9] {
        assert!(render(&state, scale, Format::Argb32Premultiplied).is_null());
    }
}
#[test]
fn colored_state_and_registered_glyph_preserve_palette_and_visibility() {
    let state = State {
        colored: true,
        ..close()
    };
    let active = render(&state, 2., Format::Rgba8888Premultiplied);
    assert_eq!(active.pixel(32, 32), Color::rgb(0xee5a6a).argb());
    assert_eq!(active.alpha(32, 15), 0);
    let disabled = render(
        &State {
            enabled: false,
            ..state.clone()
        },
        2.,
        Format::Rgba8888Premultiplied,
    );
    assert!(disabled.alpha(32, 32).abs_diff(18) <= 1);
    // Unique toolkit glyph name: preserve the original registration lookup,
    // while avoiding changing normal controls for other tests.
    Icon::register_glyph("window-control-export-test", br#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14"><rect x="4" y="4" width="6" height="6" fill="white"/></svg>"#.to_vec());
    let hidden = render(
        &State {
            artwork: "export-test",
            ..state.clone()
        },
        2.,
        Format::Rgba8888Premultiplied,
    );
    let hovered = render(
        &State {
            artwork: "export-test",
            hovered: true,
            ..state.clone()
        },
        2.,
        Format::Rgba8888Premultiplied,
    );
    assert_eq!(hidden.pixel(32, 32), Color::rgb(0x3cc68a).argb());
    let [a, r, g, b] = hovered.pixel(32, 32).to_be_bytes();
    assert_eq!(a, 255);
    // Original tinted glyph: black with 60% alpha, over green.
    assert!(
        r.abs_diff(24) <= 1 && g.abs_diff(79) <= 1 && b.abs_diff(55) <= 1,
        "{r},{g},{b}"
    );
}
