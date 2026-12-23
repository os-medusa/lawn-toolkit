// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
use lawn_toolkit::ui::{
    color_id::ColorId,
    color_mixer::{ColorMixerFunction, ColorRecipe},
    color_provider::ColorProvider,
    geometry::Color,
    theme::Theme,
};
fn expect_near(actual: Color, expected: Color) {
    assert!(actual.r.abs_diff(expected.r) <= 1);
    assert!(actual.g.abs_diff(expected.g) <= 1);
    assert!(actual.b.abs_diff(expected.b) <= 1);
    assert_eq!(actual.a, expected.a);
}
#[test]
fn darker_divides_the_value() {
    expect_near(Color::rgb(0xF2F4F5).darker(1.1), Color::rgb(0xDCDEDF));
    expect_near(Color::rgb(0xF2F4F5).darker(1.2), Color::rgb(0xCACBCC));
    expect_near(Color::rgb(0x3385FF).darker(2.0), Color::rgb(0x1A4380));
}
#[test]
fn lighter_multiplies_the_value_then_whitens() {
    expect_near(Color::rgb(0x3C3C3D).lighter(1.2), Color::rgb(0x484849));
    let light = Color::rgb(0x3385FF).lighter(1.5);
    assert_eq!(light.b, 255);
    assert!(light.r > 0x33);
}
#[test]
fn keeps_alpha() {
    assert_eq!(Color::rgb(0x808080).with_alpha(0.5).darker(1.5).a, 128);
}
#[test]
fn later_mixer_overrides_followed_references() {
    let color = Color::rgb(0x123456);
    let mixers: Vec<ColorMixerFunction> = vec![Box::new(move |mixer, _| {
        mixer.set(ColorId::AlternateBackground, color);
        mixer.set(1024u16, ColorRecipe::reference(ColorId::ButtonBackground));
    })];
    let provider = ColorProvider::with_mixers(&Theme::light(), &mixers);
    assert_eq!(provider.get(ColorId::ButtonBackground), color);
    assert_eq!(provider.get(1024u16), color);
}
#[test]
fn alternate_mode_uses_original_accent() {
    let theme = Theme {
        highlight: Color::rgb(0x112233),
        ..Theme::light()
    };
    let provider = ColorProvider::for_mode(&theme, true, &[]);
    assert_eq!(provider.get(ColorId::Background), Theme::dark().background);
    assert_eq!(provider.get(ColorId::Highlight), theme.highlight);
}
#[test]
fn missing_and_cyclic_colors_are_magenta() {
    let mixers: Vec<ColorMixerFunction> = vec![Box::new(|mixer, _| {
        mixer.set(1024u16, ColorRecipe::reference(1024u16));
    })];
    let provider = ColorProvider::with_mixers(&Theme::light(), &mixers);
    assert_eq!(provider.get(1024u16), Color::rgb(0xFF00FF));
    assert_eq!(provider.get(1025u16), Color::rgb(0xFF00FF));
}

#[test]
fn all_upstream_recipes_match_exactly() {
    let expected: Vec<_> = include_str!("data/upstream_palette.argb")
        .lines()
        .map(|line| u32::from_str_radix(line, 16).unwrap())
        .collect();
    let actual: Vec<_> = [Theme::light(), Theme::dark()]
        .iter()
        .flat_map(|theme| {
            let provider = ColorProvider::new(theme);
            (0..ColorId::ToolkitEnd as u16)
                .map(|id| provider.get(id).argb())
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(actual, expected);
}

#[cfg(feature = "gpui-fast")]
#[test]
fn gpui_conversion_preserves_all_channels() {
    let color = Color::from_argb(0x80123456);
    let native: gpui::Rgba = color.into();
    assert_eq!(native, gpui::rgba(0x12345680));
}
