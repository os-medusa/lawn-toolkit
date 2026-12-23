// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
// Port of src/ui/theme.h and the palette constructors in theme.cpp.
use super::geometry::Color;
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub dark_mode: bool,
    pub background: Color,
    pub second_background: Color,
    pub alternate_background: Color,
    pub text: Color,
    pub disabled_text: Color,
    pub highlight: Color,
    pub highlighted_text: Color,
    pub small_radius: f64,
    pub medium_radius: f64,
    pub big_radius: f64,
    pub huge_radius: f64,
    pub window_radius: f64,
    pub small_spacing: f64,
    pub medium_spacing: f64,
    pub large_spacing: f64,
    pub font_family: String,
    pub fixed_font_family: String,
    pub font_point_size: f64,
    pub icon_theme: String,
    pub continuous_corners: bool,
    pub colored_window_controls: bool,
}
impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}
impl Theme {
    pub fn light() -> Self {
        Self {
            dark_mode: false,
            background: Color::rgb(0xF5F6FA),
            second_background: Color::rgb(0xFFFFFF),
            alternate_background: Color::rgb(0xF2F4F5),
            text: Color::rgb(0x323238),
            disabled_text: Color::rgb(0x64646E),
            highlight: accent::BLUE,
            highlighted_text: Color::rgb(0xFFFFFF),
            small_radius: 8.0,
            medium_radius: 10.0,
            big_radius: 12.0,
            huge_radius: 14.0,
            window_radius: 14.0,
            small_spacing: 6.0,
            medium_spacing: 9.0,
            large_spacing: 12.0,
            font_family: String::new(),
            fixed_font_family: String::new(),
            font_point_size: 9.0,
            icon_theme: "Cutefish".into(),
            continuous_corners: true,
            colored_window_controls: false,
        }
    }
    pub fn dark() -> Self {
        Self {
            dark_mode: true,
            background: Color::rgb(0x1C1C1D),
            second_background: Color::rgb(0x2C2C2D),
            alternate_background: Color::rgb(0x3C3C3D),
            text: Color::rgb(0xFFFFFF),
            disabled_text: Color::rgb(0x888888),
            ..Self::light()
        }
    }
    pub fn font_size(&self) -> f64 {
        self.font_point_size * 4.0 / 3.0
    }
    pub fn small_font_size(&self) -> f64 {
        (self.font_point_size - 2.0) * 4.0 / 3.0
    }
}
pub mod accent {
    use super::Color;
    pub const BLUE: Color = Color::rgb(0x1A76FF);
    pub const RED: Color = Color::rgb(0xFF5C6D);
    pub const GREEN: Color = Color::rgb(0x35BF56);
    pub const PURPLE: Color = Color::rgb(0x8266FF);
    pub const PINK: Color = Color::rgb(0xCA64AC);
    pub const ORANGE: Color = Color::rgb(0xFEA042);
    pub const GREY: Color = Color::rgb(0x4F596B);
}
