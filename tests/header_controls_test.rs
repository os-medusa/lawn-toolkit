// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    color_id::ColorId,
    color_provider::ColorProvider,
    geometry::{Color, PointF, RectF},
    header_button::{HeaderButton, PlateAlphas},
    header_glyph::embedded_glyph,
    round_image_button::RoundImageButton,
    sidebar_divider::{SidebarDivider, SidebarResize},
    theme::Theme,
    window_controls::{State, ink_color, visual_rect},
};
#[test]
fn divider_resizes_in_whole_points_without_changing_owner_width() {
    let mut d = SidebarDivider::new(140., 400., 190.);
    assert_eq!(d.pointer_press(false, 1, 190.), None);
    assert_eq!(d.pointer_move(250.), None);
    d.pointer_press(true, 1, 190.);
    assert_eq!(d.pointer_move(240.49), Some(SidebarResize::Resized(240.)));
    d.set_sidebar_width(240.); // The drag keeps its initial window position.
    assert_eq!(d.pointer_move(70.), Some(SidebarResize::Resized(140.)));
    assert_eq!(d.pointer_release(420.), Some(SidebarResize::Finished(400.)));
    assert_eq!(d.sidebar_width(), 240.);
    assert_eq!(d.pointer_move(200.), None);
    assert_eq!(
        d.pointer_press(true, 2, 240.),
        Some(SidebarResize::Finished(190.))
    );
    assert_eq!(d.pointer_release(240.), None);
}
#[test]
fn round_image_plate_keeps_icon_center_and_resolves_source_state_precedence() {
    let mut b = RoundImageButton::new("folder", 32.);
    b.set_icon_margins(7.5);
    b.set_icon_offset(PointF { x: 2., y: -2. });
    assert_eq!(b.icon_size(), 17.);
    assert_eq!(b.icon_position(), PointF { x: 10., y: 6. });
    assert_eq!(
        b.plate_geometry(1.),
        RectF {
            x: 6.,
            y: 2.,
            width: 25.,
            height: 25.
        }
    );
    let provider = ColorProvider::new(&Theme::light());
    assert_eq!(b.plate(&provider).a, 0);
    b.set_highlighted(true);
    assert_eq!(
        b.plate(&provider),
        provider.get(ColorId::RoundButtonHovered)
    );
    b.set_checked(true);
    assert_eq!(
        b.plate(&provider),
        provider.get(ColorId::RoundButtonPressed)
    );
    b.set_pressed_color(Some(Color::rgb(0xff0044)));
    assert_eq!(b.plate(&provider), Color::rgb(0xff0044));
    b.set_enabled(false);
    assert_eq!(b.plate(&provider).a, 0);
}
#[test]
fn header_plate_alphas_and_pixel_parity_match_original() {
    let mut b = HeaderButton::new("menu", 32.);
    assert_eq!(b.plate_geometry(1.), (3., 26.));
    assert_eq!(b.plate_geometry(2.), (3., 26.));
    b.set_glyph("chevron-left", 17.);
    assert_eq!(b.plate_geometry(1.), (4., 25.));
    b.set_highlighted(true);
    assert_eq!(b.plate_alpha(false), 0.11);
    assert_eq!(b.plate_alpha(true), 0.12);
    b.set_checked(true);
    assert_eq!(b.plate_alpha(false), 0.21);
    assert_eq!(b.segment_alpha(), 0.08);
    b.set_plate_alphas(
        PlateAlphas {
            hovered: 0.1,
            pressed: 0.3,
        },
        PlateAlphas {
            hovered: 0.2,
            pressed: 0.4,
        },
    );
    assert_eq!(b.plate_alpha(true), 0.4);
    b.set_enabled(false);
    assert_eq!(b.plate_alpha(true), 0.);
    assert_eq!(b.segment_alpha(), 0.);
}
#[test]
fn colored_and_dialog_controls_have_distinct_artwork_rules() {
    let p = ColorProvider::new(&Theme::dark());
    let mut s = State {
        dark: true,
        artwork: "close",
        colored: true,
        active: true,
        ..Default::default()
    };
    assert!(s.is_colored());
    assert!(!s.shows_glyph());
    assert_eq!(s.colored_palette(&p).0, Color::rgb(0xee5a6a));
    s.hovered = true;
    assert!(s.shows_glyph());
    s.pressed = true;
    assert_eq!(s.colored_palette(&p).0, Color::rgb(0xbe4854));
    s.enabled = false;
    assert!(!s.shows_glyph());
    s.artwork = "dialog-close";
    assert!(!s.is_colored());
    assert!(s.shows_glyph());
    assert_eq!(
        ink_color(false, false),
        Color::rgb(0x0c0c0c).with_alpha(0.5)
    );
    let r = RectF {
        x: 0.,
        y: 0.,
        width: 22.,
        height: 22.,
    };
    let extra = visual_rect(r, &s);
    assert_eq!(
        extra,
        RectF {
            x: -4.,
            y: -2.,
            width: 30.,
            height: 29.
        }
    );
}
#[test]
fn original_artwork_and_small_chevrons_resolve_without_disk_access() {
    assert_ne!(
        embedded_glyph("chevron-left", 16.),
        embedded_glyph("chevron-left", 12.)
    );
    assert_eq!(
        embedded_glyph("chevron-left", 12.),
        embedded_glyph("chevron-left-small", 32.)
    );
    for name in [
        "window-close",
        "window-minimize",
        "window-maximize",
        "window-control-restore",
        "window-menu",
        "window-add",
        "search",
        "folder",
    ] {
        assert!(embedded_glyph(name, 16.).is_some());
    }
    assert!(embedded_glyph("no-such-glyph", 16.).is_none());
}
