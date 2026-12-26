// SPDX-License-Identifier: BSD-3-Clause
//! Cutefish appearance for gpui-base widgets.
//!
//! `ThemeState` and its color mixers remain the source of truth. Base keeps a
//! projection in its own required App global. Changes arrive through the same
//! appearance watcher as the rest of the toolkit, not on a per-window timer.

use super::{color_id::ColorId, color_provider::ColorProvider};
use gpui::{App, Hsla, Rgba, px};
use gpui_base::{SemanticThemeTokens, ShadowTokens, Theme, ThemeAppearance};

/// Borrow the current semantic roles without cloning fonts or shadow vectors.
/// Call [`super::init`] at application startup.
pub fn tokens(cx: &App) -> &SemanticThemeTokens {
    &cx.global::<Theme>().tokens
}

/// Resolve a component-specific Lawn paint role (e.g. the pressed button
/// fill). No parallel widget palette and no fall-back to Base's default light
/// colors in a dark application.
pub fn color(id: ColorId, cx: &App) -> Hsla {
    Rgba::from(ColorProvider::current(cx).get(id)).into()
}

/// Update only the Base properties Lawn owns. In particular, preserve an
/// app's caret blink, plot/scrollbar motion and resize-handle overrides.
pub(super) fn sync(cx: &mut App) {
    let provider = ColorProvider::current(cx);
    let appearance = if provider.dark_mode() {
        ThemeAppearance::Dark
    } else {
        ThemeAppearance::Light
    };
    let tokens = project(provider);
    let base = Theme::global_mut(cx);
    base.appearance = appearance;
    base.tokens = tokens;
}

fn project(p: &ColorProvider) -> SemanticThemeTokens {
    use ColorId::*;
    let theme = p.theme();
    let hs = |id: ColorId| Hsla::from(Rgba::from(p.get(id)));
    let mut tokens = SemanticThemeTokens::default();

    let c = &mut tokens.colors;
    c.background = hs(Background);
    c.foreground = hs(Text);
    c.surface = hs(SecondBackground);
    c.surface_foreground = hs(Text);
    c.primary = hs(Highlight);
    c.primary_foreground = hs(HighlightedText);
    c.secondary = hs(ButtonBackground);
    c.secondary_foreground = hs(Text);
    c.muted = hs(AlternateBackground);
    c.muted_foreground = hs(DisabledText);
    // In Base, accent is also used behind ordinary foreground glyphs (e.g.
    // inline code). The solid accent/contrasting pair lives in primary.
    c.accent = hs(ItemPressed);
    c.accent_foreground = hs(Text);
    c.destructive = hs(DestructiveAction);
    c.destructive_foreground = hs(DialogButtonDestructiveText);
    c.border = hs(Separator);
    c.input = hs(AlternateBackground);
    c.ring = hs(Highlight);
    // Base paints a selection behind the normal glyph color, unlike the
    // native field which can also repaint its selected foreground.
    c.selection = hs(Highlight).opacity(0.3);

    let r = &mut tokens.radius;
    r.sm = px(theme.small_radius as f32);
    r.md = px(theme.medium_radius as f32);
    r.lg = px(theme.big_radius as f32);
    r.xl = px(theme.huge_radius as f32);

    let s = &mut tokens.spacing;
    s.sm = px(theme.small_spacing as f32);
    s.md = px(theme.medium_spacing as f32);
    s.lg = px(theme.large_spacing as f32);
    s.xxs = s.sm * (1. / 3.);
    s.xs = s.sm * 0.5;
    s.xl = s.lg * 1.5;
    s.xxl = s.lg * 2.;

    let ty = &mut tokens.typography;
    if !theme.font_family.is_empty() {
        ty.sans = theme.font_family.clone().into();
    }
    if !theme.fixed_font_family.is_empty() {
        ty.mono = theme.fixed_font_family.clone().into();
    }
    // Keep the default Base text hierarchy/leading in proportion, using
    // Lawn's point-to-logical-pixel conversion for the body size.
    let body = (theme.font_size() as f32).max(1.);
    let scale = body / f32::from(ty.md.size);
    for text in [
        &mut ty.xs,
        &mut ty.sm,
        &mut ty.md,
        &mut ty.lg,
        &mut ty.xl,
        &mut ty.mono_md,
    ] {
        text.size *= scale;
        text.line_height *= scale;
    }
    tokens.shadow = ShadowTokens::elevations(hs(ToolTipShadow));
    tokens
}
