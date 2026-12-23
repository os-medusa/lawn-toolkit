// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Built-in monochrome SVG glyphs and freedesktop theme artwork.
use super::{color_mixer::ColorRecipe, geometry::SizeF, icon_theme_lookup::IconThemeLookup};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, LazyLock, Mutex},
};
static THEMES: LazyLock<Mutex<HashMap<String, Arc<IconThemeLookup>>>> =
    LazyLock::new(Mutex::default);
static GLYPHS: LazyLock<Mutex<HashMap<String, Arc<[u8]>>>> = LazyLock::new(Mutex::default);
/// Resolve application-supplied SVG first, then the bundled glyph for the logical size.
pub fn with_glyph_data<R>(
    name: &str,
    logical_size: f64,
    make: impl FnOnce(&[u8]) -> R,
) -> Option<R> {
    let custom = GLYPHS.lock().unwrap().get(name).cloned();
    custom
        .as_deref()
        .or_else(|| super::header_glyph::embedded_glyph(name, logical_size))
        .map(make)
}
pub fn theme_icon_path(theme: &str, name: &str, size: i32, scale: f64) -> Option<PathBuf> {
    let lookup = THEMES
        .lock()
        .unwrap()
        .entry(theme.into())
        .or_insert_with(|| Arc::new(IconThemeLookup::new(theme)))
        .clone();
    lookup.lookup(name, size, scale)
}
pub fn reload_theme_icons() {
    THEMES.lock().unwrap().clear();
}
#[derive(Clone)]
pub struct Icon {
    name: String,
    size: f64,
    color: Option<ColorRecipe>,
    enabled: bool,
}
impl Icon {
    pub fn new(name: impl Into<String>, size: f64) -> Self {
        Self {
            name: name.into(),
            size,
            color: None,
            enabled: true,
        }
    }
    pub fn register_glyph(name: impl Into<String>, svg: impl Into<Vec<u8>>) {
        GLYPHS
            .lock()
            .unwrap()
            .insert(name.into(), Arc::from(svg.into()));
    }
    pub fn icon_name(&self) -> &str {
        &self.name
    }
    pub fn set_icon_name(&mut self, name: impl Into<String>) {
        self.name = name.into();
    }
    pub fn set_color(&mut self, color: Option<ColorRecipe>) {
        self.color = color;
    }
    pub fn set_size(&mut self, size: f64) {
        self.size = size;
    }
    pub fn set_enabled(&mut self, e: bool) {
        self.enabled = e;
    }
    pub fn size_hint(&self) -> SizeF {
        SizeF {
            width: self.size,
            height: self.size,
        }
    }
    #[cfg(feature = "gpui-fast")]
    pub fn element(&self, cx: &gpui::App) -> gpui::AnyElement {
        use super::{color_provider::ColorProvider, theme::Theme};
        use gpui::{div, prelude::*, px, svg};
        let theme = Theme::current(cx);
        let color = if !self.enabled {
            theme.disabled_text
        } else {
            self.color
                .as_ref()
                .map(|c| c.resolve(ColorProvider::current(cx)))
                .unwrap_or(theme.text)
        };
        let root = div()
            .size(px(self.size as f32))
            .flex()
            .items_center()
            .justify_center();
        let color: gpui::Rgba = color.into();
        let glyph = with_glyph_data(&self.name, self.size, |bytes| {
            svg().size_full().data(bytes).text_color(color)
        });
        if let Some(glyph) = glyph {
            root.child(glyph).into_any_element()
        } else {
            root.into_any_element()
        }
    }
}
#[derive(Clone)]
pub struct ThemeIcon {
    name: String,
    size: f64,
    theme_size: i32,
    provider: bool,
}
impl ThemeIcon {
    pub fn new(name: impl Into<String>, size: f64) -> Self {
        Self {
            name: name.into(),
            size,
            theme_size: 0,
            provider: false,
        }
    }
    pub fn set_icon_name(&mut self, n: impl Into<String>) {
        self.name = n.into();
    }
    pub fn icon_name(&self) -> &str {
        &self.name
    }
    pub fn set_size(&mut self, s: f64) {
        self.size = s;
    }
    pub fn set_theme_size(&mut self, s: i32) {
        self.theme_size = s;
    }
    pub fn set_image_provider_lookup(&mut self, v: bool) {
        self.provider = v;
    }
    pub fn size_hint(&self) -> SizeF {
        SizeF {
            width: self.size,
            height: self.size,
        }
    }
    pub fn path(&self, theme: &str, scale: f64) -> Option<PathBuf> {
        theme_icon_path(theme, &self.name, self.size as i32, scale)
    }
    #[cfg(feature = "gpui-fast")]
    pub fn element(&self, w: &mut gpui::Window, cx: &gpui::App) -> gpui::AnyElement {
        use gpui::{ObjectFit, StyledImage, div, img, prelude::*, px};
        let scale = f64::from(w.scale_factor());
        let (size, s) = if self.provider {
            ((self.size * scale).round() as i32, scale.ceil())
        } else if self.theme_size > 0 {
            (self.theme_size, 1.)
        } else {
            (self.size as i32, scale)
        };
        let view = div().size(px(self.size as f32));
        let path = theme_icon_path(
            &super::theme::Theme::current(cx).icon_theme,
            &self.name,
            size,
            s,
        );
        if let Some(path) = path {
            view.child(img(path).size_full().object_fit(ObjectFit::Contain))
                .into_any_element()
        } else {
            view.into_any_element()
        }
    }
}
#[cfg(feature = "gpui-fast")]
pub fn theme_icon(name: &str, size: f64, w: &mut gpui::Window, cx: &gpui::App) -> gpui::AnyElement {
    ThemeIcon::new(name, size).element(w, cx)
}
#[derive(Clone)]
pub struct IconImage {
    name: String,
    pixels: i32,
    fallback: String,
}
impl IconImage {
    pub fn new(name: impl Into<String>, pixels: i32) -> Self {
        Self {
            name: name.into(),
            pixels,
            fallback: String::new(),
        }
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn set_name(&mut self, n: impl Into<String>) {
        self.name = n.into();
    }
    pub fn set_pixels(&mut self, p: i32) {
        self.pixels = p;
    }
    pub fn set_fallback_name(&mut self, f: impl Into<String>) {
        self.fallback = f.into();
    }
    #[cfg(feature = "gpui-fast")]
    pub fn element(&self, cx: &gpui::App) -> gpui::AnyElement {
        use gpui::{ObjectFit, StyledImage, div, img, prelude::*};
        let t = &super::theme::Theme::current(cx).icon_theme;
        match theme_icon_path(t, &self.name, self.pixels, 1.)
            .or_else(|| theme_icon_path(t, &self.fallback, self.pixels, 1.))
        {
            Some(p) => img(p)
                .size_full()
                .object_fit(ObjectFit::Fill)
                .into_any_element(),
            None => div().size_full().into_any_element(),
        }
    }
}
