// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    color_id::ColorId,
    color_provider::ColorProvider,
    geometry::{Color, PointF, Rect, RectF},
    header_backdrop::{BLUR_MAX, Edge, HeaderBackdrop, ScrollGeometry, SourceGeometry},
    theme::Theme,
};
fn scroll(position_y: f64) -> ScrollGeometry {
    ScrollGeometry {
        position_y,
        viewport_height: 700.,
        content_height: 900.,
        has_content: true,
    }
}
fn p(x: f64, y: f64) -> PointF {
    PointF { x, y }
}
fn source() -> SourceGeometry {
    SourceGeometry {
        bounds: RectF {
            x: 0.,
            y: 0.,
            width: 900.,
            height: 52.,
        },
        view_position: p(3., 4.),
        view_origin: p(10., 20.),
        content_position: p(0., -20.),
        painter_offset: p(13., 24.),
        scale: 1.5,
        has_window: true,
        untransformed: true,
    }
}
#[test]
fn original_fade_from_the_content_side_and_explicit_no_sampler() {
    let top = HeaderBackdrop::default();
    let bottom = HeaderBackdrop::new(Edge::Bottom);
    let colors = ColorProvider::new(&Theme::light());
    assert_eq!(top.fade(scroll(0.)), 0.);
    assert!(top.plan(scroll(0.), source(), &colors).is_none());
    assert_eq!(top.fade(scroll(8.)), 0.5);
    assert_eq!(top.fade(scroll(16.)), 1.);
    assert_eq!(bottom.fade(scroll(200.)), 0.);
    assert_eq!(bottom.fade(scroll(192.)), 0.5);
    assert_eq!(bottom.fade(scroll(184.)), 1.);
    assert!(top.native_support(scroll(0.)).is_ok());
    assert!(top.native_support(scroll(8.)).is_err());
    let none = ScrollGeometry {
        has_content: false,
        ..scroll(8.)
    };
    assert!(top.native_support(none).is_ok());
    assert!(top.plan(none, source(), &colors).is_none());
}
#[test]
fn padded_source_region_mip_levels_hairline_and_damage_match_cutefish() {
    let theme = Theme::light();
    let colors = ColorProvider::new(&theme);
    let top = HeaderBackdrop::default();
    let bottom = HeaderBackdrop::new(Edge::Bottom);
    let t = top.plan(scroll(8.), source(), &colors).unwrap();
    let b = bottom.plan(scroll(192.), source(), &colors).unwrap();
    assert_eq!(t.source_size, (1350, 126));
    assert_eq!(b.source_size, t.source_size);
    assert_eq!(t.item_sizes, [(684, 72), (342, 36), (171, 18), (86, 9)]);
    assert_eq!(t.blur_max, BLUR_MAX);
    assert_eq!(t.opacity, 0.5);
    assert_eq!((t.first_row, t.last_row), (0, 78));
    assert_eq!((b.first_row, b.last_row), (48, 126));
    assert_eq!(t.device_origin, p(20., 36.));
    assert_eq!(b.device_origin, p(20., -12.));
    assert_eq!(t.source_translation, p(-3., -4.));
    assert_eq!(b.source_translation, p(-3., 28.));
    assert_eq!(
        t.damage_watch_rect,
        Some(Rect {
            x: 18,
            y: 35,
            width: 1353,
            height: 128
        })
    );
    assert_eq!(
        b.damage_watch_rect,
        Some(Rect {
            x: 18,
            y: -13,
            width: 1353,
            height: 128
        })
    );
    let line = t.separator.unwrap();
    assert_eq!(line.rect.height, 1. / 1.5);
    assert!((line.rect.y + line.rect.height - 52.).abs() < 1e-6);
    assert_eq!(
        line.color,
        colors
            .get(ColorId::HeaderSeparator)
            .with_alpha(f64::from(colors.get(ColorId::HeaderSeparator).a) / 255. * 0.75)
    );
    assert_eq!(b.separator.unwrap().rect.y, 0.);
    assert_eq!(t.base_color, theme.background);
    assert_eq!(t.tint_color, theme.second_background.with_alpha(0.72));
}
#[test]
fn cache_key_tracks_source_revision_geometry_and_theme_colors_resolve_again() {
    let light = ColorProvider::new(&Theme::light());
    let dark = ColorProvider::new(&Theme::dark());
    let mut bar = HeaderBackdrop::default();
    let first = bar.plan(scroll(20.), source(), &light).unwrap();
    let key = first.cache_key(5, 10).unwrap();
    assert_ne!(first.cache_key(5, 11).unwrap(), key);
    assert_ne!(first.cache_key(8, 10).unwrap(), key);
    let second = bar
        .plan(
            scroll(21.),
            SourceGeometry {
                content_position: p(0., -21.),
                ..source()
            },
            &light,
        )
        .unwrap();
    assert_ne!(second.cache_key(5, 10).unwrap(), key);
    let third = bar.plan(scroll(20.), source(), &dark).unwrap();
    assert_ne!(third.tint_color, first.tint_color);
    let transformed = bar
        .plan(
            scroll(20.),
            SourceGeometry {
                untransformed: false,
                ..source()
            },
            &dark,
        )
        .unwrap();
    assert!(transformed.cache_key(5, 10).is_none());
    bar.set_tint_color(Some(Color::rgb(0x123456).into()));
    bar.set_base_color(Some(Color::rgb(0xFFFFFF).into()));
    bar.set_separator_visible(false);
    let custom = bar.plan(scroll(20.), source(), &dark).unwrap();
    assert_eq!(custom.tint_color, Color::rgb(0x123456).with_alpha(0.72));
    assert_eq!(custom.base_color, Color::rgb(0xFFFFFF));
    assert!(custom.separator.is_none());
}
