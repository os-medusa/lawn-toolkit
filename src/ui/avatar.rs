// SPDX-License-Identifier: BSD-3-Clause
//! A circular account/avatar view using gpui-base's image/fallback slots.
//! It accepts only the application's already decoded Lawn RasterImage, not
//! paths or URLs; loading and failure handling remain with the caller.
use super::{
    color_id::ColorId,
    color_provider::ColorProvider,
    label::{Elide, Label, TextAlignment},
    raster_image::RasterImage,
};
use gpui::{
    App, ElementId, InteractiveElement, IntoElement, ObjectFit, ParentElement, Rgba, SharedString,
    StatefulInteractiveElement, Styled, StyledImage, Window, div, px,
};
pub use gpui_base::{Avatar, AvatarFallback, AvatarImage};

/// Passive, named avatar. The application supplies the visible fallback
/// (e.g. localized initials) and an optional ready image. An invalid or
/// null RasterImage falls back without adding any load request or timer.
pub fn avatar(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    initials: impl AsRef<str>,
    diameter: f32,
    image: Option<&RasterImage>,
    w: &Window,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let diameter = if diameter.is_finite() && diameter > 0. {
        diameter.max(12.)
    } else {
        40.
    };
    let provider = ColorProvider::current(cx);
    let d = px(diameter);
    let mut initials = Label::new(initials.as_ref());
    initials.set_elide(Elide::Right);
    initials.set_text_alignment(TextAlignment::Center);
    initials.set_vertically_centered(true);
    initials.set_font_size((diameter * 0.28) as f64);
    initials.set_weight(600);
    let mut avatar = Avatar::new()
        .size_full()
        .rounded_full()
        .overflow_hidden()
        .fallback(
            AvatarFallback::new()
                .size_full()
                .bg(Rgba::from(provider.get(ColorId::AlternateBackground)))
                .child(
                    initials
                        .element_with_color(Some(provider.get(ColorId::Text)), w, cx)
                        .size_full(),
                ),
        );
    if let Some(image) = image
        .filter(|im| !im.is_null())
        .and_then(RasterImage::render_image)
    {
        avatar = avatar.image(
            AvatarImage::new(image)
                .size_full()
                .rounded_full()
                .object_fit(ObjectFit::Cover),
        );
    }
    div()
        .id(id)
        .role(gpui::Role::Image)
        .aria_label(name)
        .size(d)
        .flex_none()
        .rounded_full()
        .overflow_hidden()
        .child(avatar)
}

/// The existing panel's tiny, decorative account picture. The caller owns
/// the click target and its accessible label. A local file uses the same GPUI
/// asset loader as the existing panel; the identity color remains behind the
/// photo while loading, for transparent pixels, and if decoding fails.
pub fn account_badge(
    diameter: gpui::Pixels,
    color: super::geometry::Color,
    local_image: Option<std::path::PathBuf>,
) -> impl IntoElement {
    let badge = Avatar::new()
        .size(diameter)
        .rounded_full()
        .overflow_hidden()
        .bg(Rgba::from(color));
    if let Some(path) = local_image {
        badge.image(
            AvatarImage::new(path)
                .size_full()
                .object_fit(ObjectFit::Cover),
        )
    } else {
        badge
    }
}
