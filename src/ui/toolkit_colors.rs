// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause

use super::{
    color_id::ColorId,
    color_mixer::{ColorMixer, ColorRecipe, darker, lighter, with_alpha},
    geometry::Color,
    theme::Theme,
};
const WHITE: Color = Color::rgb(0xFFFFFF);
const BLACK: Color = Color::rgb(0);
const TRANSPARENT: Color = Color {
    r: 0,
    g: 0,
    b: 0,
    a: 0,
};

pub fn add_toolkit_colors(mixer: &mut ColorMixer, theme: &Theme) {
    let dark = theme.dark_mode;

    mixer.set(ColorId::Background, theme.background);
    mixer.set(ColorId::SecondBackground, theme.second_background);
    mixer.set(ColorId::AlternateBackground, theme.alternate_background);
    mixer.set(ColorId::Text, theme.text);
    mixer.set(ColorId::DisabledText, theme.disabled_text);
    mixer.set(ColorId::Highlight, theme.highlight);
    mixer.set(ColorId::HighlightedText, theme.highlighted_text);

    mixer.set(
        ColorId::DestructiveAction,
        if dark {
            Color::rgb(0xFF453A)
        } else {
            Color::rgb(0xD92D20)
        },
    );
    mixer.set(
        ColorId::Separator,
        with_alpha(ColorId::DisabledText, if dark { 0.3 } else { 0.1 }),
    );
    mixer.set(
        ColorId::HeaderSeparator,
        with_alpha(ColorId::Text, if dark { 0.12 } else { 0.08 }),
    );
    mixer.set(
        ColorId::ItemPressed,
        with_alpha(ColorId::Text, if dark { 0.05 } else { 0.1 }),
    );
    // Inactive windows keep the blur and halve the see-through instead of going opaque.
    mixer.set(
        ColorId::TranslucentWindowBackground,
        with_alpha(ColorId::Background, if dark { 0.85 } else { 0.8 }),
    );
    mixer.set(
        ColorId::TranslucentWindowBackgroundInactive,
        with_alpha(ColorId::Background, if dark { 0.92 } else { 0.9 }),
    );

    mixer.set(ColorId::ButtonBackground, ColorId::AlternateBackground);
    mixer.set(
        ColorId::ButtonBackgroundHovered,
        if dark {
            lighter(ColorId::ButtonBackground, 1.2)
        } else {
            darker(ColorId::ButtonBackground, 1.1)
        },
    );
    mixer.set(
        ColorId::ButtonBackgroundPressed,
        if dark {
            lighter(ColorId::ButtonBackground, 1.1)
        } else {
            darker(ColorId::ButtonBackground, 1.2)
        },
    );
    mixer.set(
        ColorId::ButtonFocusRing,
        with_alpha(ColorId::Highlight, 0.5),
    );

    mixer.set(ColorId::ComboBoxBackground, ColorId::AlternateBackground);
    mixer.set(
        ColorId::ComboBoxBackgroundPressed,
        if dark {
            lighter(ColorId::ComboBoxBackground, 1.1)
        } else {
            darker(ColorId::ComboBoxBackground, 1.2)
        },
    );
    mixer.set(ColorId::ComboBoxFocusBorder, ColorId::Highlight);
    mixer.set(
        ColorId::RowComboBoxHovered,
        with_alpha(ColorId::Text, if dark { 0.08 } else { 0.06 }),
    );
    mixer.set(
        ColorId::RowComboBoxOpen,
        with_alpha(ColorId::Text, if dark { 0.12 } else { 0.1 }),
    );

    mixer.set(ColorId::ToggleBackground, ColorId::SecondBackground);
    mixer.set(ColorId::ToggleBackgroundChecked, ColorId::Highlight);
    mixer.set(
        ColorId::ToggleBorder,
        with_alpha(ColorId::Text, if dark { 0.28 } else { 0.2 }),
    );
    mixer.set(
        ColorId::ToggleBorderChecked,
        darker(ColorId::Highlight, 1.12),
    );
    mixer.set(
        ColorId::ToggleFocusRing,
        with_alpha(ColorId::Highlight, 0.35),
    );
    mixer.set(ColorId::CheckBoxInnerEdge, WHITE.with_alpha(0.06));
    mixer.set(ColorId::CheckBoxInnerEdgeChecked, WHITE.with_alpha(0.18));
    mixer.set(ColorId::ToggleMark, ColorId::HighlightedText);

    mixer.set(ColorId::SwitchTrack, with_alpha(ColorId::Text, 0.2));
    mixer.set(ColorId::SwitchTrackOn, ColorId::Highlight);
    mixer.set(ColorId::SwitchHandle, WHITE);

    mixer.set(
        ColorId::SliderTrack,
        if dark {
            WHITE.with_alpha(0.3)
        } else {
            BLACK.with_alpha(0.1)
        },
    );
    mixer.set(ColorId::SliderTrackFilled, ColorId::Highlight);
    mixer.set(
        ColorId::SliderTickMark,
        if dark {
            WHITE.with_alpha(0.55)
        } else {
            BLACK.with_alpha(0.35)
        },
    );
    mixer.set(ColorId::SliderHandle, WHITE);
    mixer.set(ColorId::SliderHandlePressed, Color::rgb(0xFAFAFA));
    mixer.set(ColorId::SliderHandleBorder, BLACK.with_alpha(0.04));
    mixer.set(ColorId::SliderHandleShadow, BLACK.with_alpha(0.1));
    mixer.set(ColorId::SliderHandleShadowPressed, BLACK.with_alpha(0.15));

    mixer.set(
        ColorId::SegmentedControlTrack,
        if dark {
            WHITE.with_alpha(0.06)
        } else {
            BLACK.with_alpha(0.04)
        },
    );
    mixer.set(
        ColorId::SegmentedControlPlate,
        if dark {
            lighter(ColorId::SecondBackground, 2.0)
        } else {
            ColorRecipe::from(ColorId::SecondBackground)
        },
    );
    mixer.set(
        ColorId::SegmentedControlPlateShadow,
        BLACK.with_alpha(if dark { 0.18 } else { 0.12 }),
    );
    mixer.set(
        ColorId::SegmentedControlTextPressed,
        with_alpha(ColorId::Text, 0.5),
    );
    mixer.set(
        ColorId::SegmentedTabBackground,
        ColorId::AlternateBackground,
    );
    mixer.set(
        ColorId::SegmentedTabPlateShadow,
        if dark {
            BLACK.with_alpha(0.11)
        } else {
            TRANSPARENT
        },
    );

    mixer.set(
        ColorId::ScrollBarThumb,
        if dark {
            Color::rgb(0x8E8E8E)
        } else {
            Color::rgb(0x999999)
        },
    );
    mixer.set(
        ColorId::ScrollBarThumbDragging,
        if dark {
            Color::rgb(0x777777)
        } else {
            Color::rgb(0x808080)
        },
    );

    mixer.set(
        ColorId::TextFieldPlaceholder,
        with_alpha(ColorId::Text, 0.4),
    );
    mixer.set(
        ColorId::TextFieldFocusRing,
        with_alpha(ColorId::Highlight, 0.25),
    );

    mixer.set(
        ColorId::RoundButtonHovered,
        with_alpha(ColorId::Text, if dark { 0.12 } else { 0.11 }),
    );
    mixer.set(
        ColorId::RoundButtonPressed,
        with_alpha(ColorId::Text, if dark { 0.06 } else { 0.21 }),
    );

    mixer.set(
        ColorId::HeaderButtonTint,
        if dark { WHITE } else { Color::rgb(0x323238) },
    );

    mixer.set(
        ColorId::AlertBackground,
        if dark {
            ColorRecipe::from(Color::rgb(0x343434))
        } else {
            ColorRecipe::from(ColorId::SecondBackground)
        },
    );
    mixer.set(
        ColorId::AlertText,
        (if dark { WHITE } else { BLACK }).with_alpha(0.847),
    );
    // Flat fills with no edge: white in dark mode and black in light.
    mixer.set(
        ColorId::DialogButtonBackground,
        (if dark { WHITE } else { BLACK }).with_alpha(0.0756),
    );
    mixer.set(
        ColorId::DialogButtonBackgroundPressed,
        (if dark { WHITE } else { BLACK }).with_alpha(0.165),
    );
    mixer.set(ColorId::DialogButtonProminentText, WHITE);
    mixer.set(ColorId::DialogButtonDestructiveText, WHITE);
    mixer.set(
        ColorId::DialogButtonDestructiveBackground,
        if dark {
            Color::rgb(0xEC544C)
        } else {
            Color::rgb(0xEB4C46)
        },
    );
    mixer.set(
        ColorId::DialogButtonFocusRing,
        with_alpha(ColorId::Highlight, 0.3),
    );

    mixer.set(
        ColorId::MenuHighlight,
        with_alpha(ColorId::Highlight, if dark { 0.82 } else { 0.9 }),
    );
    mixer.set(
        ColorId::MenuSeparator,
        if dark {
            WHITE.with_alpha(0.14)
        } else {
            BLACK.with_alpha(0.1)
        },
    );
    mixer.set(ColorId::MenuDisabledText, with_alpha(ColorId::Text, 0.4));
    mixer.set(ColorId::MenuShortcutText, with_alpha(ColorId::Text, 0.5));
    // Dark glass over a bright backdrop washes out a grey chevron, so in
    // dark mode it takes the label's colour.
    mixer.set(
        ColorId::MenuArrow,
        if dark {
            ColorId::Text
        } else {
            ColorId::DisabledText
        },
    );
    mixer.set(
        ColorId::MenuArrowDisabled,
        if dark {
            ColorId::MenuDisabledText
        } else {
            ColorId::DisabledText
        },
    );
    mixer.set(
        ColorId::MenuScrollIndicator,
        if dark {
            WHITE.with_alpha(0.35)
        } else {
            BLACK.with_alpha(0.25)
        },
    );

    mixer.set(
        ColorId::WindowTabBarTrack,
        if dark {
            WHITE.with_alpha(0.06)
        } else {
            BLACK.with_alpha(0.045)
        },
    );
    // Light schemes are not always white; a translucent pill lifts off any of them.
    mixer.set(
        ColorId::WindowTabBarSelected,
        WHITE.with_alpha(if dark { 0.13 } else { 0.8 }),
    );
    // Light mode raises a white pill on a pale track; a hairline keeps its edge.
    mixer.set(
        ColorId::WindowTabBarSelectedEdge,
        if dark {
            TRANSPARENT
        } else {
            Color::from_argb(0x0F000000)
        },
    );

    mixer.set(
        ColorId::ToolTipBackground,
        with_alpha(ColorId::SecondBackground, 0.95),
    );
    mixer.set(ColorId::ToolTipShadow, BLACK.with_alpha(0.15));
    mixer.set(ColorId::ToastShadow, BLACK.with_alpha(0.14));
}
