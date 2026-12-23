// SPDX-FileCopyrightText: 2026 Reion Wong <reionwong@gmail.com>
// SPDX-License-Identifier: BSD-3-Clause
//! The geometry, colors, and scroll-dependent state of ui/header_backdrop.
//! GPUI Fast 0.1.24 has no public sampler for the content drawn behind a
//! sibling view; this module deliberately does not approximate one with tint,
//! window blur, a capture service, or a second rendering engine.
use super::{
    color_id::ColorId,
    color_mixer::ColorRecipe,
    color_provider::ColorProvider,
    geometry::{Color, PointF, Rect, RectF, SizeF},
};
pub const BLUR_PADDING: f64 = 32.;
pub const FADE_DISTANCE: f64 = 16.;
pub const TINT_ALPHA: f64 = 0.72;
pub const BLUR_ITEMS: usize = 4;
pub const BLUR_MAX: f64 = 32.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edge {
    #[default]
    Top,
    Bottom,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScrollGeometry {
    pub position_y: f64,
    pub viewport_height: f64,
    pub content_height: f64,
    pub has_content: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SourceGeometry {
    pub bounds: RectF,
    /// bar.mapToWindow({}) - scroll.mapToWindow({})
    pub view_position: PointF,
    /// Sum of view/ancestors' untransformed geometry positions.
    pub view_origin: PointF,
    pub content_position: PointF,
    pub painter_offset: PointF,
    pub scale: f64,
    pub has_window: bool,
    pub untransformed: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hairline {
    pub rect: RectF,
    /// Original separator color after device-pixel thickness compensation.
    /// Plan opacity is applied separately along with all other paint.
    pub color: Color,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackdropPlan {
    pub opacity: f64,
    pub bounds: RectF,
    pub base_color: Color,
    pub tint_color: Color,
    pub blur_max: f64,
    pub source_logical_size: SizeF,
    pub source_size: (i32, i32),
    pub source_translation: PointF,
    pub first_row: i32,
    pub last_row: i32,
    pub device_origin: PointF,
    pub item_sizes: [(i32, i32); BLUR_ITEMS],
    /// Original watched source region including one device pixel of margin.
    /// None when a transform means the original did not cache/watch damage.
    pub damage_watch_rect: Option<Rect>,
    pub separator: Option<Hairline>,
    pub scale: f64,
    pub view_position: PointF,
    pub content_position: PointF,
}
/// Cache identity that a renderer host could use, only for a real damage
/// watch. No cached image or texture is manufactured by the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlurCacheKey {
    pub context: u64,
    pub changes: u64,
    pub scale: f64,
    pub size: (i32, i32),
    pub view_position: PointF,
    pub content_position: PointF,
    pub first_row: i32,
    pub last_row: i32,
}
impl BackdropPlan {
    pub fn cache_key(&self, context: u64, changes: u64) -> Option<BlurCacheKey> {
        self.damage_watch_rect.map(|_| BlurCacheKey {
            context,
            changes,
            scale: self.scale,
            size: self.source_size,
            view_position: self.view_position,
            content_position: self.content_position,
            first_row: self.first_row,
            last_row: self.last_row,
        })
    }
}
#[derive(Clone)]
pub struct HeaderBackdrop {
    pub edge: Edge,
    pub separator_visible: bool,
    base_color: Option<ColorRecipe>,
    tint_color: Option<ColorRecipe>,
}
impl Default for HeaderBackdrop {
    fn default() -> Self {
        Self::new(Edge::Top)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackdropUnavailable;
impl std::fmt::Display for BackdropUnavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GPUI Fast does not expose the sibling-content backdrop sampler required by HeaderBackdrop")
    }
}
impl std::error::Error for BackdropUnavailable {}
impl HeaderBackdrop {
    pub fn new(edge: Edge) -> Self {
        Self {
            edge,
            separator_visible: true,
            base_color: None,
            tint_color: None,
        }
    }
    pub fn set_separator_visible(&mut self, visible: bool) {
        self.separator_visible = visible;
    }
    pub fn set_base_color(&mut self, color: Option<ColorRecipe>) {
        self.base_color = color;
    }
    pub fn set_tint_color(&mut self, color: Option<ColorRecipe>) {
        self.tint_color = color;
    }
    pub fn fade(&self, scroll: ScrollGeometry) -> f64 {
        let distance = match self.edge {
            Edge::Top => scroll.position_y,
            Edge::Bottom => scroll.content_height - scroll.viewport_height - scroll.position_y,
        };
        (distance / FADE_DISTANCE).clamp(0., 1.)
    }
    /// Prepares data for the source-specific blur; caller has already measured
    /// the bar and scrolling content. Returns None at rest/no content.
    pub fn plan(
        &self,
        scroll: ScrollGeometry,
        source: SourceGeometry,
        colors: &ColorProvider,
    ) -> Option<BackdropPlan> {
        let opacity = self.fade(scroll);
        let b = source.bounds;
        let scale = source.scale;
        if !opacity.is_finite()
            || opacity <= 0.
            || !scroll.has_content
            || !scale.is_finite()
            || scale <= 0.
            || !b.width.is_finite()
            || !b.height.is_finite()
        {
            return None;
        }
        let bottom = self.edge == Edge::Bottom;
        let padding = PointF {
            x: 0.,
            y: if bottom { -BLUR_PADDING } else { 0. },
        };
        let (width, height) = (b.width, b.height + BLUR_PADDING);
        // Original textureLength: logical pixels first, then device scale.
        let (pixel_width, pixel_height) =
            (texture_length(width, scale), texture_length(height, scale));
        let pad = (pixel_height - texture_length(b.height, scale)).max(0);
        let first_row = if bottom { pad } else { 0 };
        let last_row = if bottom {
            pixel_height
        } else {
            pixel_height - pad
        };
        let origin = source.painter_offset + padding;
        let device_origin = PointF {
            x: (origin.x * scale).round(),
            y: (origin.y * scale).round(),
        };
        let mut item_w = (width / 16.).ceil() * 8.;
        let mut item_h = (height / 16.).ceil() * 8.;
        let item_sizes = std::array::from_fn(|_| {
            let size = (texture_length(item_w, scale), texture_length(item_h, scale));
            item_w /= 2.;
            item_h /= 2.;
            size
        });
        let theme = colors.theme();
        let base = self
            .base_color
            .as_ref()
            .map_or(theme.background, |c| c.resolve(colors));
        let tint = self
            .tint_color
            .as_ref()
            .map_or(theme.second_background, |c| c.resolve(colors))
            .with_alpha(TINT_ALPHA);
        let damage_watch_rect = if source.has_window && source.untransformed {
            let p = source.view_origin + source.view_position + padding;
            let x = ((p.x * scale).floor() as i32).saturating_sub(1);
            let y = ((p.y * scale).floor() as i32).saturating_sub(1);
            let right = (((p.x + width) * scale).ceil() as i32).saturating_add(1);
            let bottom = (((p.y + height) * scale).ceil() as i32).saturating_add(1);
            Some(Rect {
                x,
                y,
                width: right.saturating_sub(x),
                height: bottom.saturating_sub(y),
            })
        } else {
            None
        };
        let separator = if self.separator_visible {
            let device_pixels = (0.5 * scale).round().max(1.);
            let line_height = device_pixels / scale;
            let color = colors.get(ColorId::HeaderSeparator);
            Some(Hairline {
                rect: RectF {
                    x: 0.,
                    y: if bottom { 0. } else { b.height - line_height },
                    width: b.width,
                    height: line_height,
                },
                color: color.with_alpha(f64::from(color.a) / 255. * 0.5 * scale / device_pixels),
            })
        } else {
            None
        };
        Some(BackdropPlan {
            opacity,
            bounds: b,
            base_color: base,
            tint_color: tint,
            blur_max: BLUR_MAX,
            source_logical_size: SizeF { width, height },
            source_size: (pixel_width, pixel_height),
            source_translation: PointF {
                x: -source.view_position.x,
                y: -source.view_position.y - padding.y,
            },
            first_row,
            last_row,
            device_origin,
            item_sizes,
            damage_watch_rect,
            separator,
            scale,
            view_position: source.view_position,
            content_position: source.content_position,
        })
    }
    /// An inactive backdrop needs no sampler. A visible one is unsupported
    /// by GPUI 0.1.24; this must not be replaced by a different surface blur.
    pub fn native_support(&self, scroll: ScrollGeometry) -> Result<(), BackdropUnavailable> {
        if scroll.has_content && self.fade(scroll) > 0. {
            Err(BackdropUnavailable)
        } else {
            Ok(())
        }
    }
    #[cfg(feature = "gpui-fast")]
    pub fn native_support_for_scroll_view(
        &self,
        view: &super::scroll_view::ScrollView,
    ) -> Result<(), BackdropUnavailable> {
        self.native_support(ScrollGeometry {
            position_y: view.scroll_position().y,
            viewport_height: f64::from(view.scroll_handle().bounds().size.height),
            content_height: view.content_size().height,
            has_content: view.content_size().height > 0.,
        })
    }
}
fn texture_length(logical: f64, scale: f64) -> i32 {
    (((logical - 1e-6).ceil() * scale).round() as i32).max(1)
}
