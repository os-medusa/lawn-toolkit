// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! Logical text metrics and BCP-47 normalization from ui/text_context.cpp.
//! GPUI retains ownership of its caches, font IDs, hinting and surfaces.
pub fn pixel_size(logical: f64) -> f64 {
    (((logical * 100. + 0.5).floor()) / 100.).round()
}
pub fn draws_unhinted(scale: f64) -> bool {
    (scale - scale.round()).abs() > 1e-3
}
pub fn locale_name(ctype: &str) -> String {
    let id = ctype.split(['.', '@']).next().unwrap_or("");
    if matches!(id, "C" | "POSIX") {
        String::new()
    } else {
        id.replace('_', "-")
    }
}
#[derive(Clone, Debug)]
pub struct TextContext {
    family: String,
    locale: String,
}
impl TextContext {
    pub fn new(family: impl Into<String>, ctype: &str) -> Self {
        let family = family.into();
        Self {
            family: if family.is_empty() {
                "sans-serif".into()
            } else {
                family
            },
            locale: locale_name(ctype),
        }
    }
    pub fn locale(&self) -> &str {
        &self.locale
    }
    pub fn family(&self) -> &str {
        &self.family
    }
    pub fn set_locale(&mut self, id: &str) -> bool {
        let new = locale_name(id);
        if new == self.locale {
            return false;
        }
        self.locale = new;
        true
    }
    #[cfg(feature = "gpui-fast")]
    pub fn font(&self, weight: i32, family: &str, w: &gpui::Window) -> gpui::Font {
        let ts = w.text_system();
        let mut font = gpui::font(if family.is_empty() {
            self.family.clone()
        } else {
            family.to_owned()
        });
        if !family.is_empty()
            && !ts
                .all_font_names()
                .iter()
                .any(|s| s.eq_ignore_ascii_case(family))
        {
            font.family = self.family.clone().into()
        }
        font.weight = gpui::FontWeight(weight as f32);
        font
    }
}
#[cfg(all(target_os = "linux", feature = "gpui-fast"))]
impl TextContext {
    /// Set an actual GPUI native fallback descriptor for the text's uncovered
    /// scalars. Only load families needed by this text; forwarding an entire
    /// sorted Fontconfig set would load every installed family in GPUI.
    pub fn native_fallback_for(
        &self,
        mut base: gpui::Font,
        text: &str,
        w: &gpui::Window,
        config: &super::font_file::FontConfiguration,
    ) -> gpui::Font {
        let id = w.text_system().resolve_font(&base);
        let mut sorted = None;
        let mut seen = std::collections::HashSet::new();
        let mut names = base
            .fallbacks
            .as_ref()
            .map(|x| x.fallback_list().to_vec())
            .unwrap_or_default();
        for ch in text.chars().filter(|c| !c.is_control()) {
            if !seen.insert(ch) || w.text_system().advance(id, gpui::px(16.), ch).is_ok() {
                continue;
            }
            let fall = sorted.get_or_insert_with(|| {
                config.fallback(
                    base.family.as_ref(),
                    !matches!(base.style, gpui::FontStyle::Normal),
                    self.locale(),
                )
            });
            if let Some(m) = fall.as_mut().and_then(|f| f.typeface_for(ch))
                && !names.iter().any(|n| n.eq_ignore_ascii_case(&m.family))
            {
                names.push(m.family);
            }
        }
        if !names.is_empty() {
            base.fallbacks = Some(gpui::FontFallbacks::from_fonts(names));
        }
        base
    }
}

/// The app-facing values created by the original TextContext::style.
/// GPUI controls anti-aliasing, subpixel positioning, caches and paint surfaces.
#[derive(Clone, Debug)]
pub struct ContextStyle {
    pub families: Vec<String>,
    pub size: f64,
    pub weight: i32,
    pub color: super::geometry::Color,
    pub tracking_em: f64,
    pub locale: String,
}
impl TextContext {
    pub fn style(
        &self,
        theme: &super::theme::Theme,
        size: f64,
        weight: i32,
        color: super::geometry::Color,
        family: &str,
    ) -> ContextStyle {
        let theme_family = if theme.font_family.is_empty() {
            self.family()
        } else {
            &theme.font_family
        };
        let primary = if family.is_empty() {
            theme_family
        } else {
            family
        };
        let size = pixel_size(if size > 0. { size } else { theme.font_size() });
        let display = primary == "Inter" && size >= 20.;
        let mut families = Vec::new();
        if display {
            families.push("Inter Display".into())
        }
        families.push(primary.to_owned());
        if !family.is_empty() {
            families.push(theme_family.to_owned())
        }
        ContextStyle {
            families,
            size,
            weight,
            color,
            tracking_em: if primary == "Inter" && !display {
                -0.0223 + 0.185 * (-0.1745 * size).exp()
            } else {
                0.
            },
            locale: self.locale().into(),
        }
    }
}
#[cfg(feature = "gpui-fast")]
impl ContextStyle {
    pub fn native_font(&self, w: &gpui::Window) -> gpui::Font {
        let installed = w.text_system().all_font_names();
        let mut candidates = self.families.iter().filter(|name| {
            matches!(name.as_str(), "sans-serif" | "serif" | "monospace")
                || installed.iter().any(|s| s.eq_ignore_ascii_case(name))
        });
        let first = candidates
            .next()
            .cloned()
            .unwrap_or_else(|| "sans-serif".into());
        let mut f = gpui::font(first.clone());
        let fallback: Vec<_> = candidates.filter(|s| **s != first).cloned().collect();
        if !fallback.is_empty() {
            f.fallbacks = Some(gpui::FontFallbacks::from_fonts(fallback));
        }
        f.weight = gpui::FontWeight(self.weight as f32);
        f
    }
    /// Reuses the existing native paragraph adapter, including its tracking
    /// and run colours; no separate glyph painter or font database.
    pub fn layout(
        &self,
        text: impl Into<String>,
        w: &gpui::Window,
    ) -> super::text_layout::TextLayout {
        let f = self.native_font(w);
        let mut l = super::text_layout::TextLayout::new(
            text,
            super::text_layout::FontSpec {
                family: f.family.to_string(),
                point_size: self.size * (72. / 96.),
                bold: self.weight >= 700,
                italic: false,
            },
        );
        l.set_native_font(Some(f));
        l.set_letter_spacing(self.tracking_em as f32);
        l.set_default_color(self.color);
        l
    }
}
